# Splice Coding Style Guide

## Core Principles

### 1. **Explicit Data Transformation** ⭐

Every function should be a clear transformation from input to output.

```rust
// ✅ Good: Explicit transformation
fn into_simulation(self: Box<Self>) -> Result<Simulation>;

// ❌ Bad: Hidden behavior
fn process(&mut self) -> Result<()>;  // What does this do?
```

**Rule**: Method names should clearly state what transformation occurs.

### 2. **Functional Core, Imperative Shell**

Keep business logic pure and testable; isolate side effects.

```rust
// ✅ Good: Pure transformation
fn build_elements(tokens: &[Token]) -> Result<Vec<Element>>;

// ✅ Good: Side effect isolated to main()
fn main() -> Result<()> {
    let data = parse_file()?;      // Side effect
    let elements = build_elements(&data)?;  // Pure
    write_output(&elements)?;      // Side effect
}
```

### 3. **Pipeline Architecture**

Data flows through explicit stages:

```
CLI → Frontend → Simulation → Solver → Results → Backend
```

Each stage:
- Takes input from previous stage
- Transforms it
- Passes to next stage

See [`doc/en/architecture.md`](../doc/en/architecture.md) for details.

---

## Naming Conventions

### Transformation Methods

| Pattern | Example | When to Use |
|---------|---------|-------------|
| `into_X()` | `into_simulation()` | Consumes `self`, transforms to type `X` |
| `from_X()` | `from_cli()` | Creates instance from type `X` |
| `build_X()` | `build_elements()` | Constructs `X` from components |
| `parse_X()` | `parse_resistor()` | Parses `X` from text/tokens |
| `X_to_Y()` | `token_to_element()` | Transforms `X` into `Y` |

### Types

| Pattern | Example | Purpose |
|---------|---------|---------|
| `XBuilder` | `SimulationBuilder` | Builder for complex construction |
| `XConfig` | `SolverConfig` | Configuration options |
| `XInput` | `SolverInput` | Input data structure |
| `XOutput` | `SolverOutput` | Output data structure |
| `XError` | `FrontendError` | Error type for module |

### General Naming

- **Types/Structs/Enums**: PascalCase (`VSourceBundle`, `SimulationCommand`)
- **Functions/Methods**: snake_case (`parse_value`, `get_or_create_node`)
- **Variables**: snake_case (`node_idx`, `var_map`)
- **Constants**: UPPER_SNAKE_CASE (`ABS_TOLERANCE`, `MAX_ITERATIONS`)
- **Lifetimes**: Single lowercase letter (`'a`, `'b`) or descriptive (`'ctx`, `'src`)

Use descriptive names that explain intent:
```rust
// Bad
let v = get_val(x);

// Good
let voltage = get_node_voltage(node_idx);
```

---

## Numeric Data Type
All floating point data must be of Type "Numeric" (in spot.rs) to be able to set f32/f64/f128 or even Rational


## Option and Result Handling

### Prefer `map_or` and `map_or_else`

Use `Option::map_or()` and `Option::map_or_else()` instead of `if let/else` for cleaner, more idiomatic code.

```rust
// ✅ Good: Idiomatic with map_or
let value = option.map_or(default, |x| x.transform());

// ✅ Good: Lazy default with map_or_else
let value = option.map_or_else(compute_default, |x| x.transform());

// ❌ Bad: Verbose if let/else
let value = if let Some(x) = option {
    x.transform()
} else {
    default
};
```

**Benefits:**
- More concise and readable
- Functional style
- Clearly expresses intent
- Reduces nesting

### Similarly for `Result`

Use `Result::map_or()` and `Result::unwrap_or_else()` for error handling:

```rust
// ✅ Good: Lazy error handling
let value = result.unwrap_or_else(|_| default_value());

// ❌ Bad: Eager evaluation
let value = result.unwrap_or(default_value());  // default_value() always called
```

---

## Clippy Lints

This project enforces specific Clippy nursery lints for code quality, performance, and correctness.

### ✅ **Enabled Lints**

#### 1. `clippy::use_self`

Use `Self` instead of repeating the type name inside its own `impl` block.

```rust
// ✅ Good: Uses Self
impl BackendError {
    fn from(err: E) -> Self {
        Self::PlotError(format!("{err:?}"))
    }
}

// ❌ Bad: Repeats type name
impl BackendError {
    fn from(err: E) -> Self {
        BackendError::PlotError(format!("{err:?}"))
    }
}
```

**Benefits**: DRY, refactoring-safe, more concise

---

#### 2. `clippy::option_if_let_else`

Use `Option::map_or()` and `Option::map_or_else()` instead of `if let/else`.

```rust
// ✅ Good: Idiomatic
let value = option.map_or(default, |x| x.transform());
let value = option.map_or_else(compute_default, |x| x.transform());

// ❌ Bad: Verbose
let value = if let Some(x) = option {
    x.transform()
} else {
    default
};
```

**Benefits**: More concise, functional style, reduces nesting

---

#### 3. `clippy::suboptimal_flops`

Use `mul_add()` for fused multiply-add operations for better performance and accuracy.

```rust
// ✅ Good: Fused multiply-add
let result = a.mul_add(b, c);  // Computes (a * b) + c
let contribution = coeff.mul_add(v, contribution);

// ❌ Bad: Separate operations
let result = (a * b) + c;
contribution += coeff * v;
```

**Benefits:** 
- Better numerical accuracy (one rounding error instead of two)
- Potentially 5-10% faster on FMA-capable CPUs
- More stable convergence in numerical algorithms

**See**: [FMA instruction](https://en.wikipedia.org/wiki/Fused_multiply-add)

---

#### 4. `clippy::derive_partial_eq_without_eq`

When deriving `PartialEq`, also derive `Eq` if the type satisfies the `Eq` properties.

```rust
// ✅ Good: Complete equality traits
#[derive(PartialEq, Eq)]
struct MyType {
    value: i32,
}

// ❌ Bad: Missing Eq
#[derive(PartialEq)]
struct MyType {
    value: i32,
}
```

**Benefits**: Correctness - provides complete equality semantics

---

#### 5. `clippy::too_many_arguments`

Functions should have at most 7 parameters. If more are needed, consider:
- Extracting parameters into a config struct
- Using the builder pattern
- Splitting into multiple functions

**Exception**: Variable creation utilities (`get_quad`, etc.) follow a consistent pattern and are allowed to exceed the limit.

```rust
// ✅ Good: Extracted into struct
fn process(config: &Config) { ... }

// ✅ Good: Builder pattern
Builder::new().field1(v1).field2(v2).build();
```

**Benefits**: Readability, maintainability, easier to test

---

#### 6. `clippy::unnecessary_lazy_evaluations`

Use `map_or_else` instead of `map_or` when the default value requires a function call.

```rust
// ✅ Good: Lazy evaluation
option.map_or_else(expensive_default, |x| x.transform());
result.unwrap_or_else(|_| default_value());

// ❌ Bad: Eager evaluation (function always called)
option.map_or(expensive_default(), |x| x.transform());
result.unwrap_or(default_value());  // default_value() always called
```

**Benefits**: Performance - avoids unnecessary computations

---

#### 7. `clippy::missing_const_for_fn` (Nursery) - **Disabled**

This lint is allowed in `Cargo.toml` and `src/lib.rs` because it is too noisy for
this codebase. Mark functions `const` when it is natural, but do not contort the
code for it:

```rust
// Good when it comes for free
pub const fn new(value: i32) -> Self {
    Self { value }
}
```

---

#### 8. `clippy::imprecise_flops` (Nursery)

Use `hypot()` for hypotenuse calculations for better numerical stability.

```rust
// ✅ Good: Numerically stable
let magnitude = real.hypot(imag);

// ❌ Bad: Potential overflow/underflow
let magnitude = (real.powi(2) + imag.powi(2)).sqrt();
```

**Benefits**: Better numerical stability, avoids overflow/underflow

---

### 🔧 **Clippy Configuration**

Run clippy with:
```bash
# Standard lints (treat warnings as errors)
cargo clippy --all-targets --all-features -- -D warnings

# Include nursery lints
cargo clippy --all-targets --all-features -- -D warnings -W clippy::nursery
```

---

## Code Organization

### Module Structure

```rust
// lib.rs - Public API
pub mod frontends;  // Input transformations
pub mod models;     // Circuit elements
pub mod solver;     // Matrix solving
pub mod backends;   // Output transformations
```

### Function Length

- **Maximum**: 50 lines
- **Target**: <30 lines
- **If longer**: Extract sub-transformations

```rust
// ❌ Bad: Too long
fn process_circuit(&mut self) -> Result<Output> {
    // 200 lines of parsing, building, solving...
}

// ✅ Good: Clear pipeline
fn process_circuit(&mut self) -> Result<Output> {
    let sim = self.build_simulation()?;
    let solution = self.solve(sim)?;
    let output = self.format_output(solution)?;
    Ok(output)
}
```

### Nesting Depth

Keep nesting to **maximum 3-4 levels**. Use early returns and guard clauses:

```rust
// Instead of deep nesting
if let Some(value) = opt {
    if let Some(inner) = value.inner {
        if inner.valid() {
            // do something
        }
    }
}

// Use early returns
let Some(value) = opt else { return; };
let Some(inner) = value.inner else { return; };
if !inner.valid() { return; }
// do something
```

### Borrow Checker Bracketing

Avoid artificial blocks for borrow checker. Extract to helper functions instead:

```rust
// ❌ Bad: Artificial block around a mutation
let source = match &mut self.elements[vsource1_idx] {
    Element::VSource(vs) => vs,
    _ => unreachable!(),
};
source.set_voltage(voltage);

// ✅ Good: Helper function, iterated functionally
let dc_results: Vec<_> = sweep_values
    .iter()
    .map(|&voltage| {
        set_vsource_voltage(&mut self.elements[vsource1_idx], voltage);
        self.find_op()
    })
    .collect::<Result<_, _>>()?;
```

---

## Error Handling

Use appropriate error types and provide actionable messages:

```rust
// Bad
.unwrap() // Panics with generic message

// Good
.ok_or_else(|| FrontendError::ComponentNotFound(ref.clone()))?

// Better: provide context
.map_err(|e| FrontendError::ParseError(format!("Failed to parse value '{}': {}", value, e)))?
```

Prefer `Result` over `panic!()` for recoverable errors.

### Use `unreachable!()` vs `todo!()` Appropriately

Choose the right macro for unreachable code paths:

- **`unreachable!()`** - For code paths that should never be reached logically
  ```rust
  match result {
      Sim::Op(items) => items,
      Sim::Dc(_) => unreachable!("init_sim tests only run OP commands"),
  }
  ```

- **`todo!()`** - Only during active development, never commit with `todo!()`

Always add a descriptive message explaining why the path is unreachable.

---

## Documentation Standards

### Module-level docs
Every module should have a brief description:
```rust
//! Voltage source implementations
//!
//! Supports DC, AC, transient (pulse, sine, step) sources.
//!
//! # Transformation Pipeline
//!
//! text
//! SPICE Token → VSourceBundle → MNA Matrix Entry
//! 
```

### Function docs
Public functions need docs explaining purpose, parameters, and return:
```rust
/// Parses a KiCad value string with unit suffixes.
///
/// # Arguments
/// * `value` - Value string (e.g., "10k", "100n", "2.2meg")
///
/// # Returns
/// * `Some(f64)` - Parsed value in base units
/// * `None` - Invalid format
///
/// # Examples
/// 
/// assert_eq!(parse_value("10k"), Some(10000.0));
/// 
```

### Examples
Include examples for non-trivial functions showing common use cases.

---

## Testing Guidelines

### Test Organization
- Unit tests: inline `#[cfg(test)] mod tests` or a sibling `tests.rs` / `tests/` module
- Integration tests: `src/<module>/tests/` and `src/tests/`
- Benchmark tests: `benches/` (feature-gated)

This keeps production code focused and makes tests easier to navigate.

### Test Naming
Use descriptive test names: `test_kicad_parse_global_labels`, not `test_gl`

### Test Quality
- Test one thing per test function
- Use descriptive assertion messages
- Include edge cases and error conditions
- Aim for >80% coverage on critical modules

### Mutation Coverage

Tests should assert exact behaviour, not merely execute code. For tests added
or strengthened to kill [`cargo-mutants`](https://mutants.rs/) survivors, add a
`**Mutation coverage**` section after the Given/When/Then block:

```rust
/// [VCCSBundle] Node indices preserve terminal order
///
/// **Given** a VCCS with positive=3, negative=5, ctrl+=7, ctrl-=9
/// **When** `node_indices()` is called
/// **Then** it returns `(Some(3), Some(5), Some(7), Some(9))`
///
/// **Mutation coverage**
/// - `src/models/controlled_sources/vccs.rs` — `VCCSBundle::node_indices`
///   (kills tuple-field substitutions; exact 4-tuple assertion)
#[test]
fn test_vccs_node_indices_preserves_terminal_order() {
    // ...
}
```

Rules:

- One bullet per targeted function.
- First backticked token is the source path, second is the `cargo-mutants`
  function name exactly as shown by `cargo mutants --list`.
- Do not use line numbers; they drift.
- Mention the mutation classes the test kills, for example
  “kills `/`→`*`, `/`→`%`, `+`→`-`”.
- Tests that are not kill tests do not need the section.

Check the convention with:

```bash
python3 scripts/mutants_report.py check-docs
```

The full workflow and ratchet allowlist are documented in
[`notes/missed-mutants.md`](missed-mutants.md).

### Test Each Transformation

```rust
#[test]
fn test_resistor_parsing() {
    // Test individual transformation
    let token = Token::new("R1 1 2 10k");
    let element = frontend.parse_resistor(token)?;
    assert_eq!(element.name(), "R1");
    assert_eq!(element.value(), 10000.0);
}

#[test]
fn test_simulation_build() {
    // Test stage transformation
    let elements = vec![/* ... */];
    let simulation = build_simulation(elements)?;
    assert_eq!(simulation.elements.len(), 5);
    assert_eq!(simulation.variables.len(), 4);
}
```

---

## Performance Considerations

### Avoid Unnecessary Allocations
```rust
// Bad
fn process(items: Vec<Item>) { ... }

// Good
fn process(items: &[Item]) { ... }
```

### Memory Allocation Policy (mandatory review item)

**Allocations happen in setup, NEVER in a hot loop.** Every buffer a
repeatedly-executed code path needs (Newton iteration, timestep, sweep
point, frequency point) must be allocated beforehand - in construction
(`new`), initialization (`try_init`) or an explicit workspace struct -
and reused via `clear()` (which keeps capacity) or in-place writes.

1. **Estimate the size beforehand** whenever possible: allocate the
   buffer with the expected capacity at setup (`Vec::with_capacity`,
   `vec![...; n]`).
2. **If the size genuinely cannot be known** (e.g. adaptive step counts,
   fill counts that depend on pivot choices), the vector is allowed to
   grow on first use and keep its capacity. This is acceptable but is a
   **review and benchmark item**: name the growth point in the PR and
   prove with the counting-allocator tests (`src/sim/tests/allocation.rs`)
   that warm loops allocate zero bytes.

Rationale from experience: per-element temporaries sized by the whole
system (`vec![0.0; vars.len()]` inside an element loop) silently turn
setup into O(n²) and dominated a 50k-element simulation with 2.7 s of
hidden allocation cost. Counting-allocator proofs are the regression
guard: `test_newton_loop_does_not_allocate` and the solver allocation
benchmarks pin the hot loops to zero.

```rust
// Bad: full-size temporary per element (O(n^2) setup)
elements.iter().for_each(|e| {
    let local = vec![0.0; vars.len()];
    write_guess(e, &mut local);
    acc.iter_mut().zip(local).for_each(|(a, l)| *a += l);
});

// Good: elements write directly into the pre-allocated accumulator
let mut acc = vec![0.0; vars.len()];
elements.iter().for_each(|e| write_guess(e, &mut acc));
```

### Use Iterators

```rust
// ✅ Good: Lazy evaluation
elements.iter().map(|e| e.to_triple()).collect()

// ❌ Bad: Intermediate collections
let mut triples = Vec::new();
for e in &elements {
    triples.push(e.to_triple());
}
```

### Use Appropriate Data Structures
- `HashMap` for O(1) lookups by key
- `Vec` for sequential access
- `BTreeMap` for ordered iteration

### Profile Before Optimizing
Use `cargo bench` and profiling tools to identify bottlenecks before optimizing.

---

## TODO and FIXME Comments

**Avoid using TODO/FIXME comments in production code.** Instead:

1. **For bugs**: Fix them immediately or create a GitHub issue
2. **For improvements**: Track in project backlog (e.g., `notes/todo.md`)
3. **For incomplete features**: Either complete them or remove the comment if the code works as-is

Inline TODOs create technical debt and clutter the codebase. If something needs attention, make it trackable and actionable.

**Exception — mutation-testing dead code:** when dead production code is found
while closing a mutation-testing gap, mark it with a `FIXME:` that says it is
dead and must be removed rather than tested. These markers are tracked in
[`notes/missed-mutants.md`](missed-mutants.md#known-cleanup-items) and must
be resolved in the corresponding phase.

### Known Bugs in Tests: Use `#[ignore]` with FIXME

When a test fails due to a **known implementation bug**, mark it as ignored with a clear explanation:

```rust
/// [Regression] VCVS gain simulation
///
/// **Given** a VCVS circuit (gain=2, Vin=5V)
/// **When** OP analysis runs
/// **Then** V(out) = 10V (gain × Vin)
#[test]
#[ignore = "known issue: singular matrix not reported cleanly by FaerSolver"]
fn test_faer_solver_singular_matrix() {
    // Test implementation
}
```

**Rules:**
- ✅ **DO** use `#[ignore = "FIXME: <clear description>"]` for known bugs
- ✅ **DO** explain what needs to be fixed
- ✅ **DO** keep the test in the codebase (it documents expected behavior)
- ❌ **DON'T** use bare `#[ignore]` without explanation
- ❌ **DON'T** delete failing tests (they document requirements)

**Benefits:**
- Tests serve as executable documentation of expected behavior
- Clear TODO markers for future fixes
- Mutation testing can proceed (ignores excluded from baseline)
- Easy to find all known bugs: `cargo test -- --ignored`

---

## Centralize Constants

Move magic numbers and configuration values to appropriate central locations:
- Solver thresholds → `src/spot.rs`
- Simulation limits → `src/spot.rs`
- Model-specific constants → respective model modules

---

## Versioning

Do not forget to bump the patch version before committing to master.

---

## Git Hygiene

### Commit Message Format

```
type: short description

Longer explanation (if needed)

- Change 1
- Change 2
- Change 3

Fixes: #123
```

### Types

- `feat`: New feature
- `fix`: Bug fix
- `refactor`: Code restructuring (no behavior change)
- `polish`: Style, typos, Clippy fixes
- `docs`: Documentation only
- `test`: Test additions/changes
- `perf`: Performance improvements

### Commit Message Examples

```
feat(kicad): add global labels support

fix(solver): relax tolerance in stability tests

docs: update style guide with naming conventions

refactor: main() uses transformation pipeline

Refactored main() to follow explicit transformation pipeline:

- Cli → Frontend: Frontend::from_cli()
- Frontend → Simulation: Frontend::into_simulation()
- Simulation → Results: Solver::run()
- Results → Output: Backend::output()

Benefits:
✅ Clear data flow
✅ Easier to test
✅ Better error handling
✅ Simpler to extend
```

### Worktree Management
- Use worktrees for parallel feature development
- Keep worktrees focused on single features
- Clean up worktrees after merging

---

## Anti-Patterns

### Ignore Tests without description why
```rust
// Bad: Why?
/// Main stability analysis test (ignored by default)
#[test]
#[ignore]
fn solver_stability_analysis_v2() { ... }

// Good: Clear description why?
#[test]
#[ignore = "RSparse has known overflow issues with singular matrices"]
fn rsparse_solver_singular_matrix() {
    test_singular_matrix::<RSparseSolver>().unwrap();
}
```

### ❌ Hidden State Changes

```rust
// Bad: What does this modify?
processor.process(&mut data);

// Good: Explicit transformation
let processed = processor.process(data);
```

### ❌ God Objects

```rust
// Bad: Does everything
struct Simulator {
    // 50 fields, all mutable
}

// Good: Single responsibility
struct Frontend { /* parsing */ }
struct Simulation { /* circuit data */ }
struct Solver { /* matrix solving */ }
```

### ❌ Magic Numbers

```rust
// Bad: What is 1e-12?
if value < 1e-12 { /* ... */ }

// Good: Named constant
const MIN_CONDUCTANCE: f64 = 1e-12;
if value < MIN_CONDUCTANCE { /* ... */ }
```

### ❌ Deep Nesting

```rust
// Bad: Hard to follow
for simulation in circuit.simulations {
    match simulation {
        SerdeSimulation::OP => {
            commands.push(SimulationCommand::Op);
        }
        SerdeSimulation::DC(dc) => {
            commands.push(SimulationCommand::Dc(
                Arc::from(dc.source()),
                dc.vstart(),
                dc.vstop(),
                dc.vstep(),
                None,
            ));
        }
        // ... more nested matches
    }
}

// Good: Flat and clear
let commands: Vec<SimulationCommand> = circuit.simulations
    .into_iter()
    .map(|simulation| simulation.into())
    .collect();
```

---

## Tools

### Required

```bash
# Format code
cargo fmt

# Lint code (standard lints)
cargo clippy --all-targets --all-features -- -D warnings

# Lint code (including nursery lints)
cargo clippy --all-targets --all-features -- -D warnings -W clippy::nursery

# Run tests
cargo test --lib

# Check documentation
cargo doc --no-deps
```

### Recommended

```bash
# Watch mode for development
cargo watch -x test -x clippy

# Coverage report
cargo tarpaulin --out Html

# Dependency audit
cargo audit
```



---

## Review Checklist

Before submitting code, verify:

- [ ] Code Checked (`cargo check --all-targets --all-features`) without warnings
- [ ] Follows transformation pipeline pattern
- [ ] All public functions documented
- [ ] All transformations tested
- [ ] No Clippy warnings (`cargo clippy -- -D warnings -D clippy::nursery`)
- [ ] Code formatted (`cargo fmt`)
- [ ] Commit message follows conventions
- [ ] No unnecessary allocations
- [ ] Error messages are contextual
- [ ] Module has `//!` documentation
- [ ] No FIXME/TODO/CHECK comments in production code
- [ ] Version bumped if applicable
- [ ] Nesting depth ≤ 4 levels
- [ ] Function length ≤ 50 lines

---

