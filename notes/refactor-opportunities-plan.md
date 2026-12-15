# Refactor Opportunities - Execution Plan

**Status:** planned
**Source:** `notes/data-transformation-pipeline-refactor.md` (opportunities list),
reconciled with `notes/todo.md` (project priorities).

## Progress

- **A1 (done)** -
  - Diode companion sign fixed, `diode_series_dc` passes.
  - MOSFET model resolution, KP*W/L, continuous region transition; LEVEL=1 error ~0.9%.
  - BJT Jacobian fixed; Newton limit cycle for resistor-loaded BJT circuits remains.
  - JFET gate diode, MOSFET LEVEL=2/3 convergence, remaining accuracy deltas (temp, LEVEL=3) open.
- **B1 (done)** - `68ae245` (solver typestate) + `89fe8d9` (plan update).
- **B2 (done)** - `e531dc1` (generic stamping helpers).
- **B3 (blocked)** - depends on A5 (coupled-inductor branch indices).
- **A5 (done)** - widened `Triples<T,16>`, `CoupledInductorsBundle` owns full 2x2 coupling, DC/OP path, coupled-owned marking, index-based inductor update.
- **B3 (done)** - `SmallSignalParams` converted from `HashMap<String, _>` to `Vec<_>` with index-based lookup.
- **B4 (done)** - adaptive solver selection via `SolverSelector` in `simulate()`, switches from hardcoded `FaerSolver` to `FaerSparseSolver` with automatic strategy.
- **B5/C2 (done)** - `VariableTable` added to `SimulationResults` (index-keyed variable metadata, `Vec<Sim>` results preserved for API compatibility). Commit `faeb3ce`.
- **A2 (done)** - verified: no `Box<dyn IntegrationMethod>` or method structs remain; coefficients are tested through `CompanionCoeffs`.
- **A3 (done)** - `ForwardEuler` variant already removed from `IntegrationMethodEnum`/`api::IntegrationMethod`; unknown serde option names (incl. `forward_euler`) now return a `FrontendError::ParseError` instead of silently aliasing Backward Euler. Commit `c93fa92`.
- **A4 (done)** - verified: CSW resolves its controlling source to a branch index in `preparation.rs` and `csw_current_control` passes against ngspice.
- **C1 (done)** - `element_dispatch!` macro generates exhaustive arms from variant lists; `name`/`get_stamp_indices`/`get_cplx_stamp_indices` drop from 26 arms each to one invocation, `get_ac_pairs` 26 -> 3, `get_ac_triples` None arms grouped via or-patterns. Commit `e62c545`.
- **D1 (done)** - `BackendError::Unimplemented`/`CantFindMaxMin` messages corrected. Commit `d8cf864`.
- **D3 (done)** - `TEMP_NOMINAL`/`NUMERIC_EPSILON` added to `spot.rs`, SI suffix parsing consolidated in `models::spice_utils` (kicad + spice frontend delegate), typo fixes. Commit `4c78a38`.
- **D4 (obsolete)** - `gen_element_docs` was removed (script file deleted, no Cargo bin target); the Typst element pages in `doc/en/chapters/` are maintained manually.
- **D2 (done)** - `serve` subcommand added to the CLI; solver/verbose are global args; the legacy `-f network -b network` combo still routes to the server and `main` returns explicitly. Commit `828b472`.
- **D5 (done, partial)** - inline `mod tests` blocks moved from `backends/{html,plot,raw}.rs` into child `tests.rs` submodules. The remaining `#[cfg(test)] impl` helper blocks (solver backends, `triples.rs`) stay in place: they must access private fields and are used by the external test tree.
  - Diode: companion current was stamped with the wrong sign (+I_eq
    instead of -I_eq); fixed, diode_series_dc now passes.
  - MOSFET: .model directives are now resolved (VTO/KP/LEVEL/L/W/GAMMA/PHI/
    THETA/DELTA), polarity comes from NMOS/PMOS, KP*W/L is applied, and the
    triode/saturation transition is continuous (clamped Vds). Level-1 NMOS
    error dropped from 22% to 0.9%.
  - BJT: the Jacobian used junction conductances where it needs the
    beta-scaled transport conductances; fixed. Newton still limit-cycles for
    resistor-loaded BJT circuits - open.
  - ngspice correctness: 13 -> 14 passed, 2 xpassed (switch ON, diode series).
  - Open: BJT limit cycle, JFET gate diode, MOSFET LEVEL=2 convergence,
    remaining accuracy deltas (temperature defaults, LEVEL=3).
- **B1 (done, branch 
efactor/solver-typestate)** - 68ae245.
  - Added src/solver/system.rs: pure LinearSystem (A/b/complex stamps,
    
esidual_norm(), mark()/truncate() for base reuse) and
    SolverState<SO, State> typestate (Uninitialized -> PatternReady via
    with_pattern()); solve methods exist only on PatternReady.
  - Solver trait gained default solve_system/solve_cplx_system; backends unchanged.
  - Simulator holds SolverState<SO, PatternReady>; pattern initialized once in
    From<Simulation> (init_solver removed).
  - Pure assembly: ssemble_constant/op/tran_base/ac. Newton/Armijo builds pure
    LinearSystems and evaluates residuals via LinearSystem::residual_norm()
    (no solver mutation during line search). TRAN reuses a base system per timestep
    and fast-paths linear circuits with a single solve. op.rs delegates to ind_op.
  - Gates: 774 lib + 1 bin + 21 integration tests pass; clippy nursery/fmt/ci.py clean.
  - ngspice correctness (release): 15/27 passed, 0 xfailed, 2 xpassed, 12 failed
    (no regression vs baseline).
- **B2 (done)** - e531dc1 (generic stamping helpers).
- **B3 (blocked)** - index-keyed state depends on A5 (coupled-inductor branch indices).

---

## Phase A - Correctness and dead weight (1-2 weeks)

### A1. Semiconductor convergence (opportunity #4) - highest value

**Problem:** MOSFET/BJT/JFET `.op` cases still fail to converge or converge to
wrong values (`mos_nmos_level1_sat`, `mos_nmos_level2/3`, `bjt_*`, `jfet_gate_diode`).

**Steps:**
1. Add junction voltage limiting (`pnjlim`-style) to diode/BJT junction exponents.
2. Normalize the MOSFET drain/source orientation (swap when `vds < 0`, track sign).
3. Smooth the cutoff/triode/saturation transitions (continuous `gm`/`gds` at the
   boundaries, or a smoothing factor over a narrow window).
4. Re-run `python scripts/ngspice_correctness.py` after each step.

**Acceptance:** all MOSFET/BJT cases of the ngspice suite pass; overall >= 90%.
**Effort:** 5-8 days. **Depends on:** nothing.

### A2. Integration trait consolidation (opportunity #1)

Delete the test-only `IntegrationMethod` trait and method structs now that
`CompanionCoeffs` owns the hot path; update `src/sim/tests/integration.rs` and
`src/sim/tests/options.rs`.

**Acceptance:** no `Box<dyn IntegrationMethod>` anywhere; all coefficients tested
through `CompanionCoeffs`.
**Effort:** 1 day.

### A3. ForwardEuler (opportunity #2)

Forward Euler currently silently uses Backward Euler coefficients.

**Recommendation:** remove the variant from `IntegrationMethodEnum`, the public
`api::IntegrationMethod`, and the `"forward_euler"` serde/grammar mapping, returning
a parse error. Explicit Euler is unsuitable for stiff circuits; ngspice defaults to
trapezoidal.

**Acceptance:** `--integration forward_euler` is rejected with a clear error;
no aliasing remains.
**Effort:** 0.5 day.

### A4. CSW control current (opportunity #3)

Resolve the controlling voltage-source name to its branch variable index during
setup and return `x[branch_idx]` from `control_current()`.

**Acceptance:** `csw_current_control` ngspice case passes.
**Effort:** 1 day.

### A5. Coupled inductors (opportunity #5)

The model is explicitly incomplete: empty `get_pairs`, and `Pairs<Numeric, 2>` /
`Triples<Numeric, 4>` cannot hold the stamps needed.

**Decided design (to execute in a fresh session):**

For `v = L·di/dt` the companion model is `i = G·v + i_hist` with the exact 2x2 matrix
`G = (dt/a0)·L⁻¹ = (dt/a0)/K · [[L2, -M], [-M, L1]]`, `K = L1·L2 - M²`.
That needs **16 triple entries** (4 nodes × 4 nodes) and **4 pair entries**, not 4/2.

Blockers to resolve first:
1. `Element::get_time_variant_triples` is hard-coded to `Triples<Numeric, 4>`
   (models/mod.rs); widen it (e.g. to 16 with a `triples4_to_16` pad) and update the
   dispatch-coverage length assertions.
2. `CoupledInductorsBundle` needs `current_history1/2` and `previous_voltage1/2`
   for BDF/trapezoidal history.
3. Decide whether the individual inductors keep stamping their self terms
   (current design: K adds mutual terms to standalone L elements) or whether K owns
   both branch equations. The exact matrix suggests the latter: remove the
   standalone self stamps for inductors referenced by a K element.

**Acceptance:** transformer test with known turns ratio matches ngspice.
**Effort:** 3-5 days. **Depends on:** A1 (convergence tooling).

---

## Phase B - Solver and state (1-2 weeks)

### B1. Solver typestate (opportunity #7, leftover from pipeline Stage 3)

Today: `reset(); build_*; insert_*; solve()` with mutable solver state.

**Steps:**
1. Introduce `Solver::solve_system(&mut self, a: &[(usize, usize, Numeric)], b: &[(usize, Numeric)])`
   as the single public entry, keeping `try_init` internal.
2. If more safety is wanted, a typestate `Solver<Uninitialized> -> Solver<PatternReady> -> Solver<Solving>`.

**Acceptance:** `execute_command`, `find_op` and `tran_step` no longer call
`reset`/`insert_*` directly; solver tests updated.
**Effort:** 3-5 days, high risk (touches every analysis).

### B2. Generic element stamping helper (opportunity #10)

The `elements.iter().filter_map(...).flat_map(...).for_each(...)` pattern appears
~8x in `src/sim/mod.rs`.

**Steps:** add `fn stamp_elements<T: IntoIterator<Item = ...>>(&mut self, f: impl Fn(&Element) -> Option<T>, stamp: impl Fn(&mut SO, T))` or a small `Stamp` trait.

**Acceptance:** 8 duplicated sites replaced; behavior unchanged.
**Effort:** 1 day.

### B3. Index-keyed state (opportunity #8)

`HashMap<Arc<str>, Numeric>` for inductor currents and string comparisons for
variables become index-based (`Vec` keyed by element/branch index).

**Acceptance:** no string-keyed numeric state remains in `src/sim`.
**Effort:** 2 days. **Depends on:** A5 (branch indices).

---

## Phase C - Architecture (2-3 weeks)

### C1. Element enum decomposition (opportunity #6)

~40 variants x 15 match methods. Keep static dispatch but split into category
sub-enums (`Semiconductor`, `Source`, `Reactive`, ...) or generate the arms with a
macro.

**Acceptance:** `models/mod.rs` match-arm count per method drops; dispatch coverage
tests still pass.
**Effort:** 3-5 days.

### C2. Result IR slimming (opportunity #9)

`Sim::Op(Vec<(Variable, Numeric)>)` embeds full variables in every result point.
Key results by variable index with one shared variable table; backends already
consume `OutputData`.

**Acceptance:** result types hold indices; `OutputData` preparation resolves names.
**Effort:** 3-5 days. **Depends on:** B3.

---

## Phase D - Cleanup (opportunistic)

| # | Item | Effort |
|---|------|--------|
| D1 | `BackendError::Unimplemented`, `CantFindMaxMin` message typos | minutes |
| D2 | Network loop as a subcommand instead of blocking `main` | 1 day |
| D3 | `spot.rs` magic-number audit | 1 day |
| D4 | ~~Regenerate element docs (`gen_element_docs`) after model changes~~ obsolete: the generator was removed; update the Typst pages in `doc/en/chapters/` manually | done |
| D5 | Inline test modules -> `tests.rs` submodules | 2-3 days, mechanical |

---

## Mapping to `notes/todo.md` priorities

| todo.md item | Plan items |
|--------------|-----------|
| Model feature parity (Critical, 6-9 weeks) | A1, A5, C1; model params enum from todo |
| MCP integration (High, 2-3 weeks) | After A1: accuracy comparison becomes trustworthy |
| `.step` parameter sweeps | New item - fits after B1 (command execution) |
| `.tran UIC` | New item - fits after B1/B2 |
| clippy test file updates | Done (current tree is clippy-clean) |

## Suggested first slice

1. **A1 step 1-2** (junction limiting + drain/source normalization) with the ngspice
   suite as gate.
2. **A2 + A3 + A4** as quick wins in one branch.
3. Re-evaluate the remaining sequence with fresh test numbers.
