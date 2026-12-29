# Model-Evaluation Compute Savings - Phase A Findings (2026-12-29)

Goal: evaluate compute-saving opportunities in model evaluation - user-stated
model levels and reactive-free AC - before any implementation. Phase A is
evaluation only (no production change); implementation is gated on the
findings and an explicit go decision. Measurement harness:
`src/models/tests/leveling_timing.rs` (manual, ignored;
`cargo test --lib leveling_timing -- --ignored --nocapture`).

## Verdict table

| # | Opportunity | Verdict | Key evidence |
|---|---|---|---|
| O1 | Reactive-free AC slice (skip per-frequency susceptance stamping for families with no capacitance parameters stated) | **GO - implemented (§9)** | ~470 ns/device/frequency (MOS) and ~260 (JFET) paid for pure stamping overhead - identical to the caps-stated cost; 14 (MOS) / 8 (JFET) explicit zero entries per device per frequency |
| O2 | Reactive-free transient skip (skip the per-iteration capacitance evaluation for MOS when no reactive parameters stated) | **GO - implemented as a rider (§9)** | ~22-36 ns/device/Newton-iteration dead (`tran - dc` delta, stable sign); stamp pattern untouched (`push_capacitance` already skips <= 1e-18) |
| O3 | BJT level dispatch (Ebers-Moll vs Gummel-Poon) | **NO-GO as stated** (premise inverted) | the SPICE frontend maps every `Q` to Bjt0 (`store.rs:626`); Bjt1 is reachable only via serde `type: bjt1`; `Bjt1Options` is a strict subset of `Bjt0Options` (no GP-only parameter set exists to infer from) |
| O4 | MOS per-level slice dispatch (LEVEL 1/2/3) | **NO-GO** | the per-iteration `match options.level` costs nothing measurable: mixed-level family eval within noise of homogeneous (+2.2% / -2.5% across runs) |

Verdict O1/O2 rest on the deck survey: reactive-free populations are real
but the committed corpus underrepresents them (1-device decks), so the
savings scale with device count x frequency points / Newton iterations.

## 1. Trigger inventory (where users state models/parameters)

Two-stage design: element lines store a model-name string, `.model` cards go
into an untyped bag (`ModelParams`, `spice.rs:112-119`), and options are
mapped at simulation setup (`store.resolve_models`, `store.rs:3160-3204`,
called from `Simulator::try_from`, `sim/mod.rs:844`). Defaults are applied
at this stage, not at parse time (SPICE path).

- **BJT**: `Rule::ELE_BJT => Bjt0Bundle::process` (`spice.rs:1010-1012`) -
  always Bjt0. No LEVEL key for BJT anywhere. Bjt1 only via serde
  (`bjt/serde.rs:128`, `type: bjt1`) - the sole explicit BJT level surface.
- **MOSFET**: `Mos0Bundle::process` (`mosfet/spice.rs:21-60`);
  `mos0_resolve_model` (`mos0/mod.rs:277-385`) parses LEVEL and routes
  per iteration at `mos0/nonlinear.rs:243-248` (1/2/3 -> level1/2/3
  current; unknown falls back to 1). Kicad states `level` too
  (`kicad/models.rs:85`). Parse-time derivations: `cox=EPS_OX/tox`,
  KP from UO, GAMMA from NSUB (`mos0/mod.rs:374-384`).
- **JFET**: `jfet_resolve_model` (`jfet/mod.rs:164-208`): beta/vto/lambda/
  is/n/pb/cgs/cgd/fc; channel defaults to NChannel for anything non-PJF.
- **Diode**: `diode_resolve_model` (`diode/mod.rs:272-336`); alias
  `cj0`->`cjo` (`spice.rs:659-662`). RS/FC are stored in the bag but never
  applied.
- **Kicad**: no model registry at all - bare value strings map to
  parse-time hard-coded defaults; **no D or J processing at all**
  (`kicad/elements.rs:40-88`); values parse as plain floats (SI suffixes
  silently drop the key, `kicad/models.rs:116-132`).
- **Serde/YAML**: explicit type tags (`type: bjt0/bjt1`); options are
  direct struct fields, mostly hard-coded defaults
  (`Bjt0OptionsSerde` has 4 of 37 fields).

## 2. Ownership map (parameter -> level/model)

**The premise inverts**: `Bjt1Options` is a strict *subset* of
`Bjt0Options` fields (`va` = `early_voltage`); the GP-only set is empty.
Both models accept the same card keywords (IS/NF/BF/VAF/BR/NR/VAR/IKF/
IKR/ISE/NE/ISC/NC), so parameter ownership cannot distinguish EM from GP -
only an explicit statement (serde type tag) can. Bjt0 additionally owns
RB/RE/RC/CJE/CJC/VJE/VJC/MJE/MJC/TF/TR/XTI/EG/TNOM/XTF/VTF/ITF/PTF/KF/AF/
CJS/MJS/VJS - most stored-never-applied (zero compute, a parity gap
instead: todo.md "stored but not applied").

Reactive drivers per family:

| Family | Reactive parameters | Default when unstated | Reaches |
|---|---|---|---|
| MOS0 | TOX, CGSO, CGDO, CGBO, CBD, CBS (+PB/MJ/IS) | `None` -> all caps 0 | AC susceptance + .tran companions |
| JFET0 | CGS, CGD (+PB/FC) | plain `0.0` | AC susceptance only |
| Bjt0 | CJE/CJC/VJE/MJE/VJC/MJC/TF (+CJS...) | `None` -> 0 | AC hybrid-pi only |
| Bjt1 | **none exist** | - | nothing |
| Diode | CJO/CJ0, VJ, M, TT | **plain defaults CJO=1e-12, TT=1e-7 - reactive by default** | AC susceptance + .tran companions |

The diode default is a parity deviation of its own: ngspice defaults CJO=0,
so splice gives every no-model diode a 1 pF junction capacitance ngspice
would not have (invisible in DC decks; visible in AC/tran).

## 3. Deck survey (what users actually state)

62 of 107 corpus decks contain nonlinear devices (24 diode + 11 MOS +
1 JFET + 1 BJT in e2e; 25 diode in convergence); every deck is
single-family. Analysis mix: ~14 decks pair `.ac` with nonlinear devices,
17 pair `.tran` (mosfet_switch, both vendor `_tran` decks, 14 convergence
mixed decks), the rest are `.op`/`.dc` or linear RLC.

- **BJT**: exactly one deck (`vendors/bjt_bc546.cir`, via `.lib`) - states
  Bjt0-only fields (RB/RE/RC/CJE/CJC/TF/TR/CJS/XTF/PTF...), i.e. it needs
  Bjt0's full evaluation including its reactive path. Zero decks are
  EM-sufficient BJT decks; zero decks state Bjt1.
- **MOS**: 9 of 11 decks state DC-only params (VTO/KP/LAMBDA/GAMMA/PHI,
  LEVEL=1/2/3) - reactive-free; 2 vendor 2N7000 decks state the full
  capacitance set. LEVEL=2/3 are exercised (`mos_level2_op`,
  `mos_level3_op`, vendor 2N7000 Level=3).
- **JFET**: 1 deck (`jfet_amp.cir`: VTO/BETA) - reactive-free.
- **Diode**: 14 decks state CJO/TT; the no-model decks (rd-ladders,
  20k/50k diodes, convergence decks) are reactive *by default*.
- `.subckt`-internal D/Q/M devices get `model_name: None` - model cards
  cannot reach them (`spice.rs:863-899`).

## 4. Measurements

Methodology: family-direct on the SoA store via
`Elements::from_elements` (no deck parse, no Newton convergence); 1000
identical devices per family; variants run **round-robin in interleaved
rounds** (60 rounds after 10 warm-up rounds) so machine drift hits all
variants equally; per-variant medians of the interleaved per-device times
are compared. Two runs verified stable signs (the earlier sequential
variant produced sign flips and was discarded).

| Comparison | ns/device | Note |
|---|---|---|
| Bjt0 (EM transport) Newton eval | ~495-525 | incl. store iteration + stamping |
| Bjt1 GP-neutral Newton eval | ~1190-1220 | q2 machinery dead (IKF/IKR absent) |
| Bjt1 GP-stated Newton eval | ~1175-1235 | indistinguishable from neutral: dead machinery costs the same as live |
| **GP-chain overhead (Bjt1-neutral - Bjt0)** | **~693** | stable +-1 ns across runs; the level-dispatch ceiling |
| MOS homogeneous LEVEL=1 vs LEVEL=3 | ~288 vs ~297 | small real difference |
| MOS interleaved 1/3 mix vs LEVEL=1 | +6.3 / -7.3 ns (noise) | **per-iteration level dispatch is already free** |
| MOS .tran reactive-free vs caps-stated | +170 | capacitance eval+stamping when stated |
| MOS .tran reactive-free vs .dc | +22 / +36 | the dead per-iteration capacitance evaluation |
| MOS AC reactive, reactive-free | ~440-475 | == caps-stated (~473): pure stamping overhead |
| JFET AC reactive, reactive-free | ~254-264 | == caps-stated: same conclusion |
| AC reactive entries pushed | 14 (MOS) / 8 (JFET) per device per frequency | all explicit `0+j0` when reactive-free |

AC-side cost anatomy (code reading, matches the numbers): per device per
frequency the reactive path allocates a fresh `Vec` (`reactive.rs:140`),
grows it through ~4 reallocations, runs up to 20 `accumulate` linear
searches, then extends the store-level vector - and
`sim/mod.rs:574` allocates another `Vec` per frequency point. The physics
(omega*c) is free; the machinery is everything.

## 5. Opportunity analysis

- **O1 (AC reactive-free slice), GO candidate.** A build-time
  "reactive-free" resolution (all reactive parameters absent/zero for the
  instance) lets the AC reactive pass skip the family slice entirely:
  ~470/~260 ns/device/frequency and 14/8 zero entries per device deleted.
  Result-neutrality: dropping explicit zero entries perturbs the sparsity
  pattern but not the values; vendor `--verify` 9/9 and the corpus must
  confirm (bit-identity may break through pattern-dependent pivoting - if
  so, demonstrate value-neutrality explicitly). No reordering of family
  arrays is needed: a flag/zero-length slice suffices, so deck-order
  pattern recording (`store.rs:2831-2835`) and variable-table order stay
  untouched.
- **O2 (tran reactive-free skip), GO candidate.** Same build-time flag
  gates the `capacitance()` call in the MOS nonlinear path
  (`mos0/nonlinear.rs:362-381`): saves ~22-36 ns/device/iteration for
  reactive-free instances. Fully result- and pattern-neutral today
  (`push_capacitance` skips <= 1e-18, `nonlinear.rs:670`). Worth doing
  only as a rider on O1 (one flag, two uses).
- **O3 (BJT level dispatch), NO-GO as stated.** No deck can state Bjt1;
  parameter ownership cannot distinguish the levels; Bjt0 (the only
  reachable BJT) is already the cheaper evaluation. The measured ~693
  ns/device GP-chain overhead applies only to serde-stated Bjt1 instances
  - and even there, dispatching to an EM-level path would NOT be
  result-neutral: Bjt1's Early effect is always active (`va`/`var` default
  100, not infinity), so only a "GP-lite" path (keep q1, skip the dead q2
  machinery) would preserve results, and its saving is an unknown fraction
  of the 693. Revisit if Bjt1 gains a netlist surface or netlist LEVEL
  selection.
- **O4 (MOS per-level slices), NO-GO.** The motivating cost (per-iteration
  level branching on mixed decks) measures at noise level; there is
  nothing for slices to remove. Homogeneous decks already pay ~0.

## 6. Slice-dispatch sketch (for O1/O2, should the go decision land)

1. Resolution at `store.resolve_models` (`store.rs:3160-3204`) - after
   options are mapped, per instance compute
   `reactive_free: bool` (MOS: tox/cgso/cgdo/cgbo/cbd/cbs all None or
   zero-capacitance; JFET: cgs == 0 && cgd == 0). Store it in the family
   (a packed flag column parallel to `options`/`ac_mode`).
2. AC: `ac_reactive_triplets` (`store.rs:493-508`, `775-791`) consults the
   flag before the per-device work. The zero-cost form partitions the
   family's index range once at build time (the SoA grouping the goal
   describes); the conservative first step is one branch per family (not
   per device) - at corpus scale either is fine, since the per-device
   stamping cost dwarfs it.
3. Tran: the MOS nonlinear loop consults the same flag before calling
   `capacitance()`.
4. No family-array reordering: reporting reads the variable table (not
   family order), and pattern order is deck-order-driven
   (`store.rs:2831-2835`) - both untouched. This is deliberately weaker
   than full slice grouping: the measured wins do not justify the
   pattern-order risk of reordering.
5. Verification: vendor `--verify` 9/9 + corpus 8/9 unchanged; the
   v0.10.1 structural pin `nonlinear_device_ac_stamps_are_nonempty_after_linearization`
   has its MOS/JFET reactive premise consciously updated (reactive-free
   instances legitimately stamp nothing) with reasoning recorded.

## 7. Discovered gaps registered (out of this goal's scope)

Recorded in `docs/todo.md`:
- **Transient capacitance gaps**: JFET0 (CGS/CGD reach AC only - the
  nonlinear stamps carry no companions, `jfet0/nonlinear.rs:257`), Bjt0
  (CJE/CJC/TF reach AC only; no coeffs in the nonlinear path), Bjt1 (no
  capacitance parameters at all, `bjt1/reactive.rs:5-6`). ngspice includes
  all of these in .tran.
- **Diode reactive-by-default** (CJO=1e-12, TT=1e-7 vs ngspice 0) - a
  result deviation for no-model diode decks in AC/tran.
- **AC/tran zero-entry asymmetry**: the AC reactive path pushes explicit
  zeros (`push_admittance` has no zero-skip) while the tran path skips
  them (`push_capacitance` <= 1e-18) - O1 removes the asymmetry from the
  reactive-free side.
- **Frontend trigger surprises** (parity/robustness, no compute impact):
  `rbm` silently overwrites `rb`; model-name lookup is case-sensitive
  end-to-end; subckt-internal devices cannot reference `.model` cards;
  kicad has no diode/JFET processing and silently drops SI-suffixed model
  values; the todo "stored but not applied" list is stale for MOS0
  (TOX/LD/RDS are applied now; NSUB/UO feed the KP/GAMMA derivation).

## 8. Decision gate

Phase A is complete. O1 (+O2 as a rider) is the only GO candidate; O3/O4
are no-gos on measured evidence. Implementation starts only on an explicit
user go decision, per the goal. **The go decision for O1+O2 was given
2026-12-29 - see section 9.**

## 9. Phase B - implemented (go decision received 2026-12-29)

### Change surface

- `mos0/nonlinear.rs`: `reactive_free(options)` - true when every
  capacitance-producing parameter is absent (or stated zero); `TOX` must
  be absent rather than zero, since a zero oxide thickness drives the
  intrinsic gate capacitance to infinity, not to zero.
  `nonlinear_stamps_for` threads the flag into `triples_from` (the
  DC-style zero tuple replaces the `capacitance()` call in transient) and
  `pairs_from` (the history block is skipped; its `c > 0` filter emitted
  nothing for zero capacitances anyway).
- `jfet0/reactive.rs`: `reactive_free(options)` - `cgs <= 0 && cgd <= 0`;
  both junction branches scale `cjo`, so zero parameters give exactly
  zero.
- `store.rs`: `Mos0Family`/`Jfet0Family` carry a `reactive_free` flag
  column plus an `all_reactive_free` summary, computed in `push()` and
  refreshed in `resolve_models` (the flags derive from the final
  post-resolution parameters). `ac_reactive_triplets` returns immediately
  for an all-free family and filters per device in mixed families; the
  MOS nonlinear loop threads the flag per device. No array reordering:
  the deck-order pattern recording (`store.rs:2831-2835`), stamp order,
  variable-table order and every reporting path are untouched.

### Value-neutrality proof (acceptance criterion 2)

- The skipped evaluations provably produce exact zeros: junction caps are
  `map_or(0.0, ...)`, the intrinsic Meyer model early-returns zeros
  without `TOX`, overlap is `c * 1` with `c = 0`, and both JFET junction
  branches scale `cjo`. The dropped AC entries were therefore exactly
  `0+j0` (the Phase A entry counts were these pushes).
- Stamping zero into a matrix entry preserves its value; the sparsity
  pattern is terminal-pair-based (`push_entry`), precomputed independent
  of the reactive stamps, and unchanged. The transient pairs list is
  unchanged because the history block already filtered `c > 0`.
- Empirical: vendor `--verify` 9/9 (`test_vendor_decks_match_ngspice_
  references` ok), corpus 8/9 with the single documented
  `mos_common_source_ac.cir [ac]` deviation unchanged (worst error
  0.00463 vs tol 0.00237 - the pre-existing LEVEL-1 physics gap), full
  suite 996 passed / 0 failed.

### Pin update (acceptance criterion 4)

`nonlinear_device_ac_stamps_are_nonempty_after_linearization` ->
`nonlinear_device_ac_stamps_match_the_reactive_free_contract`: a
reactive-free MOS/JFET must stamp NO reactive triplets (the new
contract), the capacitance-stated variants take over the non-empty +
terminal-confined + purely-imaginary guard, and BJT0 keeps the
unconditional form (its reactive path is outside the O1 scope). The
reasoning is recorded in the pin's doc comment.

### After-benchmarks (acceptance criterion 3; same harness, interleaved medians)

| Measurement | Before (Phase A) | After (Phase B) |
|---|---|---|
| AC reactive, reactive-free MOS | ~440-497 ns/device/frequency, 14000 entries/1000 devices | **0.60 ns, 0 entries** |
| AC reactive, reactive-free JFET | ~248-306 ns/device/frequency, 8000 entries | **0.60 ns, 0 entries** |
| AC reactive, caps stated (control) | ~428-478 / ~245-344 ns | 436.0 / 245.8 - unchanged |
| MOS tran, reactive-free vs dc delta | +20-36 ns/device (dead capacitance eval) | **~-3 ns (noise) - gone** |
| MOS tran, caps stated (control) | +170-199 ns over reactive-free | +199.3 ns - unchanged |
| Deck-level Phase 0 set | rd-ladder-1k assembly 74.5 us (D7 threshold 151.9 us) | no regression on any deck |

### Verification

- `just check` green: 996 passed / 0 failed, clippy
  `-D warnings -D clippy::nursery` clean, ci.py total=0.
- `cargo test --lib test_mos_corpus_matches_ngspice -- --ignored`: 8/9,
  the single FAIL is the documented deviation.
- Locked invariants untouched: no CSV column order, variable-table order
  or wire-format changes.
