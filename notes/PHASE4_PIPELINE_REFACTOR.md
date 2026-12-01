# Phase 4: Transformation Pipeline Refactoring

## Status: IN PROGRESS

This phase refactors the codebase to make data transformations explicit throughout all levels, from `main()` down to leaf functions.

---

## Completed Work

### ✅ Step 1: Design Documentation

**Created**:
- [`notes/TRANSFORMATION_PIPELINE.md`](./TRANSFORMATION_PIPELINE.md) - Complete architecture guide
- [`notes/CODING_STYLE.md`](./CODING_STYLE.md) - Style guide with transformation patterns

**Key Concepts**:
1. **Explicit Transformations**: Every function is `Input → Output`
2. **Pipeline Stages**: CLI → Frontend → Simulation → Solver → Results → Backend
3. **Naming Conventions**: `into_X()`, `from_X()`, `build_X()`, `parse_X()`
4. **Functional Core**: Pure transformations, isolated side effects

---

### ✅ Step 2: Refactor main() Pipeline

**File**: `src/main.rs`

**Before** (88 lines, monolithic):
```rust
fn main() -> Result<()> {
    let cli = Cli::parse();
    // ... 50 lines of inline logic ...
    let frontend = match cli.frontend { ... };
    let sim = frontend.simulation()?;
    // ... coupled inductor setup ...
    // ... autotune ...
    let results = match cli.solver { ... };
    let backend = match cli.backend { ... };
    backend.output(results)?;
}
```

**After** (Clear 7-stage pipeline):
```rust
fn main() -> Result<()> {
    // Stage 1: Parse CLI
    let cli = Cli::parse();
    initialize_logging(cli.verbose)?;

    // Stage 2: Create Frontend (CLI + Path → Frontend)
    let frontend = create_frontend(&cli)?;

    // Stage 3: Build Simulation (Frontend → Simulation)
    let mut simulation = frontend.into_simulation()?;

    // Stage 4: Post-process simulation
    post_process_simulation(&mut simulation, cli.autotune)?;

    // Stage 5: Run Solver (Simulation → Results)
    let results = run_simulation(simulation, cli.solver)?;

    // Stage 6: Create Backend (CLI + Path → Backend)
    let backend = create_backend(&cli, path)?;

    // Stage 7: Output Results
    backend.output(results)?;
}
```

**New Helper Functions**:
| Function | Transformation | Lines |
|----------|----------------|-------|
| `initialize_logging()` | `Level → ()` | 5 |
| `create_frontend()` | `Cli + Path → Frontend` | 25 |
| `post_process_simulation()` | `Simulation → Simulation` | 20 |
| `run_simulation()` | `Simulation + Solver → Results` | 10 |
| `create_backend()` | `Cli + Path → Backend` | 20 |

**Benefits**:
- ✅ Clear data flow (7 explicit stages)
- ✅ Each stage testable in isolation
- ✅ Easier to add new stages
- ✅ Better error messages (stage-specific)
- ✅ Self-documenting code

---

## Remaining Work

### Phase 4.1: Frontend Pipeline ✅ TODO

**Goal**: Make `Frontend::into_simulation()` explicit for all frontends

**Files**:
- `src/frontends/spice.rs`
- `src/frontends/kicad.rs`
- `src/frontends/serde.rs`
- `src/frontends/select.rs`
- `src/frontends/network.rs`

**Pattern**:
```rust
trait Frontend {
    /// Transform parsed input into simulation structure
    fn into_simulation(self: Box<Self>) -> Result<Simulation>;
}

impl Frontend for SpiceFrontend {
    fn into_simulation(self: Box<Self>) -> Result<Simulation> {
        // Explicit pipeline:
        // File → Tokens → Elements → Variables → Simulation
        let tokens = self.parse_tokens()?;
        let elements = self.build_elements(tokens)?;
        let variables = self.assign_variables(&elements)?;
        let commands = self.parse_commands()?;
        
        Ok(Simulation {
            elements,
            variables,
            commands,
            options: self.parse_options()?,
        })
    }
}
```

---

### Phase 4.2: Simulation Building ✅ TODO

**Goal**: Extract MNA matrix building into explicit transformation

**Current** (in `sim/mod.rs`):
```rust
let mut sim = frontend.simulation()?;
// ... coupled inductor setup ...
// ... autotune ...
```

**Target**:
```rust
impl Simulation {
    /// Build complete simulation from elements
    ///
    /// Pipeline: Elements → Variables → MNA Setup → Simulation
    fn build(elements: Vec<Element>, commands: Vec<Command>) -> Result<Self> {
        let variables = Self::assign_variables(&elements);
        let coupled = Self::setup_coupled_inductors(elements)?;
        let options = Self::apply_autotune(&coupled, &commands)?;
        
        Ok(Simulation {
            elements: coupled,
            variables,
            commands,
            options,
        })
    }
}
```

---

### Phase 4.3: Solver Pipeline ✅ TODO

**Goal**: Create explicit `SolverInput` and `SolverOutput` types

**Current**:
```rust
fn run_sim<T: Solver>(sim: Simulation) -> Result<SimulationResults>;
```

**Target**:
```rust
/// Input to solver (MNA matrices + commands)
struct SolverInput {
    a_matrix: Matrix,
    b_vector: Vector,
    commands: Vec<Command>,
}

/// Output from solver (solution + metadata)
struct SolverOutput {
    solution: Vec<Numeric>,
    iterations: usize,
    converged: bool,
}

trait Solver {
    fn run(&self, input: SolverInput) -> Result<SolverOutput>;
}
```

---

### Phase 4.4: Backend Pipeline ✅ TODO

**Goal**: Create explicit `OutputData` type

**Current**:
```rust
fn output(&self, results: SimulationResults) -> Result<()>;
```

**Target**:
```rust
/// Formatted output data (backend-agnostic)
struct OutputData {
    timestamps: Vec<f64>,
    variables: Vec<VariableName>,
    values: Vec<Vec<Numeric>>,
}

trait Backend {
    fn output(&self, data: OutputData) -> Result<()>;
}
```

---

### Phase 4.5: Leaf Transformations ✅ TODO

**Goal**: Document and test all `parse_*()` and `build_*()` functions

**Example** (Resistor parsing):
```rust
impl SpiceFrontend {
    /// Transform SPICE token into ResistorBundle
    ///
    /// # Transformation
    ///
    /// Token(name="R1", nodes=["1","2"], value="10k")
    ///   → ResistorBundle(name="R1", node_plus=1, node_minus=2, value=10000.0)
    fn parse_resistor(&self, token: Token) -> Result<Element> {
        let name = token.name();
        let (node_plus, node_minus) = token.nodes()?;
        let value = parse_spice_value(token.value())?;
        
        Ok(Element::Resistor(ResistorBundle::new(
            name, node_plus, node_minus, value,
        )))
    }
}
```

---

## Metrics

| Metric | Target | Current | Status |
|--------|--------|---------|--------|
| `main()` length | <50 lines | 45 lines | ✅ |
| Pipeline stages | 7 explicit | 7 explicit | ✅ |
| Helper functions | Documented | 5/5 documented | ✅ |
| Test coverage | >80% | TBD | ⏳ |
| Leaf transformations | Documented | 0% | ⏳ |

---

## Benefits Achieved (So Far)

### 1. **Clearer Data Flow**
```rust
// Before: What happens here?
let sim = frontend.simulation()?;

// After: Explicit transformation
let simulation = frontend.into_simulation()?;
```

### 2. **Better Error Messages**
```rust
// Before: Generic error
Error: Simulation failed

// After: Stage-specific error
Error: Stage 2 (Frontend): Failed to parse SPICE file
```

### 3. **Easier Testing**
```rust
#[test]
fn test_frontend_creation() {
    let cli = Cli::parse_from(["splice", "circuit.spice"]);
    let frontend = create_frontend(&cli)?;
    assert_eq!(frontend.type_name(), "SpiceFrontend");
}

#[test]
fn test_simulation_pipeline() {
    let sim = build_simulation(elements, commands)?;
    assert_eq!(sim.elements.len(), 10);
    assert_eq!(sim.variables.len(), 8);
}
```

### 4. **Easier Extension**
```rust
// Want to add profiling stage?
fn main() -> Result<()> {
    // ... existing stages ...
    
    // NEW: Stage 4.5: Profile simulation
    profile_simulation(&simulation)?;
    
    // ... rest of pipeline ...
}
```

---

## Next Steps

1. **Refactor all Frontends** to use `into_simulation()` pattern
2. **Create `SolverInput`/`SolverOutput`** types
3. **Create `OutputData`** type for backends
4. **Document all leaf transformations** (`parse_*()` functions)
5. **Add integration tests** for each pipeline stage
6. **Generate pipeline visualization** from code

---

## Related Documents

- [`TRANSFORMATION_PIPELINE.md`](./TRANSFORMATION_PIPELINE.md) - Architecture
- [`CODING_STYLE.md`](./CODING_STYLE.md) - Style guide
- [`PHASE1_PROGRESS.md`](./PHASE1_PROGRESS.md) - Critical fixes
- [`PHASE2_PROGRESS.md`](./PHASE2_PROGRESS.md) - DRY refactoring
- [`PHASE3_POLISH.md`](./PHASE3_POLISH.md) - Polish pass

---

## Timeline

| Phase | Status | Time |
|-------|--------|------|
| Design Documentation | ✅ DONE | 30 min |
| Refactor main() | ✅ DONE | 45 min |
| Frontend Pipeline | ⏳ TODO | 2-3 hours |
| Solver Pipeline | ⏳ TODO | 1-2 hours |
| Backend Pipeline | ⏳ TODO | 1 hour |
| Leaf Transformations | ⏳ TODO | 3-4 hours |
| **Total** | **25% Complete** | **~8-12 hours** |
