# Store Test Hardening Plan (2026-12-29)

Goal: rebuild the unit-level safety net for the `Elements` store after
the AoS -> SoA migration retired its store-vs-bundle equivalence oracles
(28 tests). Mutation tests are a non-goal (user decision 2026-12-29);
the scope is the triaged worklist in `docs/todo.md` ("AoS -> SoA
follow-ups", items 1-4) + the Open items of
`docs/notes/aos-soa-goal-plan-2026-12-27.md`.

## Why

The store is now the simulator's only device representation, but its
stamp functions lost their unit-level value pins when the oracles died
with the bundles. The (descoped) mutation triage quantified the gap: of
174 store mutants tested, zero were caught by unit-level pins - the
misses clustered in the AC stamp paths (~45), `Elements::len` sum
junctions (37), CSW control resolution + coupled ownership (~5), BJT
guess contributions (6), the pattern `push_*` helpers (~10) and the
linear control-block stamps (~10). One concrete proof: a diode-AC node
index mutant (`-1 -> +1`, cathode grounded in the vendor deck) survived
the full 1235-test suite.

## Design decisions

- **D-H1 - Test placement**: a new `src/models/tests/store_stamps.rs`
  holds the store-direct pins (criteria 1-3). `models/tests/store.rs`
  keeps the family-assignment collection test. One file keeps the pin
  suite coherent; the stamp functions are `pub(crate)` and the tests are
  in-crate, so no production visibility changes.
- **D-H2 - Independent oracles**: expected values come from textbook MNA
  stamping math and hand-computed small-signal formulas - never from
  bundle methods (criterion 4 retires them) and never by copying current
  store output (that would pin bugs). Resistors/capacitors/inductors:
  closed-form stamps (G = 1/R, companion g = C·a0/dt, ...). Nonlinear
  devices: stamp *structure* (positions/signs) pinned exactly, values
  pinned at hand-computable biases (e.g. diode g_d = Is·e^(V_D/V_T)/V_T
  at a fixed bias with V_T = k·T/q).
- **D-H3 - Store construction**: bundles with known `Variable` indices
  (the bundle `Variable` idx maps to store `NodeRef = idx + 1`, ground =
  `None`) pushed via the cfg(test) `Elements::from_elements` builder, or
  parsed decks when the parse path itself is under test (setup pins).
- **D-H4 - SetupSnapshot restoration**: the CSW-control and
  coupled-ownership pins need the `csw_control`/`inductor_coupled`
  snapshot fields (removed in slice 4b-5 as dead). They return as
  cfg(test)-only fields; production is untouched.
- **D-H5 - Cleanup order**: criterion 4 (bundle dispatch retirement)
  lands only after the pins - `dispatch_coverage.rs` tests the bundle
  methods that are the last users; retiring the helpers first would
  delete the kill-tests before the replacements exist.

## Phases

1. **Phase A - foundation pins**: `Elements::len`/`is_empty`/
   `has_nonlinear` (exact counts on mixed-family decks); CSW
   control-branch + coupled-ownership resolution (SetupSnapshot
   restoration, D-H4); diode/BJT/vsource guess contributions.
2. **Phase B - per-family stamp pins**: constant/nonlinear/time-variant
   stamp values for every device family from MNA math (D-H2); pattern
   `push_*` entries for gain/summer/CCCS/CCVS/integrator/switch.
3. **Phase C - AC pins**: MOS/JFET/SW/CSW (the triage gap) + the other
   AC families - positions, signs, bias-dependent values from
   small-signal formulas at fixed bias; floating-terminal cases no deck
   reaches (the diode-AC grounded-cathode equivalence class).
4. **Phase D - pattern completeness**: for every family, every position
   its stamp functions emit is declared in `stamp_patterns` (the retired
   bundle-side invariant, store-side).
5. **Phase E - dispatch cleanup** (criterion 4): retire the cfg(test)
   AoS dispatch helpers + `dispatch_coverage.rs` once the pins land.
6. **Phase F - gates**: `just check`, `cargo test --lib`, ci.py, vendor
   `--verify`, corpus harness. Test-only slices; no production behavior
   change (criterion 4's cfg(test) retirement is the sole exception).

## Verification

`just check`; `cargo test --lib`; `python scripts/ci.py src`; vendor
reference `--verify`; ngspice corpus harness. No mutants batches (non-goal).

## Progress

### Phase A + B1-B5 (2026-12-29) - done, 12/12 green

`src/models/tests/store_stamps.rs` (new, registered in
`models/tests/mod.rs`):

- **A**: `Elements::is_empty`/`has_nonlinear` pins (one deck per nonlinear
  family); CSW control-branch + coupled-ownership pins (SetupSnapshot
  fields restored, D-H4); diode/BJT/source guess-contribution pins. The
  collection test (`store.rs`) gained the exact `len == 22` pin on the
  21-family deck (the comprehensive sum-junction pin).
- **B1**: resistor constant triplets (G = 1/R, 4-entry pattern + grounded
  cases); capacitor/inductor time-variant at DC (open/short) and backward
  Euler (g_C = C/dt, g_L = dt/L, empty history).
- **B2**: vsource branch rows + value pairs; isource node injection;
  gain/summer control-block rows.
- **B3**: diode Jacobian at V = n*Vt*ln(2) (Shockley: I = Is,
  g = Is/(n*Vt), Norton companion g*V - I; positions/signs exact, values
  tolerance-based for the limited-exp last-ulp noise).
- **B4a/b**: VCVS/VCCS/CCCS/CCVS rows; SW/CSW conductance at both control
  states (sharp transition, vh = 0).
- **B4c**: integrator companion row at DC (inert) and BE.
- **B5**: sine/step/pulse time-variant pairs sampled by hand.

Not done: coupled-inductor stamp pin (B4d - complex K matrix; its mutants
were timeout-detected). B6 push_* entries folded into Phase D.

### Phase C - AC pins (2026-12-29) - done, suite green

`store_stamps.rs` gained:

- `diode_ac_stamps_pin_the_admittance_at_a_known_bias` - BOTH terminals
  floating (the equivalence class the vendor deck's grounded cathode never
  reached - the surviving diode-AC index mutant's home turf). Constant
  stamp = real g = Is/Vt in the 4-entry pattern; reactive = j*omega*C_d
  with C_d = total_capacitance at the bias, Vt = k_B*T/q hand-computed.
- `switch_ac_stamps_pin_the_frozen_conductance` - SW/CSW frozen at the op
  point: exactly 1/ron when on, 1/roff when off, 4-entry pattern, both
  states (the triage's "no in-suite SW/CSW AC value verification" gap).
- `capacitor_and_inductor_ac_reactive_pins` - j*omega*C and -j/(omega*L),
  purely imaginary, 4-entry pattern.
- `waveform_ac_pairs_pin_the_ac_excitation` - excited sin/pulse stamp
  (branch, ac + 0j); unexcited step stamps nothing.
- `nonlinear_device_ac_stamps_are_nonempty_after_linearization` - MOS/JFET/
  BJT0 stamp non-empty, terminal-confined, purely-imaginary reactive
  (guards the `ac_constant_triplets -> ()` mutants the triage flagged).
- `mos_ac_stamps_pin_the_small_signal_values` +
  `jfet_ac_stamps_pin_the_small_signal_values` - the MOS/JFET
  bias-dependent VALUE pins closing criterion 2: hand-derived
  Shichman-Hodges small-signal at a fixed bias (MOS g_m = 2*I_D/V_OV =
  1.59e-3, g_ds = lambda*I_D = 2.385e-5; JFET g_m = beta*V_OV*CLM =
  1.06e-4, g_ds = lambda*I_base = 1e-6), pinned against the 8-entry
  constant stamps. Expected values computed from textbook physics, never
  store output.

### Phase D - pattern completeness (2026-12-29) - done, green

`every_stamped_position_is_declared_in_the_pattern` - the retired
bundle-side invariant, store-side: a 21-family parsed deck plus a
bundle-built store for the grammar-inexpressible families (gain, summer,
integrator, BJT1, coupled pair); every position the constant + nonlinear
+ time-variant stamp functions emit is declared in `stamp_patterns`.

### Phase E - dispatch retirement (2026-12-29) - done, all gates green

Checkpoint: pins committed as `4e79ea2` (criteria 1-3) before the
retirement, so the safety net survives the cleanup.

**Scope correction (user confirmed full retirement):** the dead surface is
larger than the initial "44 methods" estimate. Beyond the cfg(test) Element
helpers, the cascade pulls in the bundle `ac_triples()` family,
`pairs_at_time`, bundle `nonlinear_stamps` wrappers, coupled
`get_time_variant_triples`/`get_ac_triples`, and the Element
`get_stamp_indices`/`get_cplx_stamp_indices`/`is_nonlinear` - ~70 methods,
~36 files, ~300 test call sites. Verified: the store calls ZERO bundle
methods (only free functions like `nonlinear_stamps_for`,
`capacitor_ac_triples`), and the `splice` name on crates.io is an unrelated
project, so there are no external lib consumers. User chose "full
retirement" over strict cfg(test)-only.

Execution split:
- **Part A (structural)**: Element cfg(test) dispatch + `Stamps` + helper
  fns from `models/mod.rs` (keep production `name()` + `setup_coupled_inductors`
  + the `element_dispatch!` macro); `is_vsource_with_name`/`get_vsource_value`
  from `sim/mod.rs`; delete `dispatch_coverage.rs` + registration; drop the
  two superseded `regression.rs` wiring tests + the two `op.rs` vsource-helper
  tests; PORT `allocation.rs`'s zero-alloc test to the store's production
  stamp path (the guarantee must track what production runs); update the
  `## The Element Trait` module doc.
- **Part B (bundle methods)**: remove the dead `triples`/`pairs`/
  `pairs_at_time`/`ac_triples`/`ac_conductance_triples`/`get_ac_triples`/
  `get_time_variant_triples`/`get_pairs`/bundle `nonlinear_stamps` methods +
  their dedicated tests, family by family, compiler-guided. KEEP every
  free function the store imports, all constructors/getters/value fns, and
  `store_stamps.rs`/`store.rs`.

Execution (delegated, then finished + gated by the orchestrator):
- **Production side** (implementer subagent): Part A structural retirement +
  Part B bundle-method removal across all 25 families. `cargo build` clean.
  Kept: every store-imported free function, constructors/getters/value fns,
  `name()`/`setup_coupled_inductors`/`element_dispatch!`. The `StampIndices`
  type + `terminal_utils::symmetric_conductance_pairs` were deleted (dead
  cascade); `UT` re-gated `#[cfg(test)]` (test-only now, no prod user).
- **Test side** (test_engineer + orchestrator): the 26 `**/tests.rs` files +
  `triples.rs` - removed/trimmed the ~166 dead tests, keeping every
  kept-functionality test; `allocation.rs`'s zero-alloc test ported to the
  store path; the two superseded `regression.rs` wiring tests dropped.
- **Gate fixes** (orchestrator): deleted `benches/models.rs` (it benchmarked
  retired methods; benches are external to the lib, so they cannot reach the
  pub(crate) store) + unhooked it from `performance.rs`; store_stamps.rs
  clippy-nursery cleanups (mul_add / struct_update / useless_vec /
  deep-indent).

Phase F gates - all green:
- `just check`: 994 lib tests pass / 0 fail / 11 ignored; clippy
  `-D warnings -D clippy::nursery` clean; `cargo doc` ok; ci.py total=0.
- vendor reference `--verify`: 9/9 (op/dc/ac/tran bit-identical to refs).
- ngspice MOS corpus harness: 8/9 - the single FAIL is the documented
  pre-existing `mos_common_source_ac.cir` AC deviation (todo.md), not a
  regression.

No simulation behavior changed: the store (the production stamp path) is
byte-identical; only the dead AoS dispatch + its oracles were removed.