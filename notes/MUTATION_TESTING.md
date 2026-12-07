# Mutation Testing

This document tracks the effort to close the gap between the test suite and
the behaviour of the production code using [`cargo-mutants`](https://mutants.rs/).

## Baseline

| Item | Value |
|---|---|
| Baseline commit | `f8b692e` (`feat: AC analysis with nonlinear devices`) |
| cargo-mutants | 27.1.0 |
| Baseline run | 2026-12-04T21:48:15Z |
| Tests | 478 `#[test]` functions |
| Caught | 909 |
| **Missed** | **1453** |
| Unviable | 697 |
| Timeout | 3 |
| Mutation score (caught / caught+missed) | **38.5%** |

Missed mutants by implementation phase:

| Phase | Scope | Missed mutants |
|---|---|---:|
| P1 | Structural/accessor tests: controlled sources, `models/mod.rs`, `Triples`/`Pairs` | 324 |
| P2 | Formula/waveform tests: integration methods, pulse/sine/step sources, capacitor/inductor history | 281 |
| P3 | Semiconductor stamps: BJT, diode, MOSFET, coupled inductors, resistor | 332 |
| P4 | Simulation core: `sim/mod`, `ac`, `autotune`, `newton_armijo`, `dc`/`tran` | 215 |
| P5 | Frontends, backends, solvers | 205 |
| P6 | Bench helpers, `lib`/`main`/`api`, network/spot, documented exclusions | 96 |
| | **Total** | **1453** |

Baseline hotspots — functions:

| File | Function | Missed |
|---|---|---:|
| `src/models/bjt/bjt0.rs` | `Bjt0Bundle::triples` | 118 |
| `src/models/controlled_sources/vccs.rs` | `VCCSBundle::node_indices` | 81 |
| `src/models/controlled_sources/vcvrs.rs` | `VCVSBundle::node_indices` | 81 |
| `src/models/bjt/bjt0.rs` | `Bjt0Bundle::pairs` | 52 |
| `src/models/diode/mod.rs` | `DiodeBundle::pairs` | 32 |
| `src/sim/mod.rs` | `Simulator<SO>::generate_initial_guess` | 27 |
| `src/sim/mod.rs` | `Simulator<SO>::adjust_timestep` | 23 |
| `src/bench_prelude.rs` | `create_large_circuit` | 20 |
| `src/bench_prelude.rs` | `generate_solvable_system` | 18 |
| `src/models/coupled_inductors/mod.rs` | `CoupledInductorsBundle::get_ac_triples` | 18 |

Baseline hotspots — files:

| File | Missed |
|---|---:|
| `src/models/bjt/bjt0.rs` | 185 |
| `src/models/mod.rs` | 97 |
| `src/models/controlled_sources/vcvrs.rs` | 96 |
| `src/models/controlled_sources/vccs.rs` | 85 |
| `src/sim/integration/bdf.rs` | 84 |
| `src/sim/mod.rs` | 75 |
| `src/models/diode/mod.rs` | 62 |
| `src/sim/ac.rs` | 61 |
| `src/bench_prelude.rs` | 53 |
| `src/frontends/kicad.rs` | 53 |

## Triage Categories

Every missed mutant falls into one of these categories. Record the decision in
the phase progress log as the function is handled.

| Category | Action |
|---|---|
| Missing or weak test | Add a kill test with a `**Mutation coverage**` docstring |
| Dead code | Mark with `FIXME: Dead code ...` and remove it in the owning phase |
| Equivalent mutant | Add a justified `exclude_re` entry and document it below |
| Environment-only code (CLI entrypoint, logging, network loop) | Cover with an integration test or document an exclusion |
| Formatting-only (`Debug`/`Display`, unit suffixes) | Cover exact output or document an exclusion |

## Workflow

Work function by function, not mutant by mutant.

1. List the mutants for one file:
   ```bash
   cargo mutants --list -f src/models/bjt/bjt0.rs
   ```
2. Read the function and classify the mutations:
   - return value replaced: assert the exact `Ok`/`Err`/`Some`/`None` value
   - arithmetic: use non-identity operands and hand-computed expectations
   - comparisons: test just below, at, and just above the boundary
   - match arms: one test per arm
   - unary operators: use sign-sensitive cases
3. Add the smallest unit test that fails for every mutant in that function.
4. Verify only that file:
   ```bash
   cargo mutants -f src/models/bjt/bjt0.rs --iterate -j 8
   ```
5. Add the mutation-coverage docstring described below.
6. Run the full checks:
   ```bash
   cargo fmt
   cargo clippy --all-targets --all-features -- -D warnings -D clippy::nursery
   cargo test
   ```
7. Remove the function from the ratchet allowlist once its mutants are caught.
8. Commit in small, reviewable batches (one module or a few related functions).

Prefer this order when a surviving mutant is found:

1. **Delete dead code.** If the mutated expression is never read, the mutant is
   equivalent and the code should be removed.
2. **Add a real test.** If the code is reachable, test the exact behaviour.
3. **Document an exclusion.** Only for genuinely equivalent or untestable code,
   with a reason in this document.
4. Never weaken an assertion or add `#[allow(dead_code)]` to hide the problem.

## Test Docstring Convention

Every test added or strengthened for mutation coverage must include a
`**Mutation coverage**` section after the existing Given/When/Then block.

```rust
/// [VCCSBundle] Node indices preserve terminal order
///
/// **Given** a VCCS with positive=3, negative=5, ctrl+=7, ctrl-=9
/// **When** `node_indices()` is called
/// **Then** it returns `(Some(3), Some(5), Some(7), Some(9))`
///
/// **Mutation coverage**
/// - `src/models/controlled_sources/vccs.rs` — `VCCSBundle::node_indices`
///   (kills all tuple-field substitutions, `FnValue`; exact 4-tuple assertion)
#[test]
fn test_vccs_node_indices_preserves_terminal_order() {
    // ...
}
```

Rules:

- One bullet per targeted function.
- The first backticked token is the source path; the second is the
  `cargo-mutants` function name. Use the name exactly as shown by
  `cargo mutants --list`.
- Do **not** put line numbers in docstrings; they drift. Function names are
  stable.
- Mention the mutation classes the test kills, for example
  “kills `/`→`*`, `/`→`%`, `+`→`-`”.
- Tests that are not kill tests do not need the section.

The helper script can check the convention:

```bash
python3 scripts/mutants_report.py check-docs
```

## Test Strength Checklist

Use these rules when designing kill tests:

- Assert exact values or a justified floating-point tolerance; avoid `is_some`,
  `len() > 0`, or wide numeric ranges.
- Use distinct, asymmetric inputs (for example terminal indices `3, 5, 7, 9`)
  so swapped fields or operands cannot survive.
- Cover every match arm, including the `None`/empty/fallback arm.
- Cover both success and error paths for every `Result`-returning function.
- Test boundary values immediately below, at, and above every threshold.
- Test zero, negative, non-identity, and where relevant non-finite inputs.
- For floating point, use `approx::assert_relative_eq!` or `assert_float_eq`
  with an explicit tolerance.
- Verify the test with a scoped `cargo mutants -f <file>` run. A test that
  merely increases coverage but does not fail for the mutant is not a kill
  test.

## Ratchet Allowlist

`notes/mutation-allowlist.txt` lists the functions that still have missed
mutants and no test docstring. It is a ratchet, not a permanent exclusion:

- `check-docs` passes while every uncovered function is allowlisted.
- When a function gets a kill test, remove or regenerate its allowlist entry.
- Regenerate the list from the current baseline with:
  ```bash
  python3 scripts/mutants_report.py gen-allowlist
  ```
- The generator automatically drops functions that already have a
  `**Mutation coverage**` docstring.

## Exclusion Policy

Exclusions are intentionally empty at baseline. To exclude a mutant, add an
entry to `.cargo/mutants.toml` and record it here:

| Mutant/file | Reason | Date |
|---|---|---|
| `<impl IntegrationMethod for BDF>::capacitor_history_current` | Returns the placeholder `0.0` by design (BDF history is handled by `capacitor_history_contribution`); replacing it with `Default::default()` is equivalent. | 2026-12-06 |
| `<impl IntegrationMethod for BDF>::inductor_history_current` | Returns the placeholder `0.0` by design (BDF history is handled by `inductor_history_contribution`); replacing it with `Default::default()` is equivalent. | 2026-12-06 |

Guidelines:

- Prefer `exclude_globs` for whole files that are genuinely outside
  `cargo test` (for example documentation-only or generated code).
- Prefer `exclude_re` for cross-cutting, provably equivalent mutations.
- Use `#[mutants::skip]` only for a small number of local, justified cases; it
  requires the tiny `mutants` crate as a regular dependency.
- Every exclusion must state why the mutant is equivalent or untestable.

## Known Cleanup Items

_None remaining._ The baseline dead code in `src/models/bjt/bjt0.rs`
(`_g_m`, `_g_mr`, and the unused derivative calculations in the
`match_three_terminal(...).all(...)` closure) has been removed.

## Tooling

| File | Purpose |
|---|---|
| `.cargo/mutants.toml` | Shared cargo-mutants defaults; exclusions are empty at baseline |
| `scripts/mutants_report.py` | `report`, `check-docs`, and `gen-allowlist` commands |
| `notes/mutation-allowlist.txt` | Ratchet allowlist of currently uncovered functions |

Useful commands:

```bash
# Baseline report by phase, file, function, and genre
python3 scripts/mutants_report.py report --top 30 --by-phase

# Verify every missed mutant function is documented or allowlisted
python3 scripts/mutants_report.py check-docs

# Refresh the allowlist after adding tests (drops documented functions)
python3 scripts/mutants_report.py gen-allowlist

# Scoped mutation run while working on one file
cargo mutants -f src/models/controlled_sources/vccs.rs --iterate -j 8

# Sharded full run (planned for CI)
cargo mutants --shard 1/4 --iterate
```

## Progress Log

| Phase | Status | Missed before | Missed after | Notes |
|---|---|---:|---:|---|
| P0 | Done | 1453 | 1453 | Baseline, tooling, docstring convention, ratchet allowlist |
| P1 | Pending | 324 | | |
| P2 | Pending | 281 | | |
| P3 | Pending | 332 | | |
| P4 | Pending | 215 | | |
| P5 | Pending | 205 | | |
| P6 | Pending | 96 | | |

### Verified progress (2026-12-06)

Scoped `cargo mutants` runs against the current test suite:

| File | Baseline missed | Mutants | Caught | Unviable | Missed after |
|---|---:|---:|---:|---:|---:|
| `src/models/pairs.rs` | 7 | 34 | 30 | 4 | 0 |
| `src/models/triples.rs` | 35 | 52 | 46 | 6 | 0 |
| `src/sim/integration/forward_euler.rs` | 16 | 22 | 21 | 1 | 0 |
| `src/sim/integration/backward_euler.rs` | 0 | 22 | 21 | 1 | 0 |
| `src/sim/integration/trapezoidal.rs` | 19 | 30 | 29 | 1 | 0 |
| `src/sim/integration/mod.rs` | 10 | 14 | 13 | 1 | 0 |
| `src/sim/integration/bdf.rs` | 84 | 86 | 84 | 2 | 0 |
| `src/models/vsource_pulse/mod.rs` | 31 | 85 | 58 | 27 | 0 |
| `src/models/controlled_sources/ccvs.rs` | – | 58 | 44 | 14 | 0 |
| `src/sim/dc.rs` | – | 17 | 15 | 2 | 0 |
| `src/sim/options.rs` | – | 10 | 8 | 2 | 0 |
| `src/sim/simulation_result.rs` | – | 17 | 14 | 3 | 0 |
| `src/solver/faer.rs` | – | 20 | 20 | 0 | 0 |

Kill tests were added for the `Triples`/`TripleIdx` containers (length,
indexing, iteration, size hints) and for the integration formulas
(Forward/Backward Euler, Trapezoidal, BDF coefficients and history
contributions).

Later scoped runs added kill tests for the CCVS MNA stamp (KCL + branch
equation), nested DC sweeps (outer-major grid, non-zero start, fractional
step), BDF method names for every order, the integrator AC stamp
(`H(jω) = gain/(jω)`), and singular-matrix detection (dense pivot check and
sparse non-finite guard).

The `_g_m` / `_g_mr` dead code in `src/models/bjt/bjt0.rs` was removed.

## Success Criteria

- No missed mutants outside the documented exclusion list.
- Every function with missed mutants is either covered by a kill test with a
  `**Mutation coverage**` docstring or has a documented exclusion reason.
- A scoped `cargo mutants -f <file>` run shows the file's mutants as caught,
  unviable, or intentionally excluded.
- `cargo fmt`, the enforced clippy command, and `cargo test` pass.
- The `check-docs` ratchet passes in CI once the allowlist has been reduced to
  only intentional exclusions.
