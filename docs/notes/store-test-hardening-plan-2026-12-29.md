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

Not yet done: coupled-inductor stamp pin (B4d - complex K matrix; its
mutants were timeout-detected), B6 push_* entries (folded into Phase D).