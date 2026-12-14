# Code Quality Analysis

**Date:** 2026-12-14
**Status:** all findings resolved (see the resolution table below)
**Scope:** all of `src/` production code (~13k lines, 194 files)
**Method:** mechanical scans (unwrap/expect/panic, TODO/FIXME, `#[allow]`, raw `f64`,
duplicated helpers, dead trait surface) plus a read-through of the core modules
(`sim`, `solver`, `models`, `frontends`, `api`).

**Gate status at time of analysis:** `cargo fmt`, strict clippy
(`--all-targets --all-features -- -D warnings -W clippy::nursery`), `cargo test`
(792 lib + 1 bin + 21 integration), `cargo doc` and `scripts/ci.py` all pass.
The findings below are what the gates do **not** catch.

## Overall Assessment

Good structure: no `unsafe`, few `unwrap`s in production paths, strong module
docs, miette diagnostics, functional style, disciplined external test trees.
The main debt is **honesty of abstractions** (things named as if finished but
half-done) and **duplication that will drift**.

## Resolution (2026-12-14)

| Item | Resolution |
|------|------------|
| H1 | Finished: `Sim` variants store variable indices, `VariableTable::resolve` maps them back. A debug invariant exposed a broken test fixture, rewritten as a real transformer test. |
| H2 | `TryFrom<Simulation> for Simulator`; no `expect` left in the construction path. |
| M1 | `kicad.rs` split into `kicad/{mod,types,parser,elements,models}.rs`. |
| M2 | Dead duplicate `validate_unique_elements` removed; `get_variable` delegates to `VariableBuilder`. |
| M3 | `resolve_models!` macro - one variant list for the six blocks. |
| M4 | `Solver::residual_norm` removed from the trait and all backends. |
| M5 | Forward Euler removed from the `sim` module docs. |
| M6 | Elements restored after the AC sweep; regression test proves a following OP matches a fresh run. |
| L1 | `sign() -> Numeric`, `Numeric::mul_add`, no raw `f64` literals. |
| L2 | Stale `collapsible_if` allow removed (no warnings remain). |
| L3 | `SchematicError` derives `thiserror::Error`. |
| L4 | Solver methods return slices. |
| L5 | `ac.rs` imports + `MAX_JUNCTION_EXPONENT` constant. |
| L6 | `NUMERIC_*` re-exports removed from the crate root. |

Open: FIXME/TODO inventory still open - `scripts/ci.py` has no check for it yet.

## High Severity

### H1. B5 result IR slimming is shape-only

`src/sim/simulation_result.rs`: `VariableTable` was added to
`SimulationResults`, but every `Sim` variant still embeds full `Variable`
objects per result point (`Op(Vec<(Variable, Numeric)>)`, `Tran`, `Ac`,
`DcResult.steps`). The stated acceptance ("result types hold indices") is not
met - the table is stored but never used by the result IR. Additionally
`VariableTable::get(idx)` indexes by Vec position while `Variable` carries its
own `index` field: two sources of truth that can silently drift, and `get` is
linear anyway.

**Decision needed:** finish the conversion (store indices in `Sim`, resolve
names only in `OutputData`) or revert the table and document that.

### H2. Infallible-looking construction that actually panics

`From<Simulation> for Simulator` (`src/sim/mod.rs`) calls `.expect(...)` twice
(solver creation, pattern init); `src/solver/faer_sparse.rs` expects on matrix
construction. `From` cannot report errors, so bad input panics instead of
returning `SimulatorError`. Should be `TryFrom<Simulation>` (all callers already
return `Result`).

## Medium Severity

### M1. `kicad.rs` is a 1258-line moloch (self-acknowledged FIXME)
Pest-pair extraction, 13 element processors, model parameter parsing, net
mapping and simulation assembly in one file. Natural split:
`kicad/{mod,parser,elements,models}.rs`.

### M2. Duplicated core utilities with divergent error types
- `validate_unique_elements`: `frontends/frontend_utils.rs` returns
  `FrontendError`, `models/variable_utils.rs` returns `String`.
- variable creation: `frontends/mod.rs::get_variable` vs
  `models/variable_utils.rs::VariableBuilder::get_or_create`.
Consolidate on the richer implementation.

### M3. Six near-identical model-resolution blocks
`Simulator::from` (`src/sim/mod.rs`) repeats
`filter_map(...).for_each(resolve_model)` per element type. One generic helper
or macro would collapse them.

### M4. Dead trait surface
`Solver::residual_norm` has zero callers - Newton uses
`LinearSystem::residual_norm`. Four backends implement it for nothing.

### M5. Stale documentation
`src/sim/mod.rs` module docs still list Forward Euler as a supported
integration method although the variant was removed.

### M6. Hidden mutation in AC analysis
`run_ac` calls `linearize_circuit_for_ac(self, ...)` which permanently replaces
nonlinear elements in the simulator. Running `.ac` followed by `.op`/`.tran`
in the same deck would simulate linearized elements. Violates the "no hidden
mutations" convention.

## Low Severity

- **L1. `Numeric` discipline leaks:** `sign() -> f64` (`bjt0.rs`, `mos0.rs`),
  `f64::mul_add` instead of `Numeric::mul_add` (`bjt0.rs`, `mos0.rs`),
  `0.0f64` array literals (`vcvrs.rs`, `ccvs.rs`). `backends/plot.rs` is the
  legitimate plotters boundary.
- **L2. Broad lint suppression:** `#![allow(clippy::collapsible_if)]` for the
  whole `sim` module (`src/sim/mod.rs`).
- **L3. Inconsistent error style:** `SchematicError` (`src/api.rs`) hand-writes
  `Display`/`Error` while the rest uses `thiserror`; no miette diagnostics.
- **L4. `&Vec<T>` returns:** `Solver::solve`, `solve_cplx`,
  `SolverState::solve` should return `&[T]`.
- **L5. `ac.rs` style drift:** inline fully-qualified paths and bare literals
  (`- 1.0`, `.min(40.0)`) instead of imports / `Numeric::one()` / named limits.
- **L6. Public API noise:** `NUMERIC_ZERO/ONE/TWO/TEN/PI` re-exported at the
  crate root; trivial constants with no public semantic value.

## FIXME / TODO Inventory (24)

`scripts/ci.py` does not check for FIXME/TODO - that is why they never appear in
the gate. Current inventory by file:

| File | Count | Nature |
|------|-------|--------|
| `src/lib.rs` (test mods) | 5 | Move test modules to `src/tests/mod.rs` - easy |
| `src/frontends/kicad.rs` | 1 | Module split (M1) - structural |
| `src/frontends/network.rs`, `src/backends/network.rs` | 3 | Network is not really a front/backend - structural |
| `src/models/bjt/bjt1.rs` | 1 | Placeholder model - real work |
| `src/models/controlled_sources/vcvrs.rs` | 1 | "Could be a match" - easy |
| `src/models/variable_utils.rs` | 1 | Visibility reduction - medium |
| `src/models/mod.rs` | 1 (TODO) | Csw pairs should resolve control current - behavior gap |
| `src/sim/mod.rs` | 4 | pub autotune, error naming, gmin idea, generic sum helper |
| `src/sim/tests/op.rs` | 2 | Tests failing to converge after DiodeOptions refactor - investigate |
| `src/solver/faer.rs` | 3 (TODO) | Zeroing cost optimization |

## Positives Worth Keeping

- Excellent module-level documentation and pipeline docs
- `LinearSystem` typestate is clean, pure and well-tested
- Structured errors (`thiserror` + miette) with actionable help text
- External test trees with mutation-coverage docstrings
- The `Element` dispatch macro keeps 26 variants manageable

## Suggested Order of Attack

1. `TryFrom<Simulation> for Simulator` (H2) - kills production panics
2. Remove dead `Solver::residual_norm` (M4), fix stale FE docs (M5)
3. Consolidate duplicated helpers (M2)
4. Decide H1: finish or revert `VariableTable`
5. `kicad.rs` split (M1)
6. Add FIXME/TODO to `ci.py` once the inventory is triaged
