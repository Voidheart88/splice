# Transformation Pipeline Architecture

## Overview

This codebase follows a **Transformation Pipeline** architecture where data flows through a series of well-defined stages, each responsible for a specific transformation. This pattern makes data flow explicit, reduces coupling, and improves testability.

## Core Principle

> **Every function should be a transformation: `Input → Output`**

Data enters at the top, gets transformed at each stage, and exits as results. Each stage is:
- **Explicit** - Clear what goes in and what comes out
- **Composable** - Stages can be combined
- **Testable** - Each stage can be tested in isolation
- **Replaceable** - Swap implementations without affecting other stages

---

## Pipeline Stages

```
CLI → Frontend → Simulation → Solver → Results → Backend → Output
 │       │           │           │          │          │
 │       │           │           │          │          └─→ File/Network/Plot
 │       │           │           │          └─→ Serialized data
 │       │           │           └─→ Numeric solution
 │       │           └─→ MNA matrices + commands
 │       └─→ Parsed schematic + commands
 └─→ User configuration
```

### Stage Responsibilities

| Stage | Input | Output | Responsibility |
|-------|-------|--------|----------------|
| **CLI** | Args | `Cli` | Parse command-line arguments |
| **Frontend** | File/Network | `Simulation` | Parse schematic + commands |
| **Simulation** | Elements + Commands | `SolverInput` | Build MNA matrices, setup circuit |
| **Solver** | Matrices | `Solution` | Solve linear/nonlinear systems |
| **Results** | Solution + Metadata | `OutputData` | Format results for backend |
| **Backend** | OutputData | File/Network | Write results to destination |

---

## Implementation Pattern

### Level 1: Top-Level Pipeline (main.rs)

```rust
fn main() -> Result<()> {
    // Stage 1: Parse CLI
    let cli = Cli::parse();
    initialize_logging(cli.verbose)?;

    // Stage 2: Create Frontend (File/Network → Parsed Circuit)
    let frontend = Frontend::from_cli(&cli)?;

    // Stage 3: Build Simulation (Parsed Circuit → MNA Setup)
    let mut simulation = frontend.into_simulation()?;

    // Stage 4: Run Solver (MNA Setup → Numeric Solution)
    let solver = Solver::from_cli(cli.solver);
    let results = solver.run(simulation)?;

    // Stage 5: Output Results (Numeric Solution → File/Network)
    let backend = Backend::from_cli(cli.backend)?;
    backend.output(results)?;

    Ok(())
}
```

### Level 2: Stage Implementation (Frontend Example)

```rust
trait Frontend {
    /// Transform file/network input into simulation structure
    fn into_simulation(self: Box<Self>) -> Result<Simulation>;
}

impl Frontend for SpiceFrontend {
    fn into_simulation(self: Box<Self>) -> Result<Simulation> {
        // Clear transformation pipeline:
        // File → Tokens → Elements → Variables → Simulation
        let tokens = self.parse_tokens()?;
        let elements = self.build_elements(tokens)?;
        let variables = self.assign_variables(&elements)?;
        
        Ok(Simulation {
            elements,
            variables,
            commands: self.parse_commands()?,
            options: self.parse_options()?,
        })
    }
}
```

### Level 3: Sub-Transformations (Element Building)

```rust
impl SpiceFrontend {
    /// Transform tokens into circuit elements
    fn build_elements(&self, tokens: Vec<Token>) -> Result<Vec<Element>> {
        tokens
            .into_iter()
            .map(|token| self.token_to_element(token))
            .collect()
    }

    /// Transform single token into element
    fn token_to_element(&self, token: Token) -> Result<Element> {
        match token.element_type() {
            "R" => self.parse_resistor(token),
            "C" => self.parse_capacitor(token),
            "L" => self.parse_inductor(token),
            // ... each transformation is explicit
        }
    }

    /// Transform resistor token into ResistorBundle
    fn parse_resistor(&self, token: Token) -> Result<Element> {
        let name = token.name();
        let (node_plus, node_minus) = token.nodes();
        let value = token.value()?;

        Ok(Element::Resistor(ResistorBundle::new(
            name, node_plus, node_minus, value,
        )))
    }
}
```

### Level 4: Leaf Transformations (Variable Assignment)

```rust
impl Simulation {
    /// Assign unique indices to all circuit variables
    fn assign_variables(elements: &[Element]) -> VariableMap {
        let mut var_map = VariableMap::new();
        let mut next_idx = 0;

        // Each element contributes its terminal variables
        for element in elements {
            for terminal in element.terminals() {
                var_map.get_or_create(terminal, &mut next_idx);
            }
        }

        var_map
    }
}

impl VariableMap {
    /// Transform node name into indexed variable
    fn get_or_create(&mut self, name: &str, next_idx: &mut usize) -> Variable {
        if let Some(var) = self.get(name) {
            var.clone()
        } else {
            let var = Variable::new(name.into(), Unit::Volt, *next_idx);
            self.insert(name.into(), var.clone());
            *next_idx += 1;
            var
        }
    }
}
```

---

## Benefits

### 1. **Explicit Data Flow**
```rust
// ❌ Before: Hidden transformations
let sim = frontend.simulation()?;

// ✅ After: Explicit transformation
let simulation = frontend.into_simulation()?;
```

### 2. **Easy Testing**
```rust
#[test]
fn test_resistor_parsing() {
    // Test individual transformation in isolation
    let token = Token::resistor("R1", "1", "2", "10k");
    let element = frontend.token_to_element(token)?;
    assert_eq!(element.name(), "R1");
}
```

### 3. **Replaceable Components**
```rust
// Swap solver without changing pipeline
let solver = match cli.solver {
    SolverType::Sparse => Box::new(RSparseSolver::new()),
    SolverType::Dense => Box::new(NalgebraSolver::new()),
};
let results = solver.run(simulation)?;
```

### 4. **Clear Error Boundaries**
```rust
// Each stage has clear error handling
let frontend = Frontend::from_cli(&cli)
    .map_err(|e| FrontendError::ParseFailed(e))?;

let simulation = frontend.into_simulation()
    .map_err(|e| SimulationError::BuildFailed(e))?;

let results = solver.run(simulation)
    .map_err(|e| SolverError::ConvergenceFailed(e))?;
```

---

## Naming Conventions

### Transformation Methods

| Pattern | Example | Meaning |
|---------|---------|---------|
| `into_X()` | `into_simulation()` | Consumes self, transforms to X |
| `from_X()` | `from_cli()` | Creates from X |
| `build_X()` | `build_elements()` | Constructs X from parts |
| `parse_X()` | `parse_resistor()` | Parses X from input |
| `X_to_Y()` | `token_to_element()` | Transforms X to Y |

### Types

| Pattern | Example | Meaning |
|---------|---------|---------|
| `XBuilder` | `SimulationBuilder` | Builder for complex X |
| `XConfig` | `SolverConfig` | Configuration for X |
| `XInput` | `SolverInput` | Input data for X |
| `XOutput` | `SolverOutput` | Output data from X |

---

## Anti-Patterns to Avoid

### ❌ Hidden Transformations
```rust
// Bad: What does this actually do?
let result = process(data)?;

// Good: Explicit transformation
let simulation = frontend.into_simulation()?;
```

### ❌ God Functions
```rust
// Bad: Does too much
fn simulate(&mut self) -> Result<Output> {
    // 200 lines of parsing, building, solving, output...
}

// Good: Clear pipeline
fn simulate(&mut self) -> Result<Output> {
    let sim = self.build_simulation()?;
    let solution = self.solve(sim)?;
    let output = self.format_output(solution)?;
    Ok(output)
}
```

### ❌ Mutable State Across Stages
```rust
// Bad: State leaks between stages
let mut data = parse();
process(&mut data);  // What changed?
solve(&mut data);    // What changed?
output(&mut data);   // What changed?

// Good: Explicit transformations
let parsed = parse();
let processed = process(parsed);
let solved = solve(processed);
output(solved);
```

---

## Implementation Checklist

### Phase 1: Top-Level Pipeline ✅
- [x] Refactor `main()` into clear stages
- [x] Extract frontend creation to `Frontend::from_cli()`
- [x] Extract solver selection to `Solver::from_cli()`
- [x] Extract backend creation to `Backend::from_cli()`

### Phase 2: Frontend Pipeline
- [ ] Implement `Frontend::into_simulation()` for all frontends
- [ ] Extract sub-transformations (parse → elements → variables)
- [ ] Make each sub-transformation testable

### Phase 3: Simulation Pipeline
- [ ] Extract MNA matrix building to explicit method
- [ ] Move coupled inductor setup into simulation build
- [ ] Move autotune into simulation build (optional)

### Phase 4: Solver Pipeline
- [ ] Create `SolverInput` struct (matrices + commands)
- [ ] Create `SolverOutput` struct (solution + metadata)
- [ ] Implement `Solver::run(SolverInput) -> SolverOutput`

### Phase 5: Backend Pipeline
- [ ] Create `OutputData` struct (formatted results)
- [ ] Implement `Backend::output(OutputData)` for all backends
- [ ] Make each backend testable with mock data

### Phase 6: Leaf Transformations
- [ ] Document all `parse_*()` methods
- [ ] Ensure all transformations are explicit
- [ ] Add tests for each transformation level

---

## Example: Complete Transformation Chain

```rust
// User runs: splice circuit.kicad_sch --solver rsparse --backend csv

// Level 1: main()
let cli = Cli::parse();                          // Args → Cli
let frontend = Frontend::from_cli(&cli)?;        // Cli → Frontend
let sim = frontend.into_simulation()?;           // Frontend → Simulation
let solver = Solver::from_cli(cli.solver)?;      // Cli → Solver
let results = solver.run(sim)?;                  // Simulation → Results
let backend = Backend::from_cli(cli.backend)?;   // Cli → Backend
backend.output(results)?;                        // Results → File

// Level 2: Frontend::into_simulation()
let tokens = self.parse_file()?;                 // File → Tokens
let elements = self.build_elements(tokens)?;     // Tokens → Elements
let variables = self.assign_variables(elements)?;// Elements → Variables
let commands = self.parse_commands()?;           // Tokens → Commands
Ok(Simulation { elements, variables, commands }) // → Simulation

// Level 3: build_elements()
tokens.iter()
    .map(|t| self.token_to_element(t))           // Token → Element
    .collect()

// Level 4: token_to_element()
match token.type {
    "R" => self.parse_resistor(token),            // Token → Resistor
    "C" => self.parse_capacitor(token),           // Token → Capacitor
    // ...
}

// Level 5: parse_resistor()
let name = token.name();                         // Token → String
let nodes = token.nodes();                       // Token → (String, String)
let value = token.value()?;                      // Token → Numeric
Ok(Element::Resistor(ResistorBundle::new(...)))  // → Element
```

---

## Metrics

Track transformation clarity:

| Metric | Target | Current |
|--------|--------|---------|
| Max function length | <50 lines | TBD |
| Transformation stages | Explicit | Partial |
| Test coverage per stage | >80% | TBD |
| Mutable state boundaries | Clear | TBD |

---

## Related Patterns

- **Pipeline Pattern**: Data flows through stages
- **Builder Pattern**: Complex object construction
- **Strategy Pattern**: Interchangeable algorithms (solvers, backends)
- **Trait Objects**: Dynamic dispatch for frontends/backends
- **Type State**: Compile-time pipeline validation (future)

---

## Future Enhancements

1. **Type-State Pipeline**: Compile-time validation of stage order
2. **Streaming Pipeline**: Process large circuits without loading all in memory
3. **Parallel Pipeline**: Run independent transformations concurrently
4. **Pipeline Visualization**: Generate data flow diagrams from code
5. **Hot-Swap Stages**: Replace stages at runtime (for network mode)
