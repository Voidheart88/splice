# Data Transformation Pipeline Refactor

**Status:** Stage 1 implemented (Cli → src/cli.rs, frontend/backend/sim conversions moved to their modules)
**Declared pipeline:** `CLI → Frontend → Simulation → Solver → Results → Backend → Output`

## Design principles

1. **`From`/`TryFrom` at every layer boundary.** Each stage type transforms itself into
   the next stage type instead of being assembled by the caller:
   `Cli → Box<dyn Frontend>`, `Cli → Box<dyn Backend>`,
   `SimulationRequest → SimulationResults`, `SimulationResults → Vec<OutputData>`.
   Failed conversions use `TryFrom` with a typed error.
2. **As functional as possible.** Stages consume their input and return the next value;
   no hidden `&mut self` mutations where a pure transformation suffices.
3. **Imperative shell, functional core.** I/O (file, network, logging) stays at the edges;
   the transformations between them are pure.

## Reality check

The stages exist, but the boundaries leak:

- `main.rs` owns frontend/backend/solver selection (3 FIXMEs).
- `SolverOutput` carries placeholder fields (`iterations: 0`, `converged: true`).
- `api.rs` re-implements the pipeline inline and classifies errors by string matching.
- `Simulation` is cloned repeatedly between stages.
- `SolverInput.previous_solution` uses `DVector` and is never consumed.

## Stage 0 - Guard rails

- End-to-end golden tests per stage boundary (SPICE → Simulation → Sim → OutputData).
- Record current behavior; no code changes.

## Stage 1 - Move stage types into their owning modules

| Move | From | To |
|------|------|-----|
| `Cli` + `ApplicationError` | `main.rs` | `src/cli.rs` |
| `TryFrom<&Cli> for Box<dyn Frontend>` | `main.rs` | `frontends/mod.rs` |
| `BackendRequest` + impl | `main.rs` | `backends/mod.rs` |
| `SimulationRequest` + impl | `main.rs` | `sim/pipeline.rs` |

Result: `main()` is pure orchestration (~15 lines), FIXMEs deleted.

## Stage 2 - Tighten the IR types

- Drop (or actually use) `SolverInput.previous_solution`; it leaks nalgebra into
  the solver-agnostic IR.
- Track real `iterations`/`converged` in `SolverOutput` or delete the placeholder fields.
- `run_sim_pipeline` must return `Err` on failure instead of `Ok(SolverOutput::failed(..))`.
- Remove the `eprintln!("DEBUG ...")` and the `simulation.clone()` in the request type.
- Move `SimulationResults.options` out of the result type (expensive clone; options are
  needed by the backend stage, so pass them through the pipeline explicitly).

## Stage 3 - Pure core, imperative shell

- Extract `fn simulate_command(sim: &Simulation, cmd: &SimulationCommand) -> Result<Sim, SimulatorError>`;
  keep `Simulator` for solver-state orchestration only.
- Replace `Vec<SimulationOption>` + per-use `find_map` scans with one typed
  `SimulationOptions` struct with defaults.
- Make every stage consume its input (`Simulation → PreparedSimulation → …`) so the
  pipeline is a chain of transformations rather than clones.

## Stage 4 - One error taxonomy

- Single `SpliceError` enum (`Frontend`, `Simulation`, `Solver`, `Backend`) with `From` impls;
  the public `SimError` wraps it.
- Delete string-based classification (`error_str.contains("converge")`) and the duplicate
  `FrontendError::PestError` / `ParseError`.

## Stage 5 - Tests where they belong

- Move `api.rs` and `main.rs` inline test modules into `src/tests/`.

**Commit sequence:** Stage 1 → 2 → 4 → 3 → 5.

---

# Other Refactor Opportunities

## High value (correctness / dead weight)

1. **Dead integration trait system** - `IntegrationMethod` trait and the
   `BackwardEuler`/`BDF`/`ForwardEuler`/`Trapezoidal` structs are test-only now that
   `CompanionCoeffs` owns the hot path. Consolidate to one representation.
2. **ForwardEuler is silently BackwardEuler** in `CompanionCoeffs` - implement explicit
   Euler or reject the variant at parse time.
3. **Switch CSW control current** returns 0 (`control_current()` placeholder) - resolve
   the controlling vsource name to a branch index in `x`.
4. **MOSFET/BJT/JFET convergence** - the remaining ngspice correctness failures.
   Likely causes: hard cutoff/triode/saturation region jumps, no junction voltage
   limiting, drain/source normalization.
5. **Coupled inductors** are explicitly incomplete (`FIXME`) - `get_pairs` is empty and
   `Pairs<Numeric, 2>` cannot hold the 4 stamps needed.

## Medium (architecture)

6. **`Element` god-enum** - ~40 variants × 15 match-based methods. Keep the enum
   (deliberate static dispatch) but generate arms with a macro or split into category
   sub-enums (`Semiconductor`, `Source`, `Reactive`).
7. **Solver trait shape** - `insert_a`/`insert_b`/`reset`/`try_init` mutate solver state;
   their FIXME asks for a typestate. Cleaner: `Solver::solve(&Matrix, &Vector)`.
8. **String-keyed state** - `HashMap<Arc<str>, Numeric>` for inductor current updates;
   `Variable` names used as identities. Use indices.
9. **Result IR** - `Sim::Op(Vec<(Variable, Numeric)>)` embeds full variables in every
   result point; key by index with one shared variable table.
10. **Repeated element-stamping boilerplate** - the
    `elements.iter().filter_map(...).flat_map(...).for_each(...)` pattern appears ~8x in
    `sim/mod.rs`; extract a generic `stamp_elements`.

## Low (cleanup)

11. `BackendError::Unimplemented`, `CantFindMaxMin` typos in user-facing messages.
12. Network loop blocking `main` - move to a subcommand.
13. `spot.rs` magic-number audit (most constants centralized already).
14. Regenerate element docs when model docs change (`gen_element_docs`).
15. Inline test modules → `tests.rs` submodules across models.
