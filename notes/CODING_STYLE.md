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

See [`TRANSFORMATION_PIPELINE.md`](./TRANSFORMATION_PIPELINE.md) for details.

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

### Variables

```rust
// ✅ Good: Descriptive names
let simulation = frontend.into_simulation()?;
let solver_results = solver.run(&simulation)?;

// ❌ Bad: Unclear abbreviations
let sim = f.sim()?;
let res = s.run(&sim)?;
```

---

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

**Benefits**: 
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

#### 6. `clippy::too_many_arguments`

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

// ⚠️ Allowed Exception: Consistent utility pattern
#[allow(clippy::too_many_arguments)]
pub fn get_quad(
    &mut self,
    name1: &str, name2: &str, name3: &str, name4: &str,
    unit: Unit,
    variables: &mut Vec<Variable>,
    var_map: &mut HashMap<Arc<str>, usize>,
) { ... }
```

**Benefits**: Readability, maintainability, easier to test

---

#### 7. `clippy::unnecessary_lazy_evaluations`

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

### 🔧 **Clippy Configuration**

The project uses a `clippy.toml` configuration file to enforce these lints:

```toml
# clippy.toml
warn-on-all-wildcard-imports = true
```

Run clippy with:
```bash
cargo clippy -- -W clippy::use_self \
              -W clippy::option_if_let_else \
              -W clippy::suboptimal_flops \
              -W clippy::derive_partial_eq_without_eq \
              -W clippy::unnecessary_lazy_evaluations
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

// frontends/mod.rs - Frontend trait
pub trait Frontend {
    fn into_simulation(self: Box<Self>) -> Result<Simulation>;
}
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

### Error Handling

```rust
// ✅ Good: Contextual errors
let elements = self.build_elements(tokens)
    .map_err(|e| FrontendError::ElementBuildFailed(e))?;

// ❌ Bad: Generic errors
let elements = self.build_elements(tokens)?;  // Where did this fail?
```

---

## Documentation

### Module-Level Docs

Every module must have `//!` documentation:

```rust
//! The Resistor Module
//!
//! This module handles resistor parsing, modeling, and simulation.
//!
//! # Transformation Pipeline
//!
//! ```text
//! SPICE Token → ResistorBundle → MNA Matrix Entry
//! ```
//!
//! # Example
//!
//! ```rust
//! let resistor = ResistorBundle::new("R1", node1, node2, 1000.0);
//! let triples = resistor.triples(x_vec);
//! ```
```

### Function Documentation

Public functions must document:
- What transformation occurs
- Input requirements
- Output guarantees
- Error conditions

```rust
/// Transforms SPICE tokens into circuit elements.
///
/// # Arguments
///
/// * `tokens` - Parsed tokens from SPICE netlist
///
/// # Returns
///
/// Vector of circuit elements (resistors, capacitors, etc.)
///
/// # Errors
///
/// Returns `FrontendError::ParseError` if token format is invalid.
fn build_elements(&self, tokens: Vec<Token>) -> Result<Vec<Element>>;
```

---

## Testing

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

### Test Coverage Target

- **Module level**: >80%
- **Transformation functions**: >90%
- **Error paths**: All tested

---

## Performance

### Avoid Unnecessary Allocations

```rust
// ✅ Good: Borrow when possible
fn process_elements(elements: &[Element]) -> Result<Vec<Triple>>;

// ❌ Bad: Unnecessary clone
fn process_elements(elements: Vec<Element>) -> Result<Vec<Triple>>;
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

---

## Anti-Patterns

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

---

## Git Commits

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

### Example

```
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

Test Results:
✅ All 441 tests passing

See: notes/TRANSFORMATION_PIPELINE.md
```

---

## Tools

### Required

```bash
# Format code
cargo fmt

# Lint code
cargo clippy -- -D warnings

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

Before merging:

- [ ] Follows transformation pipeline pattern
- [ ] All public functions documented
- [ ] All transformations tested
- [ ] No Clippy warnings
- [ ] Code formatted with `cargo fmt`
- [ ] Commit message follows format
- [ ] No unnecessary allocations
- [ ] Error messages are contextual
- [ ] Module has `//!` documentation

---

