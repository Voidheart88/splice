# Contributing to Splice

Thank you for contributing to Splice! This document provides guidelines and information for contributors.

## Development Workflow

### Running Tests
```bash
# Run all tests
cargo test

# Run tests for a specific module
cargo test --lib models::resistor

# Run tests with output
cargo test -- --nocapture
```

### Mutation Testing

[`cargo-mutants`](https://mutants.rs/) checks whether the tests detect small
changes to the production code. The project tracks its mutation score and the
remaining work in [`docs/notes/mutants-triage.md`](docs/notes/mutants-triage.md) and
[`docs/notes/missed-mutants.md`](docs/notes/missed-mutants.md).

```bash
# Run the mutants for one file while adding kill tests
cargo mutants -f src/models/controlled_sources/vccs.rs --iterate -j 8

# Generate a grouped report from the latest run
python3 scripts/mutants_report.py report --top 30 --by-phase

# Verify that every uncovered function is documented or allowlisted
python3 scripts/mutants_report.py check-docs
```

When a test is added to kill mutants, include a `**Mutation coverage**` section
in its docstring naming the source file and `cargo-mutants` function. See the
[docstring convention](docs/notes/mutants-triage.md#test-docstring-convention)
for the exact format. Do not add a test that merely executes the code: the test
must fail for the mutant it claims to cover.

### Running Benchmarks

Benchmarks use the Criterion framework. To run them:

```bash
# Run all benchmarks (bench targets require the bench-internals feature)
cargo bench --features bench-internals

# Run a specific benchmark
cargo bench --bench performance --features bench-internals
```

### Comparative Benchmarks (Python, vs ngspice)

`scripts/` holds the comparative suites (full index in `scripts/README.md`).
They are not part of `cargo test`: they need an external ngspice and a built
Splice binary, and they answer "how do we compare with ngspice on the same
circuits?".

Prereqs:
- `ngspice` on PATH - on Windows the console build `ngspice_con.exe` (the
  GUI `ngspice.exe` hangs under redirection). Override with `NGSPICE_BIN`.
- Splice built: `cargo build --release` (override with `SPLICE_BIN`).

Correctness - ngspice as golden reference, node voltages compared:
```bash
python scripts/ngspice_correctness.py --list
python scripts/ngspice_correctness.py
python scripts/ngspice_correctness.py --case r_divider -v
```

Performance - homogeneous RD ladder at E12 section counts, 10 to 1M
sections, best of 5, SVG diagram:
```bash
python scripts/e12_ladder_bench.py
E12_MIN_SECTIONS=100 E12_MAX_SECTIONS=10000 python scripts/e12_ladder_bench.py
```
The ladder script generates both netlist formats per point, times Splice
and ngspice end-to-end, deletes the netlists afterwards and writes
`reports/e12-rd-ladder-benchmark.svg`. Record results in a dated note
(`docs/notes/ngspice-comparison-<date>.md`).

Size tests belong to these scripts, not to the cargo test corpus - a
netlist whose analysis takes minutes is a size test (see
`src/tests/e2e/mod.rs`).

### The `bench-internals` Feature

Splice exposes internal modules as `#[doc(hidden)] pub` so external benchmark
binaries can use them. The `bench-internals` feature additionally enables the
benchmark prelude module:

- **Default build**: internal modules are available but hidden from docs
- **With `bench-internals`**: `splice::bench_prelude` is compiled as well

**For Benchmark Authors:**

When writing benchmarks that need access to internal functions:

1. The benchmark will automatically have access when run with `--features bench-internals`
2. Import internal types normally:
   ```rust
   use splice::sim::integration::BackwardEuler;  // Internal, but accessible with feature
   use splice::solver::FaerSolver;
   ```
3. Test your benchmark compiles:
   ```bash
   cargo bench --bench your_benchmark --features bench-internals --no-run
   ```

### Benchmark Prelude Module

When using the `bench-internals` feature, you can use the benchmark prelude module:

```rust
#[cfg(feature = "bench-internals")]
use splice::bench_prelude::*;
```

The prelude re-exports commonly used types and utilities:
- `Numeric` - The numeric type used throughout splice
- `Solver` - The solver trait
- `FaerSolver`, `FaerSparseSolver`, `NalgebraSolver`, `RSparseSolver`, `SpliceSolver` - Solver implementations
- `Unit`, `Variable` - Model types
- `SerdeCircuit`, `SerdeElement`, `SerdeOption`, `SerdeSimulation` - Frontend types
- `create_simulation_from_spice()` - Parse SPICE netlists
- `run_sim_for_benchmark()`, `run_sim_with_results()` - Simulation runners
- `generate_solvable_system()` - Helper function to generate test linear systems
- `create_simple_rc_circuit()` - Helper function to create a simple RC test circuit
- `create_medium_circuit(size)` - Helper function to create medium-sized test circuits
- `create_large_circuit(rows, cols)` - Helper function to create large resistor grid circuits
- `generate_rc_step_circuit()` - Helper function to create RC step response circuits for error testing
- `rc_analytical_solution_golden()` - Analytical solution for RC step response

This reduces boilerplate in benchmark files and ensures consistency across the benchmark suite.

**Note:** The `bench_prelude` module is excluded from public documentation (`#[doc(hidden)]`) as it is intended for internal benchmark use only.

## Code Style

Please follow the style guide in [`docs/notes/style-guide.md`](docs/notes/style-guide.md). Key points:

### Transformation Pipeline Pattern

Splice follows a transformation pipeline architecture where data flows through explicit stages:

```
CLI → Frontend → Simulation → Solver → Results → Backend → Output
```

Each function should be a clear transformation from input to output:

```rust
// ✅ Good: Explicit transformation
fn into_simulation(self: Box<Self>) -> Result<Simulation>;

// ❌ Bad: Hidden behavior
fn process(&mut self) -> Result<()>;  // What does this do?
```

### Naming Conventions

| Pattern | Example | When to Use |
|---------|---------|-------------|
| `into_X()` | `into_simulation()` | Consumes `self`, transforms to type `X` |
| `from_X()` | `from_cli()` | Creates instance from type `X` |
| `build_X()` | `build_elements()` | Constructs `X` from components |
| `parse_X()` | `parse_resistor()` | Parses `X` from text/tokens |
| `X_to_Y()` | `token_to_element()` | Transforms `X` into `Y` |

### Clippy Lints (Enforced)

The following Clippy lints are **enforced at compile time** via `#![warn()]` in `lib.rs` and `main.rs`:

**Core Lints:**
1. **`clippy::use_self`** - Use `Self` instead of repeating type names
2. **`clippy::option_if_let_else`** - Use `map_or`/`map_or_else` instead of `if let/else`
3. **`clippy::suboptimal_flops`** - Use `mul_add()` for better FP accuracy
4. **`clippy::derive_partial_eq_without_eq`** - Derive `Eq` with `PartialEq`
5. **`clippy::or_fun_call`** - Use lazy evaluation (`_else` variants)
6. **`clippy::too_many_arguments`** - Max 7 params (exceptions documented)

**Style Lints:**
7. **`clippy::len_zero`** - Use `.is_empty()` instead of `.len() == 0`
8. **`clippy::manual_range_contains`** - Use `.contains()` for range checks
9. **`clippy::manual_strip`** - Use `.strip_prefix()`/.`strip_suffix()` instead of manual
10. **`clippy::single_match`** - Use `if let` for single-arm matches
11. **`clippy::derivable_impls`** - Use `#[derive]` when possible
12. **`clippy::collapsible_if`** - Combine nested if statements with `&&`
13. **`clippy::redundant_clone`** - Remove unnecessary `.clone()`
14. **`clippy::ptr_arg`** - Use slices `&[_]` instead of `&Vec`

**Check your code:**
```bash
cargo clippy --all-targets --all-features -- -D warnings
```

CI additionally enables nursery lints:
```bash
cargo clippy --all-targets --all-features -- -D warnings -W clippy::nursery
```

The lints are warnings by default; CI promotes them to errors with `-D warnings`,
ensuring consistent code quality across the project.

### Code Organization

- **Function length**: Maximum 50 lines, target <30 lines
- **Module documentation**: Every module must have `//!` docs
- **Function documentation**: Public functions must document inputs, outputs, and errors
- **Error handling**: Use contextual error messages

See [`docs/notes/style-guide.md`](docs/notes/style-guide.md) for complete guidelines with examples.

## Adding New Models

1. Create a new module in `src/models/your_model/`
2. Implement the element bundle (see existing bundles such as `ResistorBundle`)
3. Add a variant to the `Element` enum in `src/models/mod.rs`
4. Add serde support in `serde.rs`
5. Add SPICE parser support in `spice.rs`
6. Add tests in `tests.rs`
7. Re-export from `src/models/mod.rs`

Example structure:
```rust
//! The Resistor Module
//!
//! This module handles resistor parsing, modeling, and simulation.

use super::*;

/// A structure representing a resistor
#[derive(Debug, Clone, PartialEq)]
pub struct ResistorBundle {
    // ...
}

impl ResistorBundle {
    pub fn new(name: Arc<str>, /* ... */) -> Self {
        // ...
    }
}

// Add a variant to the `Element` enum in `src/models/mod.rs`:
// Resistor(ResistorBundle),

#[cfg(test)]
mod tests {
    // ...
}
```

## Adding New Frontends/Backends

### Frontends

1. Create module in `src/frontends/your_frontend.rs`
2. Implement the `Frontend` trait:
   ```rust
   impl Frontend for YourFrontend {
       fn simulation(&self) -> Result<Simulation, FrontendError> {
           // Parse input and build simulation
       }
   }
   ```
3. Add to `src/frontends/mod.rs`
4. Add tests

### Backends

1. Create module in `src/backends/your_backend.rs`
2. Implement the `Backend` trait:
   ```rust
   impl Backend for YourBackend {
       fn output(&self, results: SimulationResults) -> Result<(), BackendError> {
           // Write results to output
       }
   }
   ```
3. Add to `src/backends/mod.rs`
4. Add tests

## Documentation

### Writing Documentation

- **Module docs**: Every module must have `//!` documentation
- **Function docs**: Public functions must document:
  - What transformation occurs
  - Input requirements
  - Output guarantees
  - Error conditions
- **Examples**: Include `# Example` sections where helpful

The full conventions (docstrings, notes lifecycle, what belongs where) are in
[`docs/notes/style-guide.md`](docs/notes/style-guide.md) and
[`docs/notes/README.md`](docs/notes/README.md).

## Reporting Bugs

Please include:
- SPICE netlist or circuit description
- Expected vs. actual behavior
- Error messages (Splice should provide clear diagnostics!)
- Splice version

## Performance Issues

If you encounter performance problems:

1. Run benchmarks to identify the bottleneck
2. Profile with `cargo flamegraph` or similar tools
3. Consider:
   - Matrix solver choice (faer, nalgebra, rsparse)
   - Integration method (Backward Euler, Trapezoidal, BDF)
   - Time step size in transient simulations

## Project Management

Open work, history and status each have exactly one home (see
[`docs/notes/README.md`](docs/notes/README.md) for the lifecycle rules):

| Question | Answer lives in |
|---|---|
| What changed, when, in which version? | [`docs/changelog.md`](docs/changelog.md) |
| Where is the project now? | [`docs/status.md`](docs/status.md) |
| What is next / what is open? | [`docs/todo.md`](docs/todo.md) - the single backlog |
| Which notes exist and are they current? | [`docs/notes/README.md`](docs/notes/README.md) |
| How should code look? | [`docs/notes/style-guide.md`](docs/notes/style-guide.md) |

### Repository layout

| Path | Purpose |
|---|---|
| `src/` | Rust sources (library in `lib.rs`, CLI in `main.rs`) |
| `src/tests/e2e/netlists/` | Netlist corpus: `spice/` (e2e), `ngspice/`, `known_failing/`, `size/` (benchmarks) |
| `benches/` | Criterion benchmarks |
| `scripts/` | Development scripts - index and status in `scripts/README.md` |
| `docs/` | All project documents - index in `docs/README.md` |
| `docs/changelog.md` | Release history |
| `docs/todo.md` | The single backlog |
| `docs/status.md` | Current project status |
| `docs/notes/` | Thoughts: designs, analyses, records, style guide - lifecycle in `docs/notes/README.md` |
| `docs/notes/archive/` | Superseded documents, kept for history and not maintained |
| `docs/papers/` | Reference papers and links |
| `docs/licenses/` | Third-party license inventory |
| `reports/` | Generated output (gitignored) |

### Release process

1. Run the full gate: `just check`, `python3 scripts/ci.py src`,
   `cargo doc --no-deps`, and the documentation review (notes index,
   `docs/status.md`, `scripts/README.md`).
2. Bump the version in `Cargo.toml` (`cargo check` updates `Cargo.lock`)
   and add the `docs/changelog.md` entry.
3. Commit as `chore(release): bump version to vX.Y.Z`, tag `vX.Y.Z`,
   push the commit **and** the tag.

### Backlog hygiene

- `docs/todo.md` is the backlog: move items to `[x]` with a one-line
  result instead of deleting them, so completed work stays traceable.
- Notes whose work landed move to `docs/notes/archive/` (index in
  `docs/notes/README.md`).
- Generated artifacts never enter the repository: `reports/` is
  gitignored, diagrams are committed as SVG.

## Questions?

Feel free to open an issue for any questions or discussions about the codebase.

## License

By contributing to Splice, you agree that your contributions will be dual-licensed under MIT and Apache-2.0, without any additional terms or conditions.
