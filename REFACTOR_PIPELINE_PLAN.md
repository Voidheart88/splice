# Pure Data-Transformation Pipeline Refactoring Plan

## Vision & Core Principles

Refactor Splice from `main.rs` down to the tiniest leaf into a **pure, immutable data-transformation pipeline** where:
1. **Every stage is an explicit type transformation** via `From` / `Into` / `TryFrom` / `TryInto`.
2. **Zero `mut` in business logic** (functional core): no `&mut self`, no `let mut` accumulators, no in-place mutation.
3. **Side effects isolated to the imperative shell** (`main.rs` I/O boundaries: reading CLI/files/sockets, writing files/stdout/sockets).

Target pipeline:

```text
Cli
  ─(TryInto)─▶ FrontendInput
  ─(TryInto)─▶ Simulation
  ─(Into)────▶ PreparedSimulation
  ─(TryInto)─▶ SolverInput
  ─(TryInto)─▶ SimulationResults
  ─(Into)────▶ OutputData
  ─(TryInto)─▶ BackendEffect (IO at shell)
```

---

## Top-Down Refactoring Phases (From `main.rs` to Leaves)

### Phase 1: `main.rs` & CLI Shell
- **Goal**: `main()` becomes a thin imperative shell chaining `.try_into()` / `.into()`.
- **Actions**:
  - Replace `run_sim`, `run_solver_pipeline`, `run_sim_pipeline`, `create_backend` with `TryFrom<Cli>` / `TryFrom<SolverInput>` / `TryFrom<SimulationResults>` implementations.
  - Move `network_loop`, `handle_network_connection`, and `convert_serde_circuit_to_simulation` out of `main.rs` into `frontends/network.rs` and `frontends/serde.rs` (`TryFrom<SerdeCircuit> for Simulation`).
  - Eliminate `mut` in `main.rs` (e.g., `let mut outputs = ...; outputs.pop()` → `into_iter().next()`).

### Phase 2: Frontends (`src/frontends/`)
- **Goal**: Parsers transform raw input (`&str` / `PathBuf` / `SerdeCircuit`) into `Simulation` without `&mut variables` / `&mut elements` / `&mut var_map` threading.
- **Actions**:
  - Implement `TryFrom<RawNetlist>` / `TryFrom<KicadSchematic>` / `TryFrom<SerdeCircuit>` for `Simulation`.
  - Replace `element.process(&mut variables, &mut elements, &mut var_map)` with pure fold/scan or `From` builders that return `(Vec<Variable>, Vec<Element>, VarMap)` by value.
  - Remove `mut` in `spice.rs`, `kicad.rs`, `serde.rs`, `network.rs`, `frontend_utils.rs`, and `spice_parser_helpers.rs`.

### Phase 3: Simulation Preparation & Orchestration (`src/sim/`)
- **Goal**: Eliminate `Simulator<SO>`'s `&mut self` methods (`run(&mut self)`, `find_op(&mut self)`, `update_capacitor_voltages(&mut self)`, `update_inductor_currents(&mut self)`).
- **Actions**:
  - `Simulation` ─(`Into<PreparedSimulation>`)─▶ applies coupled inductors & autotune purely, returning a new `PreparedSimulation` instead of mutating `Simulation` in place.
  - Replace `Simulator<SO>` stateful mutation with immutable `SimState` transitions:
    - `(SimState, Command) ─(TryInto)─▶ SimulationResult`
    - `op.rs`: `OpState ─(TryInto)─▶ OpResult`
    - `dc.rs`: `(0..=steps).map(...)` returning new `VSource` / state per step without mutating `self.elements`.
    - `ac.rs`: `freqs.into_iter().map(...)` with immutable matrix assembly.
    - `tran.rs`: `Iterator` / `try_fold` over time steps, threading immutable `(t, dt, x_prev, element_states)` instead of mutating `elements` and `solver` in place.
  - `newton_armijo.rs`: Pure `step()` / `try_fold` over iterations; no `mut x`, no `mut alpha`, no `mut difficulty_count`.

### Phase 4: Solver Layer (`src/solver/`)
- **Goal**: Pure matrix construction & solving without `solver.reset()`, `solver.insert_a(&mut self)`, `solver.insert_b(&mut self)`.
- **Actions**:
  - Introduce `LinearSystem { a_triplets, b_vec }` (or `ComplexLinearSystem`) built purely from `Element`s via `From` / `Iterator::collect()`.
  - `Solver::solve(&self, system: &LinearSystem) -> Result<Vec<Numeric>, SolverError>` (immutable `&self` or stateless `TryFrom<LinearSystem> for Solution`).
  - Refactor `FaerSolver`, `FaerSparseSolver`, `NalgebraSolver`, `RSparseSolver` to take `&LinearSystem` rather than mutating internal matrix buffers.

### Phase 5: Models & Integration (`src/models/`, `src/sim/integration/`)
- **Goal**: Pure element stamping and immutable integration history.
- **Actions**:
  - `Element::stamp(&self, state: &SimState) -> Triplets` (pure, no `&mut self`).
  - Capacitor/Inductor/BDF history: replace `push_capacitor_history(&mut self, v)` and `update_previous_voltage(&mut self, v)` with persistent/immutable state (`fn with_history(&self, v: Numeric) -> Self`).
  - Replace `mut contribution = NUMERIC_ZERO; for ...` in `bdf.rs` with `.iter().enumerate().fold(NUMERIC_ZERO, ...)`.

### Phase 6: Backends (`src/backends/`)
- **Goal**: Pure formatting/serialization separated from I/O.
- **Actions**:
  - `SimulationResults ─(Into)─▶ OutputData` (already close in `backends/pipeline.rs`).
  - `OutputData ─(TryInto)─▶ CsvString` / `RawBytes` / `NetworkResponse` / `PlotSpec` (pure).
  - Isolate `TcpStream` / `File` writes to the outer shell.

### Phase 7: Verification & Enforcement
- **Goal**: Guarantee zero `mut` in `src/` (outside `main.rs` I/O shell and FFI/solver internals if any).
- **Actions**:
  - Add a CI/lint check (e.g., `rg "\bmut\b" src/`) to track remaining `mut` occurrences down to zero.
  - Ensure `cargo test` (lib + integration + doc) and `cargo clippy` pass with zero warnings at every phase.
