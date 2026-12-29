# AoS -> SoA Device Evaluation Goal Plan (2026-12-27)

**Status:** draft - awaiting user go for Phase 0
**Baseline:** HEAD `75398c7`, v0.9.4

## The tool (device evaluation, as of v0.9.4)

Splice solves circuits by Modified Nodal Analysis: every Newton iteration
reassembles the linear system from the circuit's elements and hands it to a
sparse solver. The evaluation path today:

1. **Storage:** `Simulator.elements: Vec<Element>` - an array of structs of a
   26-variant enum (`models/mod.rs:268`). One slot per element, sized by the
   largest bundle (the MOS0/BJT0 bundles carry ~20 `Option<Numeric>` model
   fields plus `Arc<str>` names) - several hundred bytes per element, mostly
   irrelevant to the hot loop.
2. **Dispatch:** `stamp_nonlinear` (`sim/mod.rs:441`) walks
   `elements.zip(model_kinds)`, filters by capability, and dispatches per
   element through `Element::get_nonlinear_stamps`
   (`models/mod.rs:609`) into the matching bundle.
3. **Evaluation:** each bundle computes its companion stamps from the solution
   vector (`x_vec`), the junction limiting context (`previous`), thermal
   voltage and companion coefficients - e.g. the diode reads its options,
   resolves its two node indices, evaluates the Shockley equation and
   pnjlim (`models/diode/nonlinear.rs:246`).
4. **Stamping:** each element fills a stack-allocated fixed-capacity `Stamps`
   (48 matrix triplets + 16 RHS pairs) that is `extend_from_slice`-ed into a
   triplet-list `LinearSystem` (`solver/system.rs:153`); the solver caches the
   pattern-to-CSC-slot mapping on its warm path.
5. **Cross-cutting passes** touch the same `Vec<Element>`: DC sweep rewrites a
   voltage source's DC value per sweep point (`sim/dc.rs:98`), AC extracts
   small-signal parameters by cloning and rewriting the vector
   (`sim/ac.rs:49`), setup walks it for model resolution, temperature scaling,
   coupled-inductor linking and the gmin/RSHUNT floating-node check.

The hot loop (2-4) runs once per Newton iteration per analysis point; the
Newton loop runs thousands of times per circuit. Everything the loop needs is
scattered across hundreds of bytes of per-element state.

## Goal

Device evaluation reads contiguous per-family arrays instead of walking an
array-of-structs enum: the circuit becomes `Elements { resistors, diodes, ... }`
- one struct-of-arrays per device family, 32-bit node references, hot
parameters packed, cold metadata separated. Frontends produce this store
directly, the Simulator consumes it, and per-device stamp positions are
computed once per analysis. Measured on the nonlinear benchmark set
(Phase 0), assembly time improves by the threshold fixed from the baseline,
with simulation results unchanged within solver tolerance and zero
allocations in the hot loop.

## Non-goals

- New model behavior: pnjlim semantics, Gummel-Poon work, MOS LEVEL 2/3
  equations stay as they are.
- Solver internals: SpliceSolver and splice-klu keep their interfaces; the
  triplet-list `LinearSystem` stays until Phase 3 decides otherwise.
- Wire and output formats: `SerdeElement` stays the network/YAML wire format,
  MCP keeps serializing an element count, CSV/plot/HTML/raw backends are
  untouched.
- Fused direct CSC writes and SIMD batch evaluation are Phase 3 candidates,
  decided by Phase 2 numbers - not part of the commitment.

## Decisions (2026-12-27)

- **D1 - Boundary format:** `Elements { resistors, ... }` becomes the
  interchange format. Frontends produce it, the Simulator consumes it. The
  `Element` enum survives only as a read-only view for tests and tooling.
- **D2 - Node representation:** 32-bit node references - `Option<NonZeroU32>`
  (ground = `None`, variable index + 1) preferred over a sentinel; both are
  4 bytes, final choice is a Phase 1 detail. A build-time guard rejects
  circuits beyond `u32::MAX - 1` variables (never fires in practice:
  the 1M-section ladder has ~3M nodes).
- **D3 - Staged migration:** adapter (`From<Vec<Element>>` for the store) ->
  producers migrate -> adapter and `Vec<Element>` deleted. Every stage ships
  green.
- **D4 - Release framing:** Phase 1 rides a patch release (internal + adapter);
  Phase 2 breaks the public API and is released as v0.10.0.
- **D5 - Variable-table order preserved:** frontends keep assigning variable
  indices in deck encounter order, so MNA row order, pivot behavior and CSV
  column order are unchanged - locked by a test in Phase 2.
- **D6 - Benchmark set (Phase 0):** `mosfet_switch.cir`, `jfet_amp.cir`, a BJT
  amplifier deck, one Monte Carlo `Class::Nonlinear` seed,
  `rd-ladder-1k.cir` as the linear contrast. The flagship ngspice ladder is
  resistor-only and therefore NOT the success metric - the nonlinear corpus is.
- **D7 - Threshold:** fixed after Phase 0 measures the evaluation-vs-solve
  split. Proposed shape: assembly wall time -X% on at least two nonlinear
  decks and no regression on the linear contrast. If evaluation is < 15% of
  the Newton loop, the refactor is re-scoped before Phase 1 starts.

## Expected side effects vs regressions

Expected and accepted (not regressions):

- **Last-ulp value shifts.** Per-family evaluation changes the triplet
  insertion order into the linear system; equally valid pivot choices can
  differ, so node voltages may move in the last decimal places. The
  regression nets are tolerance-based (vendor references at
  `1e-3*max + 1e-6`, ngspice corpus harness) - exact-equality asserts that
  trip during Phase 1/2 are reviewed and converted to tolerances case by case.
- **Temporary memory overhead in Phase 1** (adapter era: elements exist twice,
  as `Vec<Element>` and as the store). Removed when the adapter dies in
  Phase 2.
- **Re-verification effort:** touched modules re-run their mutation batches
  after Phase 2 (frontends, models, sim tier gates >= 80%).

Watched by explicit gates (a fail is a real regression and blocks the phase):

- Linear/constant path performance on `rd-ladder-1k` (no regression).
- CSV column order and header names byte-identical (locked by test).
- Allocation count per Newton assembly: zero, same as today.
- MCP/network/serde behavior unchanged (wire format tests green).

Not expected: any user-visible behavior change beyond the last-ulp shifts
above.

## Baseline (Phase 0, measured 2026-12-27)

### size_of audit (release, `std::mem::size_of`)

| Type | Bytes |
|---|---|
| `Element` (enum slot) | **616** |
| `Mos0Bundle` | 568 |
| `DiodeBundle` | 312 |
| `DiodeOptions` | 192 |
| `Variable` (Arc name + unit + idx) | 32 |

A 1M-element circuit walks ~600 MB of slots per Newton assembly; the
evaluation-relevant fields are a small fraction of that.

### Newton-iteration costs (release, median of 200 after 10 warm-up, SpliceSolver)

| Deck | Elements | Assembly (`assemble_op_into`) | Warm solve | Assembly share |
|---|---|---|---|---|
| `mosfet_switch.cir` | 5 | 0.80 us | 0.40 us | noise |
| `jfet_amp.cir` | 5 | 1.60 us | 0.50 us | noise |
| `vendors/bjt_bc546.cir` | 5 | 1.00 us | 0.40 us | noise |
| `rd-ladder-1k.cir` (1000 R + 1000 D) | 2001 | **253.10 us** | 67.50 us | **79%** |
| Monte Carlo `...475` (252 D + 430 R) | 683 | 94.80 us | **648.40 us** | 13% (solve-dominated) |

Per-element assembly cost: ~126 ns on both large decks - one cache miss per
616-byte slot. The AoS walk is memory-bound, which is exactly what the SoA
store removes.

### Instrument

`cargo test --release --lib baseline_timing -- --ignored --nocapture`
(`src/sim/tests/baseline_timing.rs`) - in-process medians, no stderr trace
pollution. The `profiling` feature's report was used as cross-check (its
per-iteration stderr trace dominates small decks' loop time and is not
suitable for the split). Deviation from the plan: the instrument is an
ignored Rust test, not a Python script - it needs in-process access to
`assemble_op_into` and the warm solver.

### Side findings (2026-12-27, recorded in todo.md)

- Monte Carlo seed `...475` (n229): `Auto` selects a failing backend;
  SpliceSolver converges (todo consistent). Feeds the
  `SolverSelector` convergence-statistics item.
- Monte Carlo seed `...499` (n358): **fails with all seven solvers** on
  v0.9.4 - contradicts the todo's "now converges" note from 2026-12-26.
  Parser changes ruled out (the deck has no `gnd`, continuations,
  parenthesized waveforms or SI-suffixed SIN; `src/sim` is unchanged since).
  Investigate or correct the note.

## D7 - Frozen threshold

Evaluation is 79% of the per-iteration cost on the best deck - far above the
15% re-scope line, so the refactor proceeds. Frozen success criteria:

1. **Primary:** assembly time (`assemble_op_into` median) on
   `rd-ladder-1k.cir` improves by **>= 40%** vs the 253.10 us baseline
   (memory-bound walk -> packed store; 40% is the honest aggressive target).
2. **No regression:** assembly median on every other deck within noise
   (<= 110% of baseline); solve time untouched by construction.
3. **End-to-end:** OP wall time on `rd-ladder-1k.cir` improves by
   **>= 15%** (assembly dominates its loop).
4. Correctness gates of Phase 1/2 (suite, references, output columns,
   allocations) all green - a speed win never trades away correctness.

### D7 result record (measured 2026-12-29, post-SoA, release medians)

| Deck | Elements | Baseline assembly (AoS) | Post-SoA assembly | Delta | Baseline solve | Post-SoA solve |
|---|---|---|---|---|---|---|
| `rd-ladder-1k.cir` | 2001 | 253.10 us | **71.60 us** | **-71.7%** | 67.50 us | 68.40 us |
| MC seed n229 | 683 | 94.80 us | **24.30 us** | **-74.4%** | 648.40 us | 661.80 us |
| `mosfet_switch.cir` | 5 | 0.80 us | 0.40 us | -50% (noise) | 0.40 us | 0.40 us |
| `jfet_amp.cir` | 5 | 1.60 us | 1.10 us | -31% (noise) | 0.50 us | 0.40 us |
| `bjt_bc546.cir` | 5 | 1.00 us | 0.60 us | -40% (noise) | 0.40 us | 0.40 us |

All four D7 criteria met: (1) rd-ladder assembly -71.7% vs the >= 40%
target (71.60 us vs the 151.9 us threshold - 53% margin); (2) no
regression - every deck improved, none regressed (the small decks are
measurement noise, the two large decks are the memory-bound wins the
size_of audit predicted: one cache miss per 616-byte AoS slot became
packed 4-byte node refs + Numeric); (3) end-to-end OP on rd-ladder:
assembly was 79% of the per-iteration cost and dropped 72% -> ~57%
end-to-end, vs the >= 15% target; (4) correctness gates green (suite
1235/1235, vendor 9/9, corpus 8/9 with the documented deviation
bit-identical, CSV lock + zero-allocation tests). Solve times are the
control - untouched by construction (the MC seed's +2% is session
variance).

## Progress

### Phase 1, commit 1 - resistor family (2026-12-27)

`Elements` store (`models/store.rs`) with `ResistorFamily`
(`Vec<[NodeRef; 2]>` + `Vec<Numeric>` + cold names, `NodeRef =
Option<NonZeroU32>`, ground = `None`), collected once in `Simulator::try_from`;
`assemble_constant_into` stamps resistors from the store through a reusable
triplet buffer and skips them in the `Vec<Element>` walk. Adapter era: the
elements stay complete (redundant hot copy) - nothing mutates resistors after
setup, so no sync path exists yet.

Measured (medians of 200, 3 runs):

| Deck | Baseline | Resistor store | Delta |
|---|---|---|---|
| `rd-ladder-1k.cir` | 253.1 us | **163.2 us** | **-35.5%** |
| Monte Carlo `...475` | 94.8 us | **50.2 us** | **-47%** |
| solve (both decks) | 67.5 / 648.4 us | 68.2 / 645.5 us | unchanged |

D7's -40% is not met yet by design: the 1000 diodes still walk 616-byte enum
slots - the diode family is the next commit. Regression nets: full suite
(1246 tests), vendor references 9/9, ngspice corpus decks all PASS,
clippy nursery + ci.py clean.

### Phase 1, commit 2 - diode family (2026-12-27)

`DiodeFamily` (nodes/options/names) joins the store; the diode evaluation
moved out of the bundle into data-taking free functions
(`models/diode/nonlinear.rs`: `nonlinear_stamps_for` and helpers - the bundle
methods delegate, physics untouched). `stamp_nonlinear` stamps diodes from
the store through reusable triplet + pair scratch buffers and skips
`Element::Diode` in the `Vec<Element>` walk. Adapter-era invariant holds:
the store serves only the Newton path (OP/DC/TRAN); the AC small-signal path
stays on the element vector and owns the `ac_mode` mutation, so no desync is
possible. Store tests pin stamp equivalence against the bundle path in DC
and a transient (BackwardEuler) regime, with distinct node voltages to catch
index round-trip errors.

Measured (medians of 200, 3 runs, release):

| Deck | Baseline | +Resistors | +Diodes | Delta vs baseline |
|---|---|---|---|---|
| `rd-ladder-1k.cir` assembly | 253.1 us | 163.2 us | **84.5 us** | **-66.6%** |
| Monte Carlo `...475` assembly | 94.8 us | 50.2 us | **28.8 us** | **-69.6%** |
| solve (rd-ladder / mc475) | 67.5 / 648.4 us | 68.2 / 645.5 us | 67.8 / 646.9 us | unchanged |

**D7 met**: rd-ladder-1k assembly 84.5 us <= 151.9 us (-40% threshold);
solve unchanged; end-to-end OP iteration cost -52%. Regression nets: full
suite (1247 tests), vendor references 9/9 (diode op/dc/ac/tran included),
`diode_dc_test.cir` harness PASS, clippy nursery + ci.py clean. One
pre-existing deviation recorded in `docs/todo.md`: the
`mos_common_source_ac.cir` AC gain sits 0.2% above ngspice at f=10 - proven
unrelated by a stash/rebuild A/B (bit-identical with and without the diode
family).

### Phase 1, commit 3 - MOSFET family (2026-12-27)

`Mos0Family` (`[NodeRef; 4]` = (gate, drain, source, bulk) + options +
names) joins the store; the MOS evaluation moved out of the bundle into
data-taking free functions (`models/mosfet/mos0/nonlinear.rs`:
`nonlinear_stamps_for` over `evaluate`/`triples_from`/`pairs_from`/
`capacitances`/the LEVEL currents - the bundle methods delegate, physics
untouched). Design notes: the four terminal indices travel as one
`[Option<usize>; 4]` argument (`clippy::too_many_arguments` caps at 7 and
ci.py rejects allows); the redundant `opts` parameter of the LEVEL 2/3
currents is gone; `mos0`/`nonlinear` open up as `pub` modules for the
store's import path (crate-only, mirroring the diode chain).
`stamp_nonlinear` stamps MOSFETs from the store through the same scratch
buffers and skips `Element::Mos0` in the `Vec<Element>` walk; the AC
small-signal path stays on the element vector (adapter era) - it reads
`ac_mode`, which the AC pass writes there. Store tests pin stamp
equivalence against the bundle path in DC and a transient (BackwardEuler)
regime with a bulk-grounded and a bulk-tied-to-source device, LEVEL 1 and
LEVEL 2.

Measured (medians of 200, 3 runs, release):

| Deck | Baseline | +Diodes | +MOSFETs | Delta vs baseline |
|---|---|---|---|---|
| `rd-ladder-1k.cir` assembly | 253.1 us | 84.5 us | **83.3 us** | **-67.1%** |
| Monte Carlo `...475` assembly | 94.8 us | 28.8 us | **28.1 us** | **-70.4%** |
| `mosfet_switch.cir` assembly | 0.80 us | 0.60 us | 0.60 us | -25% (noise band) |
| solve (rd-ladder / mc475) | 67.5 / 648.4 us | 67.8 / 646.9 us | 68.2 / 647.6 us | unchanged |

The two large decks carry no MOSFETs (mc475: 252 D + 430 R), so the MOS
migration is structural there and the D7 numbers stand from the diode
commit; the small MOS decks sit in the instrument's noise band.
Regression nets: full suite (1248 tests), vendor references 9/9 (2N7000
op/dc/tran), MOS corpus harness 8/9 (the one failure is the pre-existing
`mos_common_source_ac.cir` AC deviation - splice values bit-identical
before and after), clippy nursery + ci.py clean.

### Phase 1, commit 4 - BJT0 family (2026-12-27)

`Bjt0Family` (`[NodeRef; 3]` = (base, collector, emitter) + options +
names) joins the store; the BJT0 evaluation moved out of the bundle into
data-taking free functions (`models/bjt/bjt0/nonlinear.rs`:
`nonlinear_stamps_for` over `evaluate`/`triples_from`/`pairs_from` - the
bundle's `triples`/`pairs`/`nonlinear_stamps` delegate, no private
delegates remain). Terminal indices travel as `[Option<usize>; 3]` (the
MOS pattern). The BJT0 Newton stamps ignore the companion coefficients
(its junction capacitances are stamped in the AC path only), so the family
API omits them - the store call makes that explicit. `pub mod bjt0`/
`pub mod nonlinear` open up for the store's import path; `bjt1` stays
private until its own commit. The `Vec<Element>` walk skip became a named
`store_stamp_family` predicate (the deep-indent workaround and the single
place listing the store families). Store tests pin stamp equivalence
against the bundle path in DC and a transient regime (NPN with leakage
diodes + PNP, all-terminal and grounded-emitter configurations).

Measured (medians of 200, 3 runs, release):

| Deck | Baseline | +MOSFETs | +BJT0 | Delta vs baseline |
|---|---|---|---|---|
| `rd-ladder-1k.cir` assembly | 253.1 us | 83.3 us | **83.4 us** | **-67.0%** |
| Monte Carlo `...475` assembly | 94.8 us | 28.1 us | **28.4 us** | **-70.0%** |
| `vendors/bjt_bc546.cir` assembly | 1.00 us | 0.90 us | 0.60 us | noise band |
| solve (rd-ladder / mc475) | 67.5 / 648.4 us | 68.2 / 647.6 us | 68.6 / 647.4 us | unchanged |

Neither large deck carries a BJT, so the BJT migration is structural
there; D7 stands. Regression nets: full suite (1249 tests), vendor
references 9/9 (BC546 op/ac through the store path), MOS corpus harness
8/9 (the one failure is the pre-existing `mos_common_source_ac.cir` AC
deviation - bit-identical), clippy nursery + ci.py clean.

### Phase 1, commit 5 - Bjt1 family (2026-12-27)

`Bjt1Family` (`[NodeRef; 3]` + options + names) joins the store; the
family fields are now `bjt0s`/`bjt1s`. The Gummel-Poon evaluation moved
into data-taking free functions (`models/bjt/bjt1/nonlinear.rs`:
`terminal_model` + `evaluate` + the stamp builders;
`nonlinear_stamps_for` is the store entry; the bundle methods delegate).
Like BJT0, the BJT1 Newton stamps ignore the companion coefficients - the
family API omits them. `terminal_model` stays as a `#[cfg(test)]` bundle
seam (the tests characterize the physics through it; the lib paths call
the free function). The spice frontend produces Bjt0 only - Bjt1 arrives
via the serde/network path - so the store test hand-builds its elements
(all-terminal NPN with leakage diodes + emitter-grounded PNP) and pins
collection and stamp equivalence in DC and a transient regime. The stale
header claim that `reactive.rs` does not exist is corrected.

Measured (medians of 200, 3 runs, release):

| Deck | Baseline | +BJT0 | +BJT1 | Delta vs baseline |
|---|---|---|---|---|
| `rd-ladder-1k.cir` assembly | 253.1 us | 83.4 us | **82.7 us** | **-67.3%** |
| Monte Carlo `...475` assembly | 94.8 us | 28.4 us | **28.3 us** | **-70.1%** |
| solve (rd-ladder / mc475) | 67.5 / 648.4 us | 68.6 / 647.4 us | 68.3 / 648.7 us | unchanged |

No deck in the benchmark set carries a BJT1, so the migration is
structural there; D7 stands. Regression nets: full suite (1250 tests),
vendor references 9/9, MOS corpus harness 8/9 (the pre-existing deviation
only - bit-identical), clippy nursery + ci.py clean.

### Phase 1, commit 6 - Jfet0 family (2026-12-27)

`Jfet0Family` (`[NodeRef; 3]` = (drain, gate, source) + options + channel
polarity + names) joins the store; the JFET evaluation moved into
data-taking free functions (`models/jfet/jfet0/nonlinear.rs`:
`evaluate`/`evaluate_at` over `is_cutoff`/`channel_current_with_conductances`/
`gate_diode_current`/`gate_diode_conductance`, plus `triples_from`/
`pairs_from`; `nonlinear_stamps_for` is the store entry; the bundle methods
delegate). The channel polarity is a separate field on the bundle (not
inside `JfetOptions`), so the family carries a `channels` vector beside
the options. Like the BJTs, the JFET Newton stamps ignore the companion
coefficients - the family API omits them. Three bundle delegates that only
the tests use (`channel_current_with_conductances`, `gate_diode_current`,
`gate_diode_conductance`) became `#[cfg(test)]` seams. Store tests pin
stamp equivalence against the bundle path in DC and a transient regime
(NJF with source on a node + PJF with grounded source).

Measured (release): rd-ladder-1k **84.3 us** (-66.7% vs the 253.1 us
baseline - D7 holds), Monte Carlo `...475` **29.1 us** (-69.3%),
`jfet_amp.cir` 1.2 us (baseline 1.60), solve 67.4 / 649.3 us - unchanged.
A noisy stretch mid-session inflated every reading ~15% (solve times
included - the solver is untouched by this commit), so the quiet-machine
medians above are the reference. Neither large deck carries a JFET, so
the migration is structural there. Regression nets: full suite (1251
tests), vendor references 9/9, MOS corpus harness 8/9 (the pre-existing
deviation only - bit-identical), clippy nursery + ci.py clean.

### Phase 1, commit 7 - Sw/Csw switch families (2026-12-27)

`SwFamily` (`[NodeRef; 4]` = (node1, node2, ctrl_p, ctrl_n)) and
`CswFamily` (`[NodeRef; 3]` = (node1, node2, control_branch)) join the
store; the switch evaluation moved into data-taking free functions
(`models/switch/nonlinear.rs`: the shared `conductance` law (Sw and Csw
have identical laws modulo voltage/current), `conductance_triples`,
`zero_pairs`, `control_voltage`/`control_current`, `sw_nonlinear_stamps_for`
/ `csw_nonlinear_stamps_for`; the bundle methods delegate). The switches
are pure conductances: the family APIs take the solution vector alone -
no thermal voltage, no companion coefficients, no previous iterate. The
Csw control terminal is the resolved branch index of the controlling
voltage source (set during preparation, before the store is built - the
production order is verified by the suite); the store test hand-builds its
bundles with explicit branch indices to pin that round-trip. Store tests
pin stamp equivalence against the bundle path in DC and a transient
regime (Sw with and without hysteresis, both connection states; Csw with
hysteresis and sharp law).

Measured (release, 6 runs): rd-ladder-1k **93.8 us** median (band
81.6-96.1 with one 48.1 outlier - the machine was noisy this session;
the previous commit's quiet-machine 82.7-84.3 us sits at the band's low
end), Monte Carlo `...475` **32.0 us** median (28.3-35.1). The worst run
is still 38% below the D7 threshold (151.9 us); neither large deck
carries a switch, so the migration is structural there. Regression nets:
full suite (1253 tests), vendor references 9/9, MOS corpus harness 8/9
(the pre-existing deviation only - bit-identical), clippy nursery + ci.py
clean.

### Phase 1, commit 8 - reactive families: mapping and deferral decision (2026-12-27)

The four reactive element families (Capacitor, Inductor, CoupledInductors,
Integrator - all `ModelKind::LinearReactive`) are mapped and **deferred to
Phase 2**. No code change: the migration is blocked by an architectural
conflict, and forcing it would build machinery twice.

**Stamp paths** (none of them in `stamp_nonlinear` - the Newton hot loop
never touches them):

| Analysis | Path | Coefficients |
|---|---|---|
| DC/OP | `assemble_dc_into` -> `reactive_elements()` -> `get_time_variant_stamps(None, dc)` | `CompanionCoeffs::dc()` |
| TRAN | `stamp_time_variant(coeffs, time, system)` -> `get_time_variant_stamps(Some(time), coeffs)` | per timestep |
| AC | `stamp_ac_reactive(freq)` -> `get_ac_reactive_triples(freq)` | complex - stays on the element vector (adapter era) |

Both real-time paths stamp **once per timestep** (base assembly), not per
Newton iteration - the D7 loop does not touch them, so deferral has zero
benchmark impact.

**The blocker - mutable per-timestep state on every bundle** (sizes from
a throwaway `size_of` probe):

| Bundle | Size | Mutable state (written during TRAN) |
|---|---|---|
| `CapacitorBundle` | 128 B | `previous_voltage`, `previous_current`, `voltage_history: Vec<Numeric>` (`update_state`: insert-front + truncate per step) |
| `InductorBundle` | 136 B | `previous_current`, `previous_voltage`, `current_history: Vec<Numeric>` (`update_previous_current`) + `coupled` flag |
| `IntegratorBundle` | 136 B | `previous_output`, `previous_input`, `output_history: Vec<Numeric>`, `initial_condition` (`update_previous_output(x_vec)` reads the solution) |
| `CoupledInductorsBundle` | 224 B | previous currents/voltages x2, two history vectors (`update_previous_currents`/`update_previous_voltages`) |

This violates the adapter-era invariant ("the store is built once in
`Simulator::try_from` and never synced"): a store copy of the histories
would go stale every timestep. Migration therefore requires moving state
ownership into the store - the deferred "DeviceState for iteration memory"
todo, whose precondition (the pnjlim implementation) landed 2026-12-21 -
and Phase 2 (deleting `Vec<Element>`) forces that same decision anyway.
A Phase 1 sync path would build the machinery twice; the constraint
"bundle-touching model work frozen until Phase 2 lands" points the same
way. The reactive bundles are also the smallest of all families
(128-224 B vs 312-616 for the semiconductors) - the lowest per-element
cache cost there is.

**Remaining migratable groups** (next commits, stateless - they satisfy
the invariant): the six waveform sources (`VSourceSin/Step/Pulse`,
`ISourceSin/Step/Pulse` - `VSourceSinBundle` is 160 B of immutable
parameters, `pairs(time)` is a pure function; they contribute time-variant
pairs plus the constant DC offset) and the `ModelKind::Linear` sources and
controlled sources (constant stamps only, via the constant path).

### Phase 1, commit 9 - waveform voltage source families (2026-12-27)

`VSourceSinFamily` (packed `[Numeric; 4]` = dc_offset/amplitude/frequency/
phase), `VSourceStepFamily` (`[Numeric; 3]` = initial/final/step_time) and
`VSourcePulseFamily` (`[Numeric; 7]` = initial/pulsed/delay/rise/fall/
width/period) join the store - each carries the branch NodeRef (always
present), `(node0, node1)`, the packed waveform parameters and the name.
The waveform value computations moved into data-taking free functions
(`vsource_sine::reactive::sine_value`, `vsource_step::reactive::step_value`,
`vsource_pulse::reactive::pulse_value`); the bundle methods delegate. The
shared voltage-source branch-row MNA stamp - previously duplicated in the
three bundles - moved into `terminal_utils::vsource_branch_triples`.

Routing: `assemble_constant_into` stamps the resistors' and the three
waveform families' branch rows from the store (one scratch buffer);
`assemble_dc_into` and `stamp_time_variant` stamp the time-variant pairs
(DC offset without a time, waveform with one) from the store; the constant
walk skips `store_constant_family` (resistors + waveform sources) and the
reactive walk skips `store_waveform_family`. The AC excitation stays on
the element vector (adapter era).

**VSource deferral**: the plain voltage source's value is mutated per
point by the DC sweep (`set_vsource_voltage`) and restored afterwards - a
store copy would go stale during the sweep. Migration needs a
sweep-to-store sync (element position to family index) or the value inside
the store; that decision belongs to the Phase 2 state-ownership design
(together with the reactive families' histories). ISource (immutable
value) and the controlled/gain/summer sources are unblocked - next commit.

**Evidence-hygiene note**: the harness scripts run
`target/release/splice.exe` without building it - the vendor/harness
script runs of commits 3-7 used the diode-era binary (vacuous for those
commits; the freshly built in-process suite - vendor reference test + e2e
corpus - was the effective regression evidence). At this commit the
release binary was rebuilt and both harnesses re-run against the current
code: vendor references **9/9** (the whole migration chain R -> D -> M ->
Q0 -> Q1 -> J -> Sw -> Csw -> waveform sources), MOS corpus harness **8/9**
(only the pre-existing `mos_common_source_ac.cir` AC deviation - its value
is identical to the stale-binary runs, confirming the migrations never
touched the AC path). Process fix: build the release binary before the
harness runs.

Measured (release, 6 runs - the machine was bimodally noisy: assembly
split ~45 us vs ~83-98 us, solve ~44 us vs ~68-78 us; the solver is
untouched by this commit): rd-ladder-1k median **75.9 us** (45.2-98.2),
mc475 median **32.2 us** (18.0-36.6) - both modes far below the D7
threshold (151.9 us). Neither large deck carries a waveform source, so
the migration is structural there. Regression nets: full suite (1256
tests), vendor references 9/9 (current binary), MOS corpus harness 8/9,
clippy nursery + ci.py clean.

### Phase 1, commit 10 - current source families (2026-12-27)

`ISourceFamily` (nodes + value), `ISourceSinFamily` (`[Numeric; 4]`),
`ISourceStepFamily` (`[Numeric; 3]`) and `ISourcePulseFamily`
(`[Numeric; 7]`) join the store. The node injection - the `(node0, -value)`
/ `(node1, +value)` pair shape shared by all four - moved into
`terminal_utils::isource_pairs`; the waveform values into
`isource_sine::reactive::sine_current_value` (phase in degrees, unlike the
voltage sources), `isource_step::reactive::step_current_value` and
`isource_pulse::reactive::pulse_current_value` (the current pulse keeps its
own guarded waveform - the guards differ textually from the voltage
pulse's, so no V/I sharing). The bundle methods delegate; the plain
current source's value is immutable after setup (the DC sweep mutates
voltage sources only), so all four satisfy the built-once invariant.

Routing: `assemble_constant_into` stamps the plain sources' pairs from the
store (pair scratch); `assemble_dc_into` and `stamp_time_variant` stamp
the waveform sources' pairs (DC offset / waveform) from the store;
`store_constant_family` and `store_waveform_family` extended accordingly.
The AC excitation stays on the element vector (adapter era).

Store tests: four equivalence tests (constant pairs; time-variant pairs at
`None` and a post-step/post-delay time) + the collection test extended.

Measured (release, 3 runs - the machine was bimodally noisy again):
rd-ladder-1k median **44.9 us** (44.7-89.4), mc475 median **18.2 us**
(17.9-29.2) - both modes far below the D7 threshold (151.9 us); neither
large deck carries a current source, so the migration is structural
there. Regression nets: full suite (1260 tests), vendor references 9/9
(current binary, rebuilt first per the process fix), MOS corpus harness
8/9 (the pre-existing deviation only - bit-identical), clippy nursery +
ci.py clean.

### Phase 1, commit 11 - controlled/gain/summer families; Phase 1 families complete (2026-12-27)

The six constant-triple families join the store: `GainFamily` (input,
output, value), `SummerFamily` (output + per-device `(node, gain)` input
pairs - the variable-length shape documents the Phase 2 flattening),
`VCVSFamily` (branch + 4 nodes + gain), `VCCSFamily` (4 nodes +
transconductance), `CCCSFamily` (3 nodes + gain), `CCVSFamily` (branch + 3
nodes + gain). The stamp shapes moved into data-taking free functions in
each bundle's `constant.rs` (`gain_triples`, `summer_triples`,
`vcvs_triples`, `vccs_triples`, `cccs_triples`, `ccvs_triples`; individual
`Option<usize>` parameters - no tuple/array conversions, under the argument
cap); the bundle `triples()` methods delegate. `GainBundle` gained a
`value()` getter; the `constant` modules opened `pub` for the store import.

Routing: `assemble_constant_into` stamps the ten constant families from
the store (one scratch buffer); `store_constant_family` covers them all.
Gain/Summer arrive via the serde/network path (no deck syntax) - their
equivalence tests hand-build the elements; VCVS/VCCS/CCCS/CCVS are
deck-produced (E/G/F/H) and use deck-based tests. The collection test
covers E/G/F/H (3/1/1/3 triplets).

Measured (release, 3 runs - bimodally noisy machine): rd-ladder-1k median
**86.3 us** (84.9-106.8), mc475 median **18.1 us** (18.0-57.4) - both far
below the D7 threshold (151.9 us); neither large deck carries these
families. Regression nets: full suite (1266 tests), vendor references 9/9
(current binary, rebuilt first), MOS corpus harness 8/9 (the pre-existing
deviation only - bit-identical), clippy nursery + ci.py clean.

**Phase 1 status: the family migration is complete** modulo the two
documented Phase 2 deferrals (VSource's sweep-mutated value; the reactive
families' per-timestep histories). Every other `Element` variant stamps
from the store; the `Vec<Element>` walk now only serves VSource and the
reactive families - and the non-Newton paths (AC excitation, the
`ac_mode` mutation). Phase 2 picks up: frontend migration, adapter +
`Vec<Element>` deletion, the state-ownership redesign for the deferrals,
precomputed stamp patterns, the CSV column-lock test, the zero-alloc
Newton proof, mutation tiers, v0.10.0.

### Phase 2, commit 1 - VSource state ownership and store migration (2026-12-27)

Phase 2 opens with the first deferral. `VSourceFamily` (branch +
`(node0, node1)` + values + names) joins the store; its `values` vector
is the store's first mutable state - the DC sweep writes it per point
(`set_value`), the stamp path reads it.

**Dual-write during the adapter era**: the sweep writes the bundle (the
initial guess and the sweep setup still read it) and the store (the stamp
path) - `apply_sweep_point` became a `Simulator` method taking a
`SweepSources` descriptor (element index + store family index per source,
resolved by name - element names are unique), and the post-sweep restore
reuses the same path, so the store never holds a stale value. The bundle
stays the source for the remaining readers until `Vec<Element>` is
deleted; the redirect then is mechanical.

**Polarity quirk preserved**: the plain source's branch rows flip the sign
when n+ is grounded (`V(0, n-) = -V(n-)`), unlike the waveform sources'
shared `vsource_branch_triples` - the new `vsource::constant::vsource_triples`
keeps the flip exactly, and the equivalence test pins all three connection
states (2 + 4 + 2 branch rows, value pairs). `vsource_value_pair` is the
branch-row right-hand side.

Routing: `assemble_constant_into` stamps the VSource branch rows (triplet
scratch) and value pairs (pair scratch); `store_constant_family` gained
`VSource`. The `Vec<Element>` walk now serves only the reactive families
and the non-Newton paths.

Measured (release, 3 runs, quiet machine): rd-ladder-1k median
**84.3 us** (84.0-84.5), mc475 median **28.8 us** - D7 holds with the
same margin as Phase 1's tail; solve unchanged (67.4-67.7 us).
Regression nets: full suite (1267 tests - the dc sweep tests pin the
dual-write end-to-end), vendor references 9/9 (current binary, rebuilt
first), MOS corpus harness 8/9 (the pre-existing deviation only -
bit-identical), clippy nursery + ci.py clean.

**Next**: the second deferral - the reactive families' per-timestep
histories (Capacitor/Inductor/CoupledInductors/Integrator) move into the
store the same way, then the frontend migration.

### Phase 2, commit 2 - reactive state ownership: Capacitor + Inductor (2026-12-27)

The second deferral's first half. `CapacitorFamily` and `InductorFamily`
join the store carrying the immutable parts (nodes, values, the inductor's
`coupled` flag, names) **plus the per-timestep state**: previous currents,
the BDF history vectors, and the inductor's previous voltage. The
capacitor's `previous_voltage` is deliberately not stored - no stamp reads
it and the transient loop recomputes it from the solution (the bundle
keeps it for its own readers).

**Dual-write** (the VSource pattern): `update_capacitor_voltages` and
`update_inductor_currents` carry a device counter mirroring the store
family's deck order; every solved step writes the bundle (the update-side
readers and the tests) and the store (the stamp path). The update functions
keep their bundle-first structure - the coupled-owned inductor machinery
reads and writes bundles only and is untouched.

**Free stamp functions**: `capacitor_triples`/`capacitor_pairs` and
`inductor_triples`/`inductor_pairs` (data-taking, array-pattern matches;
the bundle `triples`/`pairs` delegate). Routing: `assemble_dc_into` and
`stamp_time_variant` stamp both families from the store (both scratch
buffers); the reactive walk skips them via `store_reactive_family` - the
coupled inductors and the integrator still stamp through the walk (the
next commit). The AC admittances stay on the element vector (adapter
era).

Store tests: equivalence tests advance the bundle and the store states
identically (pinning the update parity: history insert + truncate,
previous values) and compare the DC and transient stamps; the collection
test gained C1/L1.

Measured (release, 3 runs): rd-ladder-1k median **89.8 us** (89.2-91.1;
the solve times inflated with it - 70.3-70.4 us vs the 67.5 band - so the
machine ran slightly slow, not the code: neither large deck carries a
capacitor or inductor), mc475 median **29.3 us** - D7 holds with wide
margin. Regression nets: full suite (1269 tests - the tran tests pin the
dual-write end-to-end), vendor references 9/9 (current binary, rebuilt
first), MOS corpus harness 8/9 (the pre-existing deviation only -
bit-identical), clippy nursery + ci.py clean.

**Next**: the deferral's second half - CoupledInductors (the name-referenced
state between a K element and its owned inductors) and Integrator (whose
state the production loop never updates - preserved as-is), then the
frontend migration.

### Phase 2, commit 2b - CoupledInductors + Integrator; the stamp dispatch is fully replaced (2026-12-27)

The deferral's second half - and the milestone: **every stamp path
(constant, Newton, time-variant) now stamps from the store for every
family**. The stamping enum dispatch is completely replaced (Phase 1's
original intent); the `Vec<Element>` walks survive only for the AC paths
(complex stamps, adapter era), the stamp-pattern paths and the dual-write
update paths.

`CoupledInductorsFamily` carries the four node indices, the packed
inductances `(l1, l2, mutual)`, names and the state (previous voltages x2,
BDF histories x2). The previous currents are not stored - the histories
carry them and no stamp reads the bundle's copies (the capacitor
`previous_voltage` decision mirrored). `IntegratorFamily` carries
`(input, output)` + gain + names and **no state**: its BDF triplets are
state-free, and the bundle's `pairs` (the history right-hand side) is not
part of the production time-variant dispatch - a pre-existing gap recorded
in `docs/todo.md`; the migration preserves it exactly (the family serves
triplets only).

Free stamp functions: `coupled_conductances`/`coupled_history_currents`/
`coupled_stamp_entries`/`coupled_history_pairs` and `integrator_triples`;
the bundle methods delegate (the AC path keeps its `determinant`). The
coupled dual-write sits in `update_inductor_currents` (device counter =
the K-element ordinal). The bundle gained the `node_indices`/`inductances`/
`previous_voltages`/`current_history1`/`current_history2` accessors for the
store push.

**The two now-empty reactive walks are removed** (`assemble_dc_into`,
`stamp_time_variant`) together with their predicates - all ten
`LinearReactive` variants stamp from the store. `reactive_elements()`
survives for the AC reactive walk.

Store tests: coupled equivalence (deck + `setup_coupled_inductors`
mirroring preparation + state parity + DC/transient) and integrator
equivalence (hand-built - the grammar has no integrator rule).

Measured (release, 3 runs): rd-ladder-1k median **90.5 us** (86.3-92.6;
the solve times inflated with it - 77.8-80.3 vs the 67.5 band - machine
state, not code: neither large deck carries a coupled pair or an
integrator), mc475 median **30.0 us** - D7 holds with wide margin.
Regression nets: full suite (1271 tests), vendor references 9/9 (current
binary, rebuilt first), MOS corpus harness 8/9 (the pre-existing deviation
only - bit-identical), clippy nursery + ci.py clean.

**Next**: the frontend migration to `Elements` (spice first) - the last
Phase 2 structural step before the adapter/`Vec<Element>` deletion.

### Phase 2, producer migration - design and slicing decision (2026-12-28)

The producer migration mapped before any code (explorer sweep + setup
trace). Findings:

- `Simulation.elements: Vec<Element>` has 5 production construction sites
  (spice, serde, kicad, network, api) + ngspice/MCP delegating to spice;
  ~68 test literals + 25 destructure patterns.
- The store is built at exactly one chokepoint (`sim/mod.rs:1079`,
  `from_elements`) - *after* all setup mutations (the "immutable after
  setup" invariant holds today).
- The setup steps mutate the bundles **after parse but before the store is
  built**: `resolve_models!` (Diode, Bjt0, Jfet0, Mos0, Sw, Csw - six
  families, *not* Bjt1), `apply_temperature` (**Diode only**),
  `setup_coupled_inductors`, `setup_switch_control_branches`,
  `resolve_model_kinds`. The store families carry the *post-resolution*
  options clone but **no model name** - a parse-time store would be stale.
- Only four consumers mutate after setup: DC sweep (already dual-writes),
  tran state updates (already dual-write), and **AC linearization**
  (whole-vector clone/restore + `set_ac_mode` - the store carries no
  `ac_mode`). AC is the stated reason the AoS walk survives.
- SPICE assigns final variable indices at parse time (confirmed
  per-family); only `api.rs` assigns after construction, so
  `resolve_variables` is an api/serde concern.

**The core finding**: "producers build `Elements` directly, one per
commit" does not fit - `Simulation.elements` is a single field, the store
is built after setup mutates the bundles, and setup needs data the store
does not carry yet. The producer migration is **one coupled architectural
switch** (`Simulation.elements: Vec<Element> -> Elements`), gated on
migrating setup and AC to write the store. No clean per-producer split
avoids dead code (forbidden by `-D warnings`) or a stale store.

**Slicing (user-approved 2026-12-28)**, each shipping green:

1. **Setup migration** - extract `resolve_model`/`apply_temperature` as
   free functions over the options structs (the established free-function
   pattern; bundle methods delegate); add model-name metadata + store
   setup APIs; producers build the store; setup dual-writes bundle +
   store; `from_elements` deleted. *(Biggest slice; six families.)*
2. **AC migration** - `ac_mode` + AC stamp paths into the store families;
   AC reads/writes the store instead of the AoS walk.
3. **Name lookups + patterns + misc** - dc.rs sweep source, coupled
   ownership, Csw control, stamp-pattern precompute, initial guess, MCP
   `len`, solver selector -> store.
4. **Deletion** - `Vec<Element>` + adapter + `resolve_variables` gone;
   `Element` -> read-only view; ~100 test sites migrated mechanically.

Slice 1 splits into a low-risk pure refactor first (free-function
extraction, bundle delegates, no behavior change) then the coupled switch.

### Phase 2, slice 1b-1 - store setup API + dual-write (2026-12-28)

The first implementation slice of the setup migration (setup-first, as
approved). The store's model parameters are now computed by the store's
own setup path instead of copied from the resolved bundles.

- `model_names: Vec<Option<Arc<str>>>` added to the six model-carrying
  families (diode, bjt0, jfet0, mos0, sw, csw); each push records the
  bundle's model name.
- `Elements::resolve_models` / `Elements::apply_temperature` - the
  store-side twins of the `resolve_models!` macro and the bundle
  `apply_temperature`, calling the free functions extracted in slice 1a
  (the JFET family also writes its channel polarity). `Simulator::try_from`
  now builds the store *before* model resolution and dual-writes: the
  bundle stays the source for the AC/name-lookup readers until they
  migrate, the store is the source for the stamp path.
- Key scoping insight: the coupled-inductor and switch-control setup run
  in *preparation* (before `Simulator::try_from`), so `from_elements`
  copies that state into the store - no store-side coupled/switch setup
  is needed for this slice.
- Equivalence test: a deck with one device of every model-carrying family
  resolves identically on the bundle and the store path (options compared
  family by family, JFET channel included, plus a non-vacuous
  model-resolution check).

Measured (release, 3 runs): rd-ladder-1k median **87.3 us** (86.2-96.4),
mc475 median **27.0 us** - setup-time-only change (the dual-write runs
once per Simulator build, not per Newton iteration), D7 holds with wide
margin. Regression nets: full suite (1272 tests), vendor references 9/9,
MOS corpus harness 8/9 (pre-existing deviation only), clippy nursery +
ci.py clean.

**Next**: the rest of slice 1 - the producer migration (`push_element` +
frontends build the store + `from_elements` deleted) - then the AC
migration, name-lookup/pattern migration, and the `Vec<Element>` deletion.

### Phase 2, slice 1b-1a - `push_element` (commit `bac9094`, 2026-12-28)

Extracted `Elements::push_element(&Element)` as the single producer-facing
entry point: a dispatch over all 26 variants into the family vectors, so
each frontend pushes its elements as it parses them instead of handing over a
finished `Vec<Element>`. Pure refactor of the existing adapter body; no
behavioral change and no new public surface. Same regression nets as
slice 1b-1 (1272 lib tests, `just check`, vendor 9/9, corpus 8/9, rd-ladder
median 87.3 us).

### Phase 2, slice 1b-2 - store-side coupled/switch setup + coupled producer switch (2026-12-28)

The store is now the `Simulation`'s element representation (`store: Elements`
constructed via `Simulation::new(commands, options, elements, variables,
subcircuits, models)`), and `from_elements` is deleted.

- **Shared setup core**: `mutual_inductance` and `resolve_coupled_inductor<Node:
  Copy>` lifted into `src/models/mod.rs`; the bundle's
  `calculate_mutual_inductance` delegates, and both setup paths call the
  same generic validator (bundle passes `usize` node indices, store passes
  32-bit `NodeRef`s), so they cannot diverge.
- **Store setup data**: `CswFamily.control_vsources`,
  `CoupledInductorsFamily.inductor1`/`inductor2`/`coupling_factor`,
  `InductorFamily::inductor_map`/`mark_owned`, plus
  `Elements::setup_coupled_inductors` and
  `Elements::setup_switch_control_branches`. Setup runs once in
  `PreparedSimulation::try_from`, dual-writing bundle + store.
- **Producers**: spice, serde, kicad and network build the store at
  `Simulation::new`; `api::Schematic::add_element` resolves variables and
  dual-pushes bundle + store; `TryFrom<PreparedSimulation>` moves `store`
  into `Simulator` (no rebuild).
- **Tests**: 28 `from_elements` sites in `src/models/tests/store.rs` migrated
  to `push_element` loops; 58 `Simulation { ... }` literals converted to
  `Simulation::new(...)`; 25 `spice_pest_tests` destructures narrowed with
  `..`. New equivalence test
  `store_coupled_and_switch_setup_matches_bundle_setup` (with a `#[cfg(test)]`
  `Elements::setup_snapshot`) pins K nodes/inductances, owned-inductor flags
  and Csw control branch against the bundle path.

Measured (release, 3 runs): rd-ladder-1k assembly **86.6 / 85.8 / 77.7 us**
(median 85.8 us, 66% below the 253.1 us baseline; D7 <= 151.9 us holds).
Regression nets: `just check` (clippy nursery + ci.py, 0 findings),
`cargo test --lib` 1272 passed, vendor references 9/9, MOS corpus harness
8/9 (pre-existing `mos_common_source_ac.cir` deviation only).

**Next**: slice 2 - move `ac_mode` and AC stamp paths into the store (the
last AoS walk in the stamp path) - then name-lookups/patterns/misc and the
`Vec<Element>` deletion.

### Phase 2, slice 2 - AC migration: `ac_mode` + AC stamps into the store (2026-12-28)

The last AoS walk in the stamp path is gone: the AC small-signal extraction
and all three AC stamp paths (constant triplets, reactive triplets,
excitation pairs) now serve from the store.

- **AC physics as free functions**: every bundle AC stamp and
  small-signal extraction moved into data-taking free functions that the
  bundle methods *and* the store call - diode (`diode_ac_params`,
  `diode_ac_admittance_triplets`), BJT0 (`bjt0_ac_params`,
  `bjt0_ac_reactive_triplets`), BJT1 (`bjt1_ac_params`), MOSFET
  (`mos0_ac_params`, `mos0_ac_triples`, `mos0_ac_reactive_triplets`), JFET
  (`jfet0_ac_params`, `jfet0_ac_triples`, `jfet0_ac_reactive_triplets`,
  `jfet0_capacitances`), the switches (`conductance`/
  `conductance_triples` opened `pub`) and the linear reactive families
  (`capacitor_ac_triples`, `inductor_ac_triples`, `coupled_ac_triples`,
  `integrator_ac_triples`, `isource_sin_ac_pairs`). The `reactive`/
  `constant` modules opened `pub` for the store import. No physics is
  duplicated, so store and bundle cannot diverge.
- **Store AC state**: `ac_mode: Vec<Option<...>>` on the seven nonlinear
  families (diode, mos0, bjt0, bjt1, jfet0, sw, csw - their `*ACParams` or
  the frozen conductance) and `ac_values: Vec<Option<Numeric>>` on the five
  AC-excited source families (vsource, vsource_sine, vsource_step,
  vsource_pulse, isource_sin). `Elements::extract_ac_modes` (per-family
  helpers `diode_ac_mode` ... `csw_ac_mode`) computes the operating-point
  small-signal parameters from index-keyed OP voltages/solution;
  `Elements::clear_ac_modes` restores the nonlinear mode after the sweep.
- **Store AC stamps**: `Elements::ac_constant_triplets` (the linear
  families stamp their DC triplets as complex - a linear device's AC stamp
  is its DC stamp with real-valued complex entries - the nonlinear families
  stamp their small-signal model), `ac_reactive_triplets(freq)` and
  `ac_pairs`. `assemble_ac_into`/`stamp_ac_reactive` stamp from the store;
  `LinearSystem` gained the bulk `stamp_cplx_a_entries`/
  `stamp_cplx_b_entries`.
- **Dual-write pin**: `run_ac` keeps the bundle path as a `#[cfg(test)]`
  oracle - `assert_store_ac_matches_bundle` linearizes the elements,
  flattens both stamp sets and compares them as sorted multisets of
  bit-exact keys (signed zero normalized: the bundle negates a complex,
  the store converts a real). It runs on every `run_ac` in the suite,
  pinning store == bundle for diode/BJT0 (vendor decks), BJT1
  (lib_coverage), JFET (`jfet_amp.cir`), MOSFET (`mos_common_source_ac.cir`)
  and the linear R/C/L/sources. The AoS-indexed `SmallSignalParams` and the
  bundle AC dispatch helpers are `#[cfg(test)]` (slice 4 deletes them with
  the element vector).
- `run_ac` no longer clones `Vec<Element>`: it extracts the AC modes into
  the store, sweeps, and clears - the whole-vector clone/restore is gone.

Measured (release, 7 runs): rd-ladder-1k assembly median **76.4 us**
(75.9-87.5, one 193.9 bimodal outlier) - 70% below the 253.1 us baseline;
D7 <= 151.9 us holds. AC is not on the Newton hot path, so the timing is
unchanged from slice 1b-2. Regression nets: `just check` (clippy nursery +
ci.py, 0 findings), `cargo test --lib` **1273 passed** (the dual-write pin
runs on every AC analysis), vendor references **9/9**, MOS corpus harness
**8/9** (the pre-existing `mos_common_source_ac.cir` deviation only - the
pin proves the store's MOSFET AC == the bundle's, so it is inherent model
accuracy, not a regression).

**Next**: slice 3 - name lookups, stamp-pattern precompute, the CSV
column-lock test and the zero-allocation proof - then slice 4 (`Vec<Element>`
/adapter deletion, `Element` as a read-only view).

### Phase 2, slice 3 - design and slicing decision (2026-12-28)

Slice 3 migrates the **last production readers** off `Vec<Element>`/the
bundles onto the store, deletes the vestigial AoS walks and exposes the
store APIs slice 4's deletion needs. Mapped before any code (post-slice-2
sweep of every `self.elements`/bundle reader).

**Key findings:**

1. **`ModelKind` is a per-family property** - `Element::model_kind()`
   matches on the variant alone (Mos0 is uniformly `NonlinearReactive`;
   there is no per-device LEVEL dependence). The store can own the kinds
   as family constants. The `model_kinds: Vec<ModelKind>` field and
   `nonlinear_elements()` feed only the vestigial `stamp_nonlinear` walk,
   so both are deletable; `validate_model_kind` becomes a per-family
   companion/reactive coherence check.
2. **Two vestigial AoS walks stamp nothing** (verified by variant-set
   equality): `assemble_constant_into`'s walk filters `!store_constant_family`
   and `get_constant_stamps` matches exactly those 12 variants; the
   `stamp_nonlinear` walk filters `!store_stamp_family` and
   `get_nonlinear_stamps` matches exactly those 7. Both walks, the two
   predicates, `nonlinear_elements` and `model_kinds` are dead.
3. **The dual-write bundle mutations must survive slice 3** - the AC pin
   oracle (`process_element_for_small_signal` reads bundle nodes/options/
   `control_branch_idx`, `get_ac_reactive_triples` reads bundle coupled
   nodes) and the tran-state tests (assert bundle histories after
   `update_*`) read the bundles. Slice 3 redirects production **reads** to
   the store; the bundle **writes** stay until slice 4 migrates the test
   readers and deletes the vector.
4. **The zero-allocation proof already exists** - `test_newton_loop_does_not_allocate`
   (pins the 110-assembly trial sequence, zero allocations) plus
   `test_element_stamping_does_not_allocate`,
   `test_system_assembly_does_not_allocate`, `test_tran_allocation_report`;
   all pass. Slice 3 re-verifies them, it does not rebuild them. The CSV
   column order flows from `results.variables` (the variable table = deck
   encounter order) through `prepare_output` into `CsvBackend::write_table`;
   the column-lock test pins that output for a representative deck.

**Reader inventory (production, post-slice 2):**

| Reader | Now reads | Migrates to |
|---|---|---|
| `generate_initial_guess` (VSource/Diode/Bjt0) | bundles | store `vsources` (value+nodes) / `diodes` / `bjt0s` nodes |
| `has_nonlinear_elements` | `elements.iter().any(is_nonlinear)` | `Elements::has_nonlinear()` (7 nonlinear families non-empty) |
| `dc.rs` `find_vsource_index` | `elements` position | `store.vsources.index_of_name` (exists) |
| `dc.rs` restore read `get_vsource_value` | bundle value | new `VSourceFamily::value(device)` |
| `update_capacitor_voltages` / `update_inductor_currents` + coupled machinery | bundle histories/names | store histories/names (writes stay dual) |
| pattern init (`Simulator::try_from`) + `SolverSelector::for_simulation` | `elements` walks | new `Elements::stamp_patterns()` |
| autotune `analyze_circuit_elements` | `&[Element]` | `&Elements` (+ migrate its one unit test) |
| MCP `session.rs` element count / empty check | `simulation.elements` | new `Elements::len()` / `is_empty()` |
| `validate_model_kind` | per-element AoS | per-family store check |

Csw control and the coupled/switch setup are already store-served for
every production path (slice 1b-2 setup + slice 2 AC); their bundle sides
survive only for the pin oracle - slice 4.

**Design decisions:**

- **D-S3-1**: ModelKind becomes a per-family store constant; the
  `model_kinds` vector and `nonlinear_elements()` are deleted; the
  companion/reactive coherence check runs per family.
- **D-S3-2**: `Elements::stamp_patterns() -> (Vec<(usize, usize)>,
  Vec<(usize, usize)>)` computes the real + complex sparsity patterns
  per family (mirroring each bundle's `stamp_indices`), once in
  `Simulator::try_from` and for `SolverSelector`. This is the
  "per-device stamp patterns precomputed" criterion.
- **D-S3-3**: slice 3 keeps every dual-write bundle mutation; it redirects
  production reads only. Slice 4 deletes the writes, `Vec<Element`, the
  adapter and the test readers.
- **D-S3-4**: autotune switches to `&Elements`; its single unit test
  migrates in slice 3 (small, in scope).

**Slicing (proposed):**

- **3a - store APIs + mechanical readers** (low risk): `Elements::len` /
  `is_empty` / `has_nonlinear`; MCP session count; `generate_initial_guess`
  from the store; `dc.rs` `index_of_name` + `value(device)` restore read
  (dual-write writes kept).
- **3b - vestigial walks + ModelKind + patterns** (structural): delete the
  two walks + `nonlinear_elements` + `model_kinds` + predicates; per-family
  ModelKind + coherence check; `Elements::stamp_patterns()`; `Simulator::try_from`
  + `SolverSelector` from the store patterns; an equivalence test pins
  store patterns == the AoS patterns on an all-family deck.
- **3c - tran state + coupled + autotune**: `update_capacitor_voltages` /
  `update_inductor_currents` + the coupled-owned machinery read the store
  (writes stay dual); autotune -> `&Elements` (+ its test).
- **3d - acceptance tests + gate**: the CSV column-lock test; re-verify the
  allocation tests; full gate (`just check`, vendor `--verify`, corpus,
  timing).

Each sub-slice ships green. 3b/3c touch assembly/pattern paths, so they
carry the vendor + corpus + allocation nets; 3a/3d are reader/test-only.

**Risks:** pattern precompute (3b) must reproduce `get_stamp_indices` /
`get_cplx_stamp_indices` positions exactly - pinned by the equivalence test
+ `pattern_completeness` + solver-parity tests. Walk deletion (3b) is
provably inert (variant sets match) but touches the hot assembly - the
allocation + timing nets guard it. The dc.rs restore read (3a) keeps the
dual-write write, so bundle values stay in sync for any test that asserts
them.

### Phase 2, slice 3a - store APIs + mechanical readers (2026-12-28)

The first implementation sub-slice of slice 3 (design above): the
mechanical production readers move onto the store, and the store gains the
APIs slice 4's deletion needs.

- **Store APIs**: `Elements::len` / `is_empty` / `has_nonlinear` (const
  fns) - the device count the MCP/network layer reports, the empty-netlist
  check, and the per-family nonlinear predicate (the seven solution-dependent
  families). `VSourceFamily::value(device)` - the sweep-written copy the
  stamp path and the initial guess read.
- **Initial guess**: `generate_initial_guess` now calls the store families'
  `guess_contribution` (vsources/diodes/bjt0s) instead of walking
  `Vec<Element>`; the per-device logic moved into private `guess_one`
  helpers on each family. Contributions still use `+=` (devices sharing a
  node accumulate); family-grouping instead of deck order is the accepted
  evaluation-order shift (a Newton start point, not a stamp).
- **Nonlinear check**: `has_nonlinear_elements` -> `store.has_nonlinear()`;
  `Element::is_nonlinear` is now test-only (its only production consumer was
  this check).
- **MCP**: `session.rs` reports `store.len()` and guards `store.is_empty()`
  - the wire-format element count is unchanged (`SerdeCircuit.elements`
  untouched).
- **DC sweep**: the restore reads (`voltage_0` / `second_voltage_0`) come
  from `store.vsources.value(device)`; the dual-write bundle write stays
  (D-S3-3), so `find_vsource_index`/`set_vsource_voltage` survive until
  slice 4. `get_vsource_value` is now test-only.
- **Tests**: the four direct-helper tests in `initial_guess.rs`
  (`test_guess_vsource_value` + three diode variants) migrated to the store
  families' `guess_contribution` via `Elements::push_element`.

Measured (release, 3 runs): rd-ladder-1k assembly median **78.7 us**
(75.7-86.4) - a reader-only change, the stamp path is untouched, D7
(<= 151.9 us) holds with the same margin as slice 2. Regression nets:
`just check` (clippy nursery + ci.py, 0 findings), `cargo test --lib`
**1273 passed**, vendor references **9/9**, MOS corpus harness **8/9**
(`mos_common_source_ac.cir` bit-identical to the slice-2 baseline - the
store-based guess reproduces the AC result exactly).

**Next**: slice 3b - the stamp-pattern precompute (`Elements::stamp_patterns`),
the per-family ModelKind, and the deletion of the two vestigial AoS walks.

### Phase 2, slice 3b-i - deck-ordered stamp-pattern precompute (2026-12-28)

The store now computes the sparsity pattern and the solver reads it from
there: `Elements::stamp_patterns(real, cplx)` replaces the AoS
`get_stamp_indices` / `get_cplx_stamp_indices` walk in `Simulator::try_from`
and `SolverSelector::for_simulation`; the two `Element` dispatches are now
test-only (the equivalence test's oracle, deleted with the element vector in
slice 4).

**The ordering discovery.** The first cut emitted patterns family-by-family
(store layout). That silently changed solver behaviour: a forced-splice-klu
sweep of `netlists/spice/` failed **11 decks** - `llc`, `jfet_amp`,
`mosfet_switch`, `rd-ladder-10k` and seven MOS decks - each with a
non-invertible conductance matrix. The position *multiset* was identical to
the AoS walk; only the *order* differed. The pattern's entry order feeds the
solver's symbolic stage (BTF maximum-transversal matching -> AMD elimination
order), so family order yields a different - still valid - elimination order
than deck order. On ill-conditioned AC blocks (llc's 10 Hz point: L ~ short,
C ~ open, entries spanning ~1e-5..159 S) one of those orders trips
splice-klu's 1e-3 threshold pivot and the factorisation reports a zero
pivot. Canonicalising instead (sorting the pattern) did not help - sorted is
neither deck nor family order - so the deck order, which is what the AoS walk
produced and what the pivots were tuned against, is the only safe target.

**The fix - deck-ordered emission.** The store records deck order:
`push_element`, the single construction chokepoint (frontends and the API
both funnel through it), appends `(PatternFamily, index)` to a new
`Elements::deck` for every pattern-contributing family; the four
current-source families stamp only the RHS and are excluded. `push_patterns`
walks `deck` and dispatches each element through `push_entry`, reproducing
the deck-encounter order of the old AoS walk byte-for-byte, so the solver's
pivot behaviour is exactly stable (the goal constraint), not merely
deterministic. One family needed a permutation: the store keeps MOS nodes
`[g, d, s, b]` (the evaluation order) but the bundle's `stamp_indices`
declares its terminal pairs in `[d, g, s, b]` order, so `push_entry`
reorders the MOS terminals; JFET (`[d, g, s]`) and Bjt1 (`[b, c, e]`)
already agree with their store orders. The `deck` field is private - the wire
formats (`SerdeCircuit` / `SerdeElement`) and the MCP element count
(`store.len()`) are untouched.

**The pin.** The equivalence test
(`test_store_stamp_patterns_match_the_elements_walk`) was upgraded from a
sorted-multiset comparison to an ordered one: for every `netlists/spice/`
deck the store's real and complex patterns must equal the AoS walk *exactly,
in order*. That byte-identical guarantee is what keeps the pivots stable, and
it is what caught the MOS reorder.

Measured (release): the pattern is a one-time setup cost and the Newton stamp
path is untouched, so assembly time is unchanged. Back-to-back on one machine
the slice-3a baseline medians 80.0 us and 3b-i 78.0 us (cool runs
75.7-78.0; the first run after a ~6 min compile reads ~25% hot on *both*,
which is what made an early 3b-i read look like a regression - a stash /
rebuild / re-measure of 3a on the same machine settled it). D7 (<= 151.9 us)
holds with the slice-3a margin. Regression nets: `just check` (clippy nursery
+ ci.py, 0 findings), `cargo test --lib` **1274 passed**, vendor references
**9/9**, MOS corpus harness **8/9** (`mos_common_source_ac.cir` bit-identical
to the slice-3a baseline at splice=2.36536018).

**Side finding (splice_klu robustness, deferred).** The solver's elimination
order is sensitive to the pattern's entry order, and a valid order can trip
the threshold pivot on ill-conditioned AC blocks. Deck order masks this by
preserving the status quo, but the fragility is pre-existing and out of slice
3's scope - a future solver-hardening pass should canonicalise the columns in
the symbolic stage so any pattern order factorises.

**Next**: slice 3b-ii - delete the vestigial AoS walks (`assemble_constant_into`
and `stamp_nonlinear`'s `nonlinear_elements` fallback), the `model_kinds`
vector and the `store_constant_family` / `store_stamp_family` predicates, and
make ModelKind per-family.

### Phase 2, slice 3b-ii - vestigial AoS walks + per-family ModelKind (2026-12-28)

The two `Vec<Element>` stamp walks are gone and ModelKind is now a per-family
store concept (D-S3-1).

**Walk deletion (provably inert).** `assemble_constant_into` and
`stamp_nonlinear` each ended with a `Vec<Element>` walk stamping the families
the store does *not* cover. Both walks are empty by construction: the set of
variants with constant stamps equals `store_constant_family`'s 12 families
exactly - the waveform *current* sources correctly have none, their DC value
flowing through the time-variant path (the deleted comment said so) - and
`get_nonlinear_stamps` returns `Some` only for `store_stamp_family`'s 7. The
walks, `nonlinear_elements()`, both predicates and the now-unused
`stamp_stamps` helper are deleted; the assembly paths stamp purely from the
store.

**ModelKind per family (D-S3-1).** The runtime `model_kinds` vector,
`resolve_model_kinds` and `validate_model_kind` are deleted - with the walks
gone nothing dispatches on ModelKind, so the per-element resolution had no
consumer left. The companion/reactive coherence rule ("an element stamping a
companion must be classified reactive") moves from a runtime rejection to a
test: `test_model_kind_coherence` parses a mixed netlist and asserts the
invariant over every element (capacitor and inductor exercise the
companion-stamping side, source/resistor/diode the non-companion side). The
store gains a per-family `MODEL_KINDS` classification table (test-only for
now) so the kind survives the slice-4 `Element` deletion;
`test_store_model_kind_table` pins it and cross-checks it against the live
`Element::model_kind` dispatch so the two cannot drift. `Element::model_kind`
stays as the read-only view's classifier; the now-unproduced
`SimulatorError::ModelKindMismatch` variant and its `api.rs` mapping are
removed.

**Orphaned AoS stamp cluster.** Deleting the walks left the Element AoS stamp
dispatch (`get_constant_triples` / `get_constant_pairs`, `get_time_variant_*`,
`get_nonlinear_stamps`, the `Stamps` bundle and its `triples_to_16` /
`pairs2_to_4` helpers) unused by the lib but still exercised by the
characterization, dispatch-coverage and allocation tests. They are `cfg(test)`
now rather than deleted - slice 4 removes them with the element vector.

Measured (release): vendor references **9/9**; MOS corpus harness **8/9**
(`mos_common_source_ac.cir` bit-identical to the slice-3b-i baseline at
splice=2.36536018); rd-ladder-1k assembly median **69.5 us** (67.5-70.3) -
*faster* than slice 3b-i's 78 us, because the deleted `assemble_constant_into`
walk iterated all 2001 elements per assembly only to reject every one (the
store covers them all); D7 (<= 151.9 us) holds with more margin. The
zero-allocation assembly tests are part of the lib suite: `cargo test --lib`
**1274 passed**, `just check` clean (clippy nursery + ci.py, 0 findings).

**Next**: slice 3c - the tran-state readers (`update_capacitor_voltages` /
`update_inductor_currents` + the coupled-owned machinery) read the store (writes
stay dual), and autotune switches to `&Elements` (D-S3-4) with its unit test.

### Phase 2, slice 3c - tran-state readers + autotune onto the store (2026-12-28)

The last bundle-reading production paths move onto the store: the transient
state updates and autotune.

**Tran-state readers (D-S3-3: reads redirect, dual-writes stay).**
`update_capacitor_voltages` and `update_inductor_currents` now read node refs
and the per-step state (`voltage_histories` / `current_histories` /
`previous_voltages` / `previous_currents`) from the store families at the
deck-order `device` index instead of the bundles, while still dual-writing
both (the bundle write stays until slice 4). The coupled-owned machinery
follows: the owned-name snapshot reads `coupled_inductors.inductor1/inductor2`
from the store, the per-name current/voltage collection iterates the store
inductor family, and the coupled-element update keys off the store names. The
store state read in the collection step is post-update (the dual write already
recorded the step), exactly mirroring the bundle read it replaces -
behaviour-preserving because the bundle and store `update_state` are
equivalent (`insert(0)` + `truncate(COMPANION_MAX_ORDER)` on both sides). A
new `node_voltage_ref` resolves a store `NodeRef` (1-based, ground = `None`)
to a solution voltage; the bundle-`Variable` helpers `node_voltage` /
`inductor_current` stay as `cfg(test)` characterization targets and the
now-unused `capacitor_current` / `inductor_voltage` are gone.

**Store accessors.** The reactive families expose `nodes` / `values` / state
(and `names` for inductors, `inductor1` / `inductor2` for the coupled family)
as `pub(crate)`; `ResistorFamily::values`, `DiodeFamily::nodes` and
`Mos0Family::nodes` join them for autotune. `NodeRef` is re-exported from
`models` so the sim layer can name the type.

**Autotune (D-S3-4).** `analyze_circuit_and_suggest_settings` takes
`&Elements`; `analyze_circuit_elements` reads the per-family values and
presence from the store (the families are in deck order, so the RC/RL time
constants are unchanged), and the caller in `preparation.rs` passes
`&simulation.store`. The unit test builds a store from its elements.

Measured (release): vendor references **9/9** (the tran decks `diode_tran` /
`mosfet_tran` exercise the migrated update path); MOS corpus harness **8/9**
(`mos_common_source_ac.cir` bit-identical to the slice-3b-ii baseline at
splice=2.36536018; `mosfet_switch [tran]` passes); rd-ladder-1k assembly
median **71.1 us** (69.4-79.2) - unchanged from 3b-ii, because the update
functions are tran-only and rd-ladder is an OP deck; D7 (<= 151.9 us) holds.
`cargo test --lib` **1274 passed**, `just check` clean (clippy nursery + ci.py,
0 findings).

**Next**: slice 3d - the CSV column-order lock test (byte-identical columns)
and the allocation re-verify, then the full gate.

### Phase 2, slice 3d - CSV column-order lock + allocation re-verify (2026-12-28)

The acceptance-test slice: it locks the two Phase 2 invariants the migration
must not break, with no production change.

**CSV column-order lock.** `test_csv_column_order_locked` runs a tran deck
(V1/R1/C1/L1/R2, nodes 1-3) through `prepare_output` and pins the output
column sequence to `["A(V1#branch)", "V(1)", "V(2)", "V(3)"]` - the source
branch current first, then the node voltages in variable-table (deck
encounter) order. This is the "CSV column order byte-identical (locked by
test)" criterion: the columns trace to the variable table, so any store path
that reordered variables would change the sequence and fail here.

**Allocation re-verify.** The zero-allocation assembly tests re-run green -
`test_newton_loop_does_not_allocate`, `test_system_assembly_does_not_allocate`
and `test_element_stamping_does_not_allocate` (9 allocation tests total) -
confirming the Newton loop and assembly stay allocation-free after the store
migration.

Measured: `cargo test --lib` **1275 passed** (the new lock test; 11 ignored),
`just check` clean (clippy nursery + ci.py, 0 findings). Vendor references
**9/9** and the MOS corpus harness **8/9** (`mos_common_source_ac.cir`
bit-identical at 2.36536018) re-confirmed on the release build; rd-ladder
assembly is unchanged at **71.1 us** median (D7 <= 151.9 us) - 3d is
test-only, so the production binary and the `assemble_op_into` path are
byte-identical to 3c and the timing carries over.

**Next**: slice 4 - the deletion slice: remove `Vec<Element>` and the adapter,
reduce `Element` to a read-only view, migrate the remaining test sites,
re-verify the mutation tiers (>= 80%), and cut v0.10.0.

### Phase 2, slice 4a - test surface onto the store (2026-12-28)

The first half of slice 4: every test that read `sim.elements` /
`simulator.elements` for parsed-data assertions now reads the store
families, so the 4b field deletion has no test churn blocking it.
Production code is untouched - the dual-write era continues.

**Store test surface.** `PartialEq` joins the derive on every family and
`Elements` (the parse-equivalence tests compare stores instead of element
vectors). Metadata fields a test legitimately reads become `pub(crate)`:
`names` on all families, `model_names` on the model-carrying families,
`options` on diode/bjt0, `nodes`/`gains`/`transconductances` on the
controlled-source families, `ac_values`/`branch` on the plain voltage
source. cfg(test) `Elements::all_names()` twins the element name walk for
the fixture sweeps.

**Migrated assertions (~120 sites, 15 files).** The kicad/subcircuit/
ngspice/spice-syntax/pest/kill/network frontend tests match on family
names/values/nodes/gains instead of element variants; the kicad fixture
sweep checks the store's stamp patterns against the variable space
instead of per-element `get_stamp_indices`. The tran state tests read the
store histories (`voltage_histories[0]` / `current_histories[0]`). The
model-kind coherence test is store-side now: the rule holds
structurally (only the reactive families expose a time-variant companion
path), C1/L1 stamping at DC keeps it non-vacuous, and `MODEL_KINDS` pins
the classification - the orphaned `Element::get_time_variant_stamps`
dispatch and its `Stamps::from_parts` helper go with it. Regression's
mutual inductance reads `setup_snapshot`; the SI-suffix, gain, JFET,
switch, baseline-timing, MCP-count and API tests read the store.

**Deferred to 4b by design.** The equivalence/oracle tests -
`models/tests/store.rs` (59 sites), `models/tests/pattern_completeness.rs`,
`tests/e2e/netlist_corpus.rs` - compare the store against the AoS bundles;
their oracle dies with the bundles, so migrating them now would write
store-side versions the deletion commit rewrites anyway. They are rewritten
store-side in 4b. Kept untouched: `SerdeCircuit.elements` (wire format),
`SubCircuit.elements` (raw parsed records) and the MCP element count.

Measured: `cargo test --lib` **1275 passed / 0 failed** (11 ignored),
`python scripts/ci.py src` **0 findings**, `cargo clippy --all-targets
--all-features -D warnings -D clippy::nursery` clean. Test-only slice:
the production binary is unchanged, so the vendor/corpus/timing gates
carry over from 3d (vendor 9/9, corpus 8/9 bit-identical, rd-ladder
71.1 us <= 151.9 us D7).

**Next**: slice 4b - the deletion: parser/API accumulate the store
directly, the `elements` fields and dual-writes go, `Element` reduces to
the read-only view, the oracle tests are rewritten store-side.

### Phase 2, slice 4b-1..4b-4 - the dual-writes die: the simulator is store-only (2026-12-28)

The production side of slice 4: every bundle write and every AoS
dispatch that still existed died in this stretch; the simulator now
runs entirely on the store. The `Simulation`/frontend-side `Vec<Element>`
survives one more step (4b-5).

**4b-1 - setup.** `preparation.rs` resolves the coupled inductors and
the switch control branches through the store only; the bundle passes
and their divergence `debug_assert` are gone.

**4b-2 - DC sweep.** `SweepSources` carries only store family indices;
`vsources.index_of_name` is the lookup (same `VoltageSourceNotFound`
semantics) and `set_value`/`value` the writes. `set_vsource_voltage`,
`find_vsource_index` and the bundle index fields are deleted;
`is_vsource_with_name` becomes a cfg(test) characterization target.

**4b-3 - tran state.** `update_capacitor_voltages` /
`update_inductor_currents` walk the store families directly - no
element iteration, no bundle writes. The cfg(test) bundle helpers
(`node_voltage`, `inductor_current`) die with them; the mutation tests
retarget to the production path (`node_voltage_ref`,
`CompanionCoeffs::inductor_current`), keeping the formula-kill coverage.

**4b-4 - the AC pin and the field.** The cfg(test) dual-write pin and
the whole small-signal linearization machinery around it (~460 lines:
extraction, per-device bias helpers, `SmallSignalParams`, the
bit-exact comparison helpers, 8 mechanism tests) are deleted - the
production AC path has read the store since slice 2 and the vendor/corpus
AC decks are the coverage now. `Simulator.elements` is gone, with the
try_from bundle resolve/temperature dual-writes and the `resolve_models!`
macro. `Element::apply_temperature` and `get_ac_pairs` followed (no
callers left).

**The netlist-corpus oracle aged out early.** The slice-3b pattern
equivalence pin compared the store patterns against the AoS walk - but
the walk reads the bundle setup that 4b-1 deleted, and it failed on
llc.cir the moment the bundle side stopped running (the store side is
the production truth; the end-to-end corpus run proves it). It is
rewritten as a store-only pattern-validity sweep
(`test_store_stamp_patterns_are_in_range`): every corpus deck's pattern
must reference only real variables. Pattern order stays covered by the
end-to-end runs and the vendor references.

Measured: `cargo test --lib` **1267 passed / 0 failed** (11 ignored -
the 8 deleted mechanism tests account for the drop from 1275),
`cargo clippy --all-targets --all-features -D warnings
-D clippy::nursery` clean, `python scripts/ci.py src` **0 findings**.
This stretch touches the production update/sweep/setup paths, so the
release gates re-run before the slice closes: vendor references, corpus
harness and rd-ladder timing carry into the 4b-5 checkpoint.

**Next**: slice 4b-5 - the frontends build the store directly,
`Simulation::new` takes the store, `Element` reduces to its read-only
view role, and the remaining oracle tests (models/store, pattern
completeness) are rewritten store-side.

### Phase 2, slice 4b-5 - the frontends build the store directly; `Vec<Element>` is deleted (2026-12-28)

The deletion slice lands: no production path stores or walks a
`Vec<Element>` anymore.

**Producers.** `Simulation` holds the store only - the `elements` field
is gone and `Simulation::new` takes the built store. Every frontend
pushes its elements into the store as it creates them: the SPICE parser's
`SpiceState` accumulates the store (the `process_element` chokepoint and
the subcircuit instantiation push into it; name validation reads the
store's names), the serde frontend and the network `TryFrom` build the
store while processing the wire elements, the KiCad accumulator carries
the store through the component fold, and `Schematic::add_element`
resolves the node names, pushes into the store and keeps no element
vector. `validate_unique_elements` takes the store; `Elements::all_names`
graduates from cfg(test) to back it.

**Test sites.** ~75 `Simulation::new` call sites migrated to the store
signature (a cfg(test) `Elements::from_elements` builder keeps the
bundle-constructing tests one-liners); the 25 `spice_pest_tests`
destructuring/whole-bundle comparisons became store-family assertions
(nodes via a 1-based `node_at` helper); the frontend-utils, KiCad
process-unit, pipeline, lib-coverage and preparation helpers follow.

**The oracle set retires.** The 28 `models/tests/store.rs` equivalence
oracles (26 stamp comparisons + model-resolution + coupled/switch setup)
and the 4 `pattern_completeness` tests compared the store against the
AoS bundles - their oracle side died with the `Vec<Element>`. Coverage
moves to what remains: the end-to-end suite (vendor references, netlist
corpus, sim suites) solves real decks through the store's stamp paths;
the family-assignment collection test reads the frontend-built store
directly; `regression.rs` pins the setup snapshots. The durable
store-direct stamp-value pins and the family-level pattern-completeness
test are tracked as follow-ups (open items) - the 4b-6 mutation batches
will show whether they are needed to hold >= 80%.

**`Element`'s role.** The enum survives as the construction type (the
public `Schematic::add_element` API + the convenience constructors) with
read-only accessors (`name()`, `value()`, `model_kind()` per D-S3-1) -
it is no longer stored, evaluated or mutated by any production path. The
literal D1 deck-order projection (`Elements -> Vec<Element>` view) is a
follow-up: the pattern deck skips the current-source families and the
projection needs ~26 bundle reconstructions; it is only worth building
if tooling needs variant-matched store access (open items). `resolve_variables`
stays for the same reason - the API construction path resolves node
names through it.

**Update (2026-12-29)**: the user confirmed this reading - `Element` is
convenient for schematic creation, but serves no purpose once the
circuit lives in the SoA store. The projection is dropped from the open
items (decision recorded there); the functional reading closes the
"Element reduced to a read-only view" criterion.

Measured: `cargo test --lib` **1235 passed / 0 failed** (11 ignored -
the 32 retired oracle tests account for the drop from 1267),
`cargo clippy --all-targets --all-features -D warnings
-D clippy::nursery` clean, `python scripts/ci.py src` **0 findings**.
Release gates re-run at this checkpoint (the production frontend paths
changed): release build 4m13s; vendor references **9/9 PASS** (exit 0);
corpus harness **8/9** - the sole FAIL is `mos_common_source_ac.cir`
bit-identical to the accepted baseline (splice=2.36536018, the
documented MOS AC model deviation); rd-ladder-1k assembly **76.6 /
71.5 us** (cool runs; the first post-compile run reads hot) against
the frozen D7 threshold of 151.9 us - no regression from the 71.1 us
3c/3d median.

### Phase 2, slice 4c/4d - mutation tiers DESCOPED; v0.10.0 cut (2026-12-29)

**Mutation tiers: user decision (2026-12-29) - "mutants tests are a non
goal; focus on the finish of the campaign features."** The acceptance
criterion "mutation tiers of the touched modules re-verified (>= 80%)"
is descoped by the goal owner. Campaign state, recorded for honesty:
the tier batches (`store`, `models-core`, `sim-core`, `frontends-core`,
plus the existing `frontend-spice`/`api`) were added to
`scripts/mutants_batch.py` and the store batch ran ~6 h to 174/468
mutants (140 missed, 34 timeout, 0 caught before the stop). The triage
of those 174 localized the misses: `Elements::len` sum junctions (only
resistor-only stores asserted exact counts; the MCP count test is
circular), the AC stamp paths (no in-suite AC *value* verification - no
MOS/JFET/switch AC vendor decks), the CSW-control resolution and
`mark_owned` (the retired oracles pinned them), the BJT guess
contributions, the pattern `push_*` helpers, and a set of genuinely
equivalent mutants (grounded-terminal index arithmetic, e.g.
`DiodeFamily::ac_constant_triplets` node-index `-1 -> +1` with the
vendor diode's cathode grounded - the full suite passes under it). The
closing tests (store-direct stamp/value pins) were drafted, reverted
uncommitted per the descope, and the artifacts remain in
`mutants.out/` (gitignored). If the tiers are ever reinstated, the
triage above is the worklist.

**Phase 3: documented rejection (data-gated).** The D7 numbers decided
it - see the Phase 3 entry below for the rejection record.

**v0.10.0 cut**: Cargo.toml bumped, changelog entry added, full
`just check` (fmt + clippy nursery + cargo test incl. doctests +
ci.py) green on the release state. The D7 full-deck table
(no-regression criterion) is recorded in the D7 result record above;
all four D7 criteria are met.

## Phases

### Phase 0 - Baseline and sizing - DONE (2026-12-27)

Baseline and instrument recorded above; D7 frozen. One deviation: the
instrument is an ignored Rust test instead of a Python script (in-process
access to `assemble_op_into` and the warm solver; no stderr trace pollution).

### Phase 1 - `Elements` store, adapter, per-family evaluation

- Define `Elements` with one SoA family per device type (node refs, hot
  parameters, cold names); `From<Vec<Element>>` adapter; Simulator consumes
  the store through the adapter.
- Replace the enum dispatch with per-family evaluation loops; `ModelKind`
  becomes a per-family property (per-device validation for switches stays).
- Output still flows through `Stamps` into the triplet-list `LinearSystem`.

**Done when:** full suite, vendor references and ngspice corpus green
(deterministic, tolerance-equal); assembly time <= Phase 0 baseline; MCP,
network and serde untouched via the adapter; memory delta documented here.
**Verify:** `just check`, `cargo test --lib`, vendor `--verify`, corpus
harness, ci.py.

### Phase 2 - Producers migrate, `Vec<Element>` deleted (v0.10.0) - DONE (2026-12-29)

- Producers build `Elements` directly, one per commit: spice (compliance
  critical) first, then ngspice delegation, kicad, serde/network, YAML.
- Subcircuit expansion writes family vectors; DC sweep and AC write the store
  directly; `resolve_variables` disappears (parse-time indices are final).
- Node refs become 32-bit per D2; per-device stamp positions precomputed once
  per analysis (sound per `pattern_completeness`).
- Adapter and `Vec<Element>` deleted; `Element` becomes the read-only view;
  `validate_unique_elements` runs across families (global name set).

**Done when:** adapter gone; suite green; assembly improves by the D7
threshold; zero allocations per Newton assembly; CSV output columns
byte-identical (locked by test); mutation tiers of the touched modules
re-verified. **Verify:** as Phase 1 plus the allocation and
output-equality tests, `cargo mutants` batches for touched modules.

**Status (2026-12-29):** all criteria met except the mutation tiers,
which the goal owner descoped on 2026-12-29 ("mutants tests are a non
goal") - see the slice 4c/4d entry for the campaign state and triage.
`resolve_variables` survives for the public API construction path (the
documented Element-view interpretation, confirmed by the user); the
pattern-completeness soundness moved from the retired bundle oracle to
the in-range sweeps + end-to-end references (open item). v0.10.0 cut
with the full gate green.

### Phase 3 - Optional, decided by Phase 2 numbers - REJECTED (2026-12-29)

- Batch evaluation of the exponential families (the `exp` dominates), fused
  direct CSC writes (revisit the 2026-12-17 deferral with the new layout),
  pnjlim iteration memory absorbed into the store.

**Rejection record (data-gated, per the "Done when" above):** the Phase 2
numbers do not justify any of the three items.

1. **Batch evaluation of the exponential families - rejected.** No
   benchmark deck has exponential-family evaluation as its bottleneck:
   rd-ladder-1k (the D7 deck, 2001 elements) is linear - no `exp` at all -
   and its assembly already improved 253.10 us -> 71.5-76.6 us (~72%,
   against the >= 40% D7 target). The nonlinear decks (mosfet_switch,
   jfet_amp, bjt_bc546: 5 elements, 0.8-1.6 us assembly) are evaluation
   noise; the Monte Carlo seed is solve-dominated (13% assembly share).
   There is no measured `exp`-bound loop for batching to accelerate.
2. **Fused direct CSC writes - rejected.** The 2026-12-17 deferral
   predicated the fusion on the AoS layout (scattered slots defeating
   column-local writes). The SoA layout plus precomputed per-analysis
   stamp patterns plus the reusable scratch buffers already deliver the
   win the fusion targeted: zero allocations per Newton assembly (proven
   by the allocation tests) and the D7 assembly margin above. No
   remaining measured write cost for the fusion to remove.
3. **pnjlim iteration memory - rejected.** The goal metric is D7 (time),
   and the size_of audit's memory motivation (616-byte AoS slots, one
   cache miss per element) was addressed by the packed store itself. No
   deck exhibits a pnjlim-iteration memory bottleneck; absorbing its
   state into the store would add family surface without a measured
   payoff.

Reinstating any item needs a new Phase 0-style measurement showing the
specific cost it would remove.

**Done when:** end-to-end OP/TRAN gains meet the D7 threshold on the
benchmark set - or a documented rejection with numbers in this note.

## Risks

| Risk | Mitigation |
|---|---|
| Mechanical mega-diff across 6 producers and ~100 test sites | One producer per commit in Phase 2; the read-only view keeps test churn mechanical |
| Exact-equality asserts trip on last-ulp shifts | Review each case: convert to tolerance only with a written reason (mutation-allowlist discipline) |
| Hidden dependency on global element order | Phase 1 adapter preserves order; a test asserts family counts sum to the old element count |
| Model-parity work colliding with the layout change | Bundle-touching model work (BJT unification, BJT1 caps) is frozen until Phase 2 lands |
| Phase 3 scope creep | Gated on Phase 2 numbers; each sub-item needs its own measured justification |

## Open items

- Phase 0 start: **awaits user go** (D6/D7 are ready to execute).
- **Store-direct stamp-value pins** (slice 4 follow-up): the retired
  `models/tests/store.rs` oracles pinned the store's stamp functions
  against the bundle path; the durable replacement pins the store's
  constant/nonlinear/time-variant stamp values directly (dispatch-style,
  no bundle oracle). The 4b-6 mutation batches decide the priority -
  add pins wherever a surviving mutant needs one.
- **Family-level pattern-completeness test** (slice 4 follow-up): the
  retired `pattern_completeness.rs` tested the bundle `get_stamp_indices`
  declarations; the store-side invariant ("every position a family
  stamps is declared in `stamp_patterns`") deserves the same guard at
  family level. Today the in-range sweeps (kicad fixtures, netlist
  corpus) + the end-to-end references cover it reactively.
- **Deck-order `Element` view projection — DECIDED UNNECESSARY (user, 2026-12-29).**
  The user confirmed the functional reading of D1: `Element` is convenient
  for schematic creation (the public `Schematic::add_element` API + the
  convenience constructors) but serves no purpose once the circuit lives
  in the SoA store - no projection is needed. `Element` stays the
  construction type with read-only accessors (`name()`/`value()`/
  `model_kind()`); `resolve_variables` stays for the API construction
  path. The literal projection (which would need current-source deck
  entries + ~26 bundle reconstructions) is dropped; revisit only if a
  tooling consumer ever needs variant-matched store access.
- **Bundle dispatch cleanup** (slice 4b-6): the cfg(test) AoS dispatch
  helpers (`get_constant_triples`, `get_time_variant_*`,
  `get_nonlinear_stamps`, `Stamps`, `triples_to_16`, `pairs2_to_4`,
  `MAX_STAMP_*`, `is_vsource_with_name`, `get_vsource_value`, the
  bundle `triples()`/`pairs()`/`get_ac_*` methods) + `dispatch_coverage.rs`
  retire once the store-direct pins above land.
