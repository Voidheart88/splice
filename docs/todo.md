# ToDos

**Last Updated:** 2026-12-18
**Status:** v0.7.0 released (MCP server + model typestate); the open backlog is below

## ✅ Code Organisation: DONE (2026-12-03)

- [x] Make the data flow better visible in code
- [x] Front-end produces data transformed via `From<frontend_data>` implementations
- [x] Applied to network loops (`src/frontends/network.rs`, `src/backends/network.rs`)
- [x] Applied to all levels of processing
- [x] Documented in the coding guidelines

**Evidence:**
- 23 `impl From<` and 17 `impl TryFrom<>` implementations across the codebase
- Explicit transformation pipelines documented:
  - Frontend: `Input → Tokens → Elements → Variables → Simulation`
  - Backend: `Results → OutputData → Format → File/Network`
  - Solver: `Simulation → Input → [run] → Output → Results`

**Coding Guidelines (Data Flow Pattern):**
```rust
// Use From/Into traits for explicit data transformations
impl From<SourceData> for TargetData {
    fn from(source: SourceData) -> Self {
        // Explicit transformation logic
    }
}

// Pipeline pattern: Input → Transform → Transform → Output
// Each stage consumes previous stage's output
```

## ⚠️ Documentation

- [x] Module descriptions - DONE (`src/sim/mod.rs`, `src/models/mod.rs` included)
- [x] Integration method comparison guide - DONE (`docs/notes/integration.md`)

## ⚠️ Refactor

- [x] Check if every f64 in the codebase is of `Numeric` type - DONE (no stray f64 literals in `src/`)
- [x] Refactor the codebase to a data-transformation pattern - DONE (`From`/`TryFrom` pipeline in place)
- [x] Model capability typestate - DONE (v0.7.0): `ModelKind` resolved per circuit, assembly routed per analysis; design and benchmarks in `docs/notes/archive/model-typestate.md`

## 🔭 Future: Multiple Domains

Today the simulator has the **electrical domain** (nodes carry voltages and
branch currents) and a **control domain** (inputs/outputs of the
gain/integrator/summer blocks). More domains are planned - e.g. a
**thermal** domain where junction temperature would be a solved variable
coupling into the device models (electro-thermal simulation).

Until then, the junction temperature is a property of the model /
simulation, not a runtime domain variable: `.options temp` sets the
circuit temperature globally, `TNOM` is a per-model parameter, and the
device bundles store their temperature-scaled parameters (`IS`, `VJ`,
`CJO`, ...). When a thermal domain lands, temperature becomes an input
provided at evaluation time (the current threading through
`get_nonlinear_stamps` already has that shape).

## 🎯 ngspice Compatibility - Completed Items

### ✅ Default RSHUNT/GMIN values
- Changed to ngspice-compatible defaults: RSHUNT=1e15Ω (disabled), GMIN=1e-12S
- CLI `--ngspice-compat` flag enables this behavior

### ✅ Core analyses
- `.op`, `.dc`, `.ac`, `.tran`

### ✅ Passive elements
- R, L, C, K (coupled inductors)

### ✅ Semiconductors
- D, Q, M (diode, BJT, MOSFET)

### ✅ Independent sources
- V, I (DC, AC, SIN, STEP/PULSE)

### ✅ Controlled sources
- E, G, F, H (VCVS, VCCS, CCCS, CCVS)

### ✅ `.model` command - parsing implemented (manual text parsing)
- `.model` directive parsing without modifying pest grammar
- `ModelType` enum: `Diode`, `BJT`, `MOSFET`
- `ModelParams` struct: stores IS, N, and optional extra params
- `SpiceState.models: HashMap<String, ModelParams>` stores parsed models
- `DiodeBundle` has `model_name: Option<Arc<str>>` field
- `DiodeBundle::resolve_model(model_registry)` resolves model params once during setup (NOT in `triples()`)
- **Key design:** `triples()` remains pure - uses `self.value.is` and `self.value.n` directly
- **Backward compatible:** If no `.model` directive, default IS=1e-14, N=1.0 used as before
- **Code compiles** successfully

### ✅ `.subckt` support - IMPLEMENTED (manual text parsing)
- `.subckt` / `.ends` directive parsing without modifying pest grammar
- Avoids breaking the `Rule` type used throughout the codebase
- `SubCircuit` and `SubCircuitElement` structs added to `src/frontends/spice.rs`
- `process_subckt()` function parses directive text manually
- `X` instance parsing (e.g., `X1 0 1 INV`) supported
- Regular element parsing within subcircuits (R, Q, L, C, D, M supported)
- Node mapping: external nodes 1-based, node 0 = ground maps to global ground
- **Code compiles** successfully

## 📋 clippy Check Status

- [x] Clippy clean across all targets - DONE: `just check` runs
  `cargo clippy --all-targets --all-features -- -D warnings -D clippy::nursery`
  green; the old test-file and benchmark updates are completed.

## ✅ Completion Summary

- [x] `.subckt` / `.model` directives, ngspice-compatible RSHUNT/GMIN defaults
  and the core analyses - DONE; details in `changelog.md`.

## 📋 Next Steps

1. **Parameter sweeps (`.step`)** - commonly used ngspice feature
2. **`.tran` UIC (Use Initial Conditions)** - support `uic` on `.tran` to skip the DC OP solve and start from explicit initial conditions (`.ic` / element `ic=` values); unspecified states default to 0. Default (no `uic`) should keep OP-start behavior (now initialized from OP in `src/sim/tran.rs`).
3. **ngspice expression evaluation** - evaluate `{...}` expressions in `.param` and element values instead of only substituting simple parameters. The ngspice input module (`src/frontends/ngspice.rs`) currently substitutes `{name}`/`${name}` and rejects everything else (e.g. `{1/sqrt(2)}`, `{rv*2}`). Scope: arithmetic operators, parentheses, common math functions (`sqrt`, `sin`, `exp`, `log`, ...), parameter references and SI suffixes; ngspice also supports vectors in control blocks (`.let`, `$&` history references) - decide whether that is in scope. Requires a small expression evaluator (or a dependency) plus tests for precedence, functions and error cases.

---

## 🔌 MCP (Model Context Protocol) Integration

**Status:** `splice mcp` server landed in v0.7.0 (stdio JSON-RPC, `src/mcp/`); distribution and integration examples open | **Priority:** High

### Background
MCP servers for circuit simulation already exist and are production-ready:
- **mcp-ltspice-qucs**: 141 tools for LTspice/ngspice/Qucs-S (RF filter design, EMC, Monte Carlo)
- **breadboardhub/circuits**: 14 tools for web-based circuit simulation (free tier available)
- Multiple LTspice-specific MCP servers for schematic editing and simulation

### Unique Value Proposition for Splice
| Feature | LTspice MCP | breadboardhub | **Splice MCP** |
|---------|-------------|---------------|----------------|
| Analytical Validation | ❌ | ❌ | ✅ (bench_prelude) |
| Multi-Solver Comparison | ❌ | ❌ | ✅ (Faer/Nalgebra/Rsparse) |
| Integration Method Study | ❌ | ❌ | ✅ (BE/FE/Trapezoidal/BDF) |
| Numerical Error Metrics | ❌ | ❌ | ✅ (SSE computation) |
| Rust Safety | ❌ (Python) | ❌ (JS) | ✅ |
| Modern Solvers | ❌ | ❌ | ✅ (sparse, parallel) |

**Splice's niche**: Academic/research tool for numerical accuracy validation and solver benchmarking

### Implementation Options

#### Option 1: Splice as MCP Server (Recommended)
```rust
// New crate: splice-mcp-server
#[tool]
async fn simulate_circuit(&self, netlist: String, analysis: AnalysisType) -> SimulationResult

#[tool]
async fn compare_with_analytical(&self, circuit: String, topology: CircuitTopology) -> ErrorReport

#[tool]
async fn benchmark_solver(&self, circuit: String, solvers: Vec<SolverType>) -> PerformanceReport
```

#### Option 2: Splice as MCP Client
- Connect to existing servers (mcp-ltspice, breadboardhub)
- Validate Splice results against LTspice/ngspice
- Generate comparison reports

#### Option 3: Hybrid Approach
- Splice provides accuracy benchmarking tools
- Consumes LTspice/Qucs-S for cross-validation
- AI assistants can iterate designs across multiple simulators

### Tasks

#### Phase 1: MCP Client - SCRAPPED (2026-12-18)
Splice is a standalone client for the local host; network use is served via
`splice serve`. Splice does not consume other MCP servers.

#### Phase 2: MCP Server - DONE (v0.7.0)
- [x] MCP server as the `splice mcp` subcommand (stdio JSON-RPC, hand-rolled,
      no async runtime) - `src/mcp/`
- [x] Expose the simulation session as tools:
  - [x] `load_circuit(netlist)` - clear state and load an inline netlist
  - [x] `run_simulation(solver?)` - run every analysis of the deck
  - [x] `get_results(analysis, column, offset?, limit?)` - CSV slice of one column
  - [x] `get_plot(analysis, columns?)` - PNG image block for vision models
  - [x] `get_state()` - full session state

#### Phase 3: Distribution - SCRAPPED (2026-12-18)
MCP is a feature of the tool (`splice mcp`), not a distribution path. No
registry listing, demo workflow, integration guide or client configuration
examples are planned; the README documents the subcommand and a client
configuration.

### Dependencies
- Hand-rolled JSON-RPC over stdio (no MCP SDK, no async runtime)
- Existing Splice infrastructure:
  - `bench_prelude.rs` (analytical solutions)
  - `benches/error.rs` (SSE computation)
  - `src/tests/e2e/netlists/` (benchmark circuits)

### References
- **mcp-ltspice-qucs**: `github.com/RFingAdam/mcp-ltspice-qucs`
- **breadboardhub MCP**: `breadboardhub.com/mcp`
- **MCP Specification**: `modelcontextprotocol.io/specification`
- **MCP Registry**: `registry.modelcontextprotocol.io`

---

## 🎯 Model Feature Parity with ngspice

**Status:** Analysis completed 2026-12-09 | **Priority:** Critical | **Effort:** 6-9 weeks  
**Documentation:** `docs/notes/model-feature-gap.md`

### Background
Splice currently implements **basic models** with 2-4 parameters each, while ngspice supports **20-40+ parameters** per device type. This gap prevents:
- Accurate simulation of real-world components
- Compatibility with vendor model libraries (1N4148, BC546, 2N7000, etc.)
- Meaningful comparison with ngspice results

**Current Coverage:**
- **Diode:** 3/15 parameters (20%) - IS, N, RS (optional)
- **BJT:** 4/30 parameters (13%) - IS, N, BF, VAF
- **MOSFET:** 2/40 parameters (5%) - VTO, KP

### Vendor Model Compatibility Examples

| Model | Type | ngspice Params | Splice Params | Coverage |
|-------|------|----------------|---------------|----------|
| 1N4148 | Diode | 9 | 3 | 33% |
| BC546 | NPN BJT | 18 | 4 | 22% |
| 2N7000 | NMOS | 8 | 2 | 25% |

**Blocked:** Cannot load vendor `.lib` files without full parameter support

---

### Implementation Phases

#### Phase 1: Critical DC Parameters (Weeks 1-3)
**Goal:** Support basic vendor models with DC accuracy

**Diode:**
- [ ] Add `BV` (breakdown voltage) and `IBV` (breakdown current)
- [ ] Implement reverse breakdown equation: `I_rev = IBV * exp(V/BV)`
- [ ] Test with Zener diode circuits

**BJT:**
- [ ] Rename `beta` → `bf` for ngspice compatibility
- [ ] Add `BR` (reverse beta) - essential for symmetric operation
- [ ] Add `RB`, `RE`, `RC` (ohmic resistances) - critical for power circuits
- [ ] Add `IKF`, `IKR` (beta high-current roll-off)
- [ ] Implement Gummel-Poon transport model with roll-off

**MOSFET:**
- [ ] Rename `vt0` → `vto` for ngspice compatibility
- [ ] Add `LAMBDA` (channel-length modulation) - essential for output resistance
- [ ] Implement saturation region with channel modulation

**Infrastructure:**
- [ ] Refactor `ModelParams` to enum-based type safety
  ```rust
  pub enum ModelType {
      Diode(DiodeModelParams),
      NPN(BjtModelParams),
      PNP(BjtModelParams),
      NMOS(MosfetModelParams),
      PMOS(MosfetModelParams),
  }
  ```
- [ ] Implement `.model` directive parser for BJT/MOSFET types
- [ ] Update `resolve_model()` in `Bjt0Bundle` and `Mos0Bundle`
- [ ] Parse model name from BJT element line (`Q1 c b e model`)
- [ ] Parse model name from MOSFET element line (`M1 d g s b model`)

**Acceptance Criteria:**
- [ ] Simulate 1N4148 diode DC sweep with <5% error vs ngspice
- [ ] Simulate BC546 common-emitter amplifier with <5% error vs ngspice
- [ ] Simulate 2N7000 switch with <5% error vs ngspice

---

#### Phase 2: Essential Dynamic Parameters (Weeks 4-6)
**Goal:** Support capacitance and switching behavior

**Diode:**
- [ ] Add `CJO` (zero-bias junction capacitance)
- [ ] Add `VJ` (junction potential) and `M` (grading coefficient)
- [ ] Implement depletion capacitance: `C_j = CJO / (1 - V/VJ)^M`
- [ ] Add `TT` (transit time) for diffusion capacitance
- [ ] Implement charge storage: `Q_diff = TT * I_D`

**BJT:**
- [ ] Add `ISE`, `ISC` (leakage saturation currents)
- [ ] Add `NE`, `NC` (leakage emission coefficients)
- [ ] Add `CJE`, `CJC` (depletion capacitances)
- [ ] Add `VJE`, `VJC`, `MJE`, `MJC` (junction parameters)
- [ ] Add `TF`, `TR` (forward/reverse transit times)
- [ ] Implement charge storage for switching transients
- [ ] Add `RBM`, `IRB` (base resistance modeling)

**MOSFET:**
- [ ] Add `GAMMA` (bulk threshold parameter)
- [ ] Add `PHI` (surface inversion potential)
- [ ] Implement body effect: `V_th = VTO + GAMMA * (sqrt(2*PHI + V_sb) - sqrt(2*PHI))`
- [ ] Add `CGSO`, `CGDO`, `CGBO` (overlap capacitances)
- [ ] Add `CBD`, `CBS` (bulk junction capacitances)
- [ ] Add `PB`, `MJ` (bulk junction parameters)
- [ ] Support LEVEL parameter (1, 2, 3)
- [ ] Implement LEVEL=2 (Grove-Frohman) equations

**Acceptance Criteria:**
- [ ] Simulate diode reverse recovery with <10% error vs ngspice
- [ ] Simulate BJT switching transient with <10% error vs ngspice
- [ ] Simulate MOSFET capacitance with <10% error vs ngspice

---

#### Phase 3: Advanced Features (Weeks 7-9)
**Goal:** Temperature, noise, and high-fidelity modeling

**All Devices:**
- [x] Add `EG` (activation energy) - parsed, applied to the diode IS scaling
- [x] Add `XTI` (IS temperature exponent) - parsed, applied to the diode IS scaling
- [x] Implement temperature scaling for the diode IS:
  `IS(T) = IS·exp((T/Tnom−1)·EG/(N·Vt) + XTI/N·ln(T/Tnom))` (2026-12-16).
  Closes the measured ~4% gap vs ngspice on the rd-ladder: V(N2)
  0.6924 -> 0.72005 (ngspice: 0.7201).
- [x] Temperature scaling for VJ/CJO (junction potential + capacitance,
  per-model TNOM in Celsius) - 2026-12-16, constants in `spot.rs`
- [ ] Temperature coefficients TRS1/TRS2, TBV1, TTT1/TTT2 (RS/BV/TT) and
  temperature scaling for the BJT/MOSFET models

**Diode:**
- [ ] Add `IKF` (high-injection knee current)
- [ ] Add `ISR`, `NR` (recombination current)
- [ ] Add `KF`, `AF` (flicker noise)

**BJT:**
- [ ] Add `XTB` (beta temperature exponent)
- [ ] Add `XTF`, `VTF`, `ITF` (bias-dependent transit time)
- [ ] Add `CJS` (substrate junction capacitance)
- [ ] Implement full Gummel-Poon integral charge control

**MOSFET:**
- [ ] Add `THETA` (mobility modulation)
- [ ] Add `DELTA` (depletion width factor)
- [ ] Add `RDS` (drain/source resistance)
- [ ] Add `TOX`, `NSUB`, `UO` (process parameters)
- [ ] Implement short-channel effects (LEVEL=3)

**Acceptance Criteria:**
- [ ] Simulate temperature sweep (-40°C to 125°C) with <10% error vs ngspice
- [ ] Load and simulate vendor model files without modification
- [ ] Pass all ngspice comparison benchmarks

---

### Testing Strategy

**Unit Tests:**
- [ ] Test each parameter individually against ngspice equations
- [ ] Verify default values match ngspice defaults
- [ ] Test parameter boundary conditions (min/max values)

**Integration Tests:**
- [ ] Load vendor model files (1N4148, BC546, 2N7000)
- [ ] Compare DC sweeps with ngspice (`.dc` analysis)
- [ ] Compare transient response with ngspice (`.tran` analysis)
- [ ] Compare AC response with ngspice (`.ac` analysis)

**Regression Tests:**
- [ ] Create test suite of circuits using vendor models
- [ ] Store reference results from ngspice
- [ ] Run automated comparison on CI

---

### Dependencies

**Infrastructure:**
- `.model` directive parsing (currently diode-only, needs BJT/MOSFET)
- Temperature analysis support: .options temp= is wired end-to-end (2026-12-16); the `.temp` directive and temperature sweeps are still open
- AC analysis for capacitance validation
- Noise analysis for noise parameters (future)

**External:**
- ngspice installation for comparison testing
- Vendor model library files
- Test circuit netlists

---

### Success Metrics

**Quantitative:**
- [ ] Diode: 12/15 parameters implemented (80%)
- [ ] BJT: 24/30 parameters implemented (80%)
- [ ] MOSFET: 32/40 parameters implemented (80%)
- [ ] Vendor model compatibility: ≥10 models tested
- [ ] Accuracy: <5% error for DC, <10% error for transient

**Qualitative:**
- [ ] Can load and simulate standard vendor `.lib` files
- [ ] Documentation includes parameter reference
- [ ] Test coverage includes all major parameter combinations

---

### References

- **ngspice Manual**: https://ngspice.sourceforge.io/docs/ngspice-manual.pdf
- **BJT Models**: https://nmg.gitlab.io/ngspice-manual/bjts/bjtmodels_npn_pnp/gummel-poonbjtparameters_incl_modelextensions.html
- **MOSFET Models**: https://nmg.gitlab.io/ngspice-manual/mosfets/mosfetmodels_nmos_pmos/ngspicelevel1,2,3and6parameters.html
- **Model Parameters**: https://ngspice.sourceforge.io/modelparams.html
- **Vendor Libraries**:
  - Diodes Inc: https://www.diodes.com/design/tools/spice-models/
  - Infineon: https://www.infineon.com/cms/en/tools/solution-finder/product-finder/simulation-model/
  - Analog Devices: https://www.analog.com/en/design-center/simulation-models/spice-models.html

---

### Related Work

- **MCP Integration**: Model parameters needed for `simulate_spice()` tool accuracy
- **ngspice Comparison**: Model parity required for meaningful benchmarks
- **Analytical Solutions**: Need parameter extraction for RC/RL/RLC with real components
---

## Device Bugs Found by Example Netlists (2026-12-17)

Netlists from the ngspice examples exposed these; each was reproduced with a
minimal deck.

- [x] **Subcircuit (X) instances produce silently wrong results** - FIXED
  (2026-12-17): pin and element node references are kept as names, ground `0`
  inside a `.subckt` stays ground, internal nodes are instance-local
  (`X1_node`), the `X` grammar rule is one line, and instances are deferred to
  the end of the deck (a subcircuit may be defined after its first use). The
  old `usize`-only pins silently dropped named pins and their elements.
- [x] **JFET panics** - FIXED (2026-12-17): the AC assembly passed an empty
  solution vector into the nonlinear JFET evaluation. The JFET now has
  `JFETACParams` + `ac_mode` like the MOS/BJT: small-signal parameters are
  extracted at the operating point and stamped by `ac_triples()`. The
  gate capacitances (CGD/CGS) are still not part of the AC stamp.
- [x] **Biased BJT amplifier does not converge** - FIXED (2026-12-17): the
  stamped Jacobian was inconsistent with the residual (a finite-difference
  probe showed the collector←base entry 63x too small), so the iteration sat
  in a limit cycle: residual ~1e-5 but a ±0.01 V oscillating step that never
  passed the convergence test. `BjtCompanion` now derives the Ebers-Moll
  terminal currents and their exact derivatives; grounded terminals are rows
  and columns dropped from the same 3x3 matrix.
- [x] **V source polarity for grounded n+** - FIXED (2026-12-17): `V1 0 1 5`
  stamped `V(1) = +5` (SPICE and ngspice give -5); the branch equation missed
  the sign flip when n+ is ground, in both the DC and the AC stamp.
- [x] **Initial guess sign of V sources** - FIXED (2026-12-17): the guess was
  `-value` on n+ and `+value` on n-, opposite to the stamped equations, so a
  12 V rail started at -12 V. The JFET amp that only converged from the wrong
  guess is now a known failing netlist.
- [x] **VCCS (G source) AC stamp dropped grounded terminals** - FIXED
  (2026-12-17): the operating-point sign was correct (matches ngspice), but
  `ac_triples()` returned an empty stamp whenever any terminal was ground,
  so `G1 out 0 mid 0 1m` contributed nothing in AC. The AC stamp is now the
  DC stamp with complex entries.

## Contribution-category audit (2026-12-18)

Every model was checked against the three contribution categories
(constant / reactive / nonlinear) across DC, TRAN and AC, including which
analysis method actually dispatches each stamp.

**Fixed:**

- [x] `assemble_dc_into` stamped only the triples of the DC companion - its
  pairs were silently dropped (a STEP voltage source had 0 V in the OP
  instead of its initial value). It now stamps both parts (`ed824d1`).
- [x] `VSourceSin` and `ISourcePulse` provided their DC/initial value as a
  constant pair *and* through the time-variant path - double in the OP, and
  the pulse current source was counted twice in the transient base.
  `VSourceSin::pairs(time)` now carries the DC offset like `ISourceSin`
  (`ed824d1`; the transient output was verified byte-identical).
- [x] Waveform voltage sources (SIN/STEP/PULSE) were missing from the AC
  dispatch entirely - any AC deck containing one was singular (verified:
  "conductance matrix is not invertible"). Their branch triples and
  `ac_pairs` are now dispatched (`1633351`).

**Open:**

- [x] **MOS junction capacitance** was stamped from the nonlinear category
  on every Newton iteration, including DC. The nonlinear stamp path now
  receives the analysis companion coefficients and `Mos0` skips the
  capacitances in the DC operating point (the MOSFET OP output is
  unchanged, verified against the previous binary). The AC jωC
  susceptance is wired too (`MOSFETACParams` carries the capacitances) and
  the transient C/dt companion is stamped with its history current from the
  previous solution - see the MOSFET capacitance item below.
- [x] **Diode junction capacitance TRAN companion** - DONE (2026-12-18):
  the nonlinear stamp path receives the companion coefficients and the
  previous solution; the diode stamps `C/dt` plus its history current in
  TRAN and nothing in DC, locked by a stamp test.
- [x] **JFET gate capacitances**: `JFETACParams` carries them from the
  operating point and `ac_reactive_triples` stamps the jωC susceptances per
  sweep point (`Jfet0` is `NonlinearReactive` now). Verified: a
  common-source stage with CGD=2p/CGS=3p rolls off from 4.4 V at 10 Hz to
  0.10 V at 1 MHz.
- [x] **BJT junction capacitances** - DONE (2026-12-18): `BJTACParams`
  carries the base-emitter (CJE + TF·gm) and base-collector (CJC)
  capacitances and `ac_reactive_triples` stamps their jωC susceptances
  (`Bjt0` is `NonlinearReactive`); a stamp test locks them.
- [x] **Bjt1 AC analysis** - DONE (2026-12-18): `Bjt1Bundle` has an AC mode
  whose hybrid-π parameters come from the Gummel-Poon derivatives, and the
  hybrid-π stamp is shared at the family level (`bjt::hybrid_pi_triples`).
  `Bjt1Options` has no junction capacitances yet, so its reactive part is
  empty.
- [x] **PULSE voltage source from SPICE was inert**: `V1 1 0 PULSE 3 5 ...`
  parsed but yielded V(1)=0 in the OP and no branch variable - the frontend
  never created the element and its branch row was not dispatched. Fixed:
  it builds `VSourcePulseBundle`, the branch row is a constant triple, and
  `vsource_pulse.cir` joins the corpus (OP 3 V, TRAN the waveform).
- [x] **Transient time base on sub-microsecond scales**: `.tran 1n 6n`
  emitted its second point at 1 us (beyond tstop). Fixed: the requested
  `tstep` is the initial step, the adaptive controller gets the real error
  estimate between consecutive solutions, and the loop never steps past
  `tstop` (points at 1/3/6 ns now).

## ?? Code Quality Follow-ups (moved from inline markers)

These were inline FIXME/TODO comments in the source; `scripts/ci.py` now
rejects new markers, so open work is tracked here instead.

- [ ] **DeviceState for iteration memory** - idea: an explicit per-element
  state owned by the `Simulator` (`Vec<DeviceState>` sized in `try_init`, no
  hot-loop allocation) holding the previous junction voltages (for SPICE-style
  `pnjlim` in BJT/JFET/MOS evaluation) and the AC small-signal parameters
  (replacing the `ac_mode` fields and the extraction pass in `sim/ac.rs`).
  Models stay functions of `(x, &mut state)`. Only worth it together with an
  actual `pnjlim` implementation; the signature ripples through every device
  model and its call sites.
- [x] **JFET amp does not converge from a consistent initial guess** - FIXED
  (2026-12-18): the JFET channel stamps were inconsistent with their own
  residual (g_m off-diagonal sign, companion missing g_m*v_gs, gate-drain
  diode absent from the drain row), so the line search had no descent
  direction. The Jacobian is now the exact derivative of the terminal
  currents; jfet_amp.cir moved back into the SPICE corpus.
- [x] **Title-line handling** - DECIDED (2026-12-18): leave the SPICE
  frontend as-is - a title should not be required to run a simulation.
  Revisit only for the ngspice-dialect frontend.
- [ ] **BJT family-level spice/serde/tests** - bjt/spice.rs, bjt/serde.rs and 
  bjt/tests.rs stay shared above bjt0/ and bjt1/ because the SPICE parsing of the 
  two models is one token stream; each model folder owns its stamps 
  (bjt0/{nonlinear,reactive}.rs, bjt1/nonlinear.rs). Split them only if the parsers 
  actually diverge.
- [ ] **Typed per-device model parameters** - `frontends::spice::ModelParams`
  still carries an untyped `params: HashMap<String, Numeric>` bag that each
  device's `resolve_model` interprets by string key. Split it into per-device
  payloads (e.g. `ModelParams::Diode(DiodeModelParams)`, `::Bjt(BjtModelParams)`,
  ...) so unknown or misplaced parameters are rejected at the model boundary
  instead of being silently ignored.
- [x] **Network frontend/backend placement** - DONE (2026-12-16): the legacy
  two-process network mode was dropped; `NetworkFrontend`/`NetworkBackend`
  were deleted and network operation lives only in `src/network/mod.rs`
  (`splice serve`).
- [x] **NetworkBackend mutation** - RESOLVED (obsolete): the backend was
  removed with the legacy network mode; the server loop writes MessagePack
  directly over the TCP stream.
- [x] **Bjt1 real model** - DONE: `Bjt1Bundle` is now a real Gummel-Poon
  implementation (normalized base charge, Early effect, high-injection
  roll-off, leakage diodes, full analytic Jacobian validated against
  numerical differentiation).
- [ ] **GMIN only for floating nodes** - `src/sim/mod.rs`: since GMIN exists
  to prevent singular matrices, it could be added only to floating nodes.
- [x] **Solver zeroing cost** - DONE (2026-12-18): the dense solver records
  the stamped positions and clears only those (O(nnz) instead of O(n^2) per
  solve). Measured on the rd-ladder-1k OP with `-s faer`: 15.51 s -> 15.16 s
  (1.02x; the dense LU dominates at that size).
- [x] **Ignored OP tests** - DONE (2026-12-18):
  `test_initial_guess_diode_circuit` and
  `test_find_op_nonlinear_circuit_takes_newton_path` pass again (the V-source
  initial-guess fix); the `#[ignore]` attributes are removed.
- [x] **Solver allocation reuse** - DONE for `faer_sparse`: the matrix
  pattern and symbolic LU are cached at init and values are refreshed in
  place; the solve writes in place. Per-solve allocations went 26 -> 14
  (~1864 -> ~816 B) and the OP Newton hot loop is ~1.7x faster
  (289 µs -> 167 µs, criterion). The remaining 14 are inside faer's
  numeric LU factorization (no public in-place API), so fully eliminating
  them would need patching faer or a different solver backend.
- [x] **MOSFET OP does not converge** - FIXED (2026-12-17): caused by the
  V-source ground polarity bug (`V1 0 1 10` stamped +10 instead of -10), not
  by the MOSFET companion. `test_dc_mosfet.cir` moved back into
  `src/tests/e2e/netlists/spice/`.
- [x] **Newton iteration count** - DONE for the sweep case (2026-12-18): DC
  sweep points now warm-start from the previous solution instead of the cold
  guess; diode_simple_test.cir (151 points) went 2138 -> 606 iterations
  (max per point 50 -> 6). A cold 4-node diode OP measures 5-6 iterations
  via `SPLICE_PROFILE_NEWTON`.
- [ ] **Supernodal LU (KLU-style) for SpliceSolver** - group columns into
  dense supernodes and use BLAS-2/3 panels instead of the column-by-column
  GP kernel. Could land as a separate solver variant so both stay
  comparable. Expect modest gains on very sparse ladders (1-3 nnz/column,
  few supernodes) and large gains on circuits with dense fill clusters
  (supply/ground rails). Partial pivoting needs threshold pivoting within
  the panel.
- [x] **Fused assembly (element -> CSC slot direct writes)** - EVALUATED
  2026-12-17, deferred: after the base/delta split (f6bbed6) the remaining
  assembly is ~5-8% of runtime at best; a true one-pass fusion would need
  the assembly loop inside the solver (Solver trait redesign), and
  per-element alignment tables cost ~20-60 MB at 1M nodes. Revisit only if
  the assembly share grows again - Newton convergence is the better lever.
- [x] **MOSFET capacitance correctness/perf pass** - DONE (2026-12-18):
  the capacitances are skipped in the operating point (`0b27a9d`), their
  jωC susceptances come from the reactive AC path (`MOSFETACParams` carries
  them, `Mos0` is `NonlinearReactive`), and the transient stamps `C/dt`
  plus the history current of the previous solution (`MAX_STAMP_PAIRS`
  4 -> 16 for the five history pairs). The bulk-drain capacitance also
  stopped evaluating `v_bs` in place of `v_bd`; a stamp test locks it.
- [x] **MOS switching transient does not converge** - FIXED (2026-12-18).
  Root cause: the intrinsic capacitance was fabricated from the
  transconductance parameter (`cox_total = kp`, taken as farads), giving
  ~0.7 mF - the transient companion then dominated every row. With no TOX in
  the model the intrinsic terms are zero now (real oxide capacitances are
  tracked in the model-parity backlog). Along the way the MOS
  grounded-terminal stamps were fixed (`3c3cd85`), the triode/saturation
  transition was smoothed with an inverted sigmoid corrected (`c19dc82`) and
  the Jacobian is locked by a numerical-differentiation test. The switching
  deck now runs: drain 10 V (off) -> 1.18 V (on) -> 10 V (off), and
  `mosfet_switch.cir` joins the corpus.
- [ ] **Cache/branch-friendly model evaluation** - make `nonlinear_stamps`
  itself cheaper: branch-light code in the bias regions, data layout that
  keeps the hot values together, and reorder elements (group by model type
  and/or by the CSC slots they touch) for instruction-cache and data
  locality. Composes with fused assembly: fused slot writes become
  cache-friendly too. If a batch/SIMD evaluation interface replaces the
  per-element one, the fused writer needs a batch variant consuming
  `(slot, value)` sequences.- [x] **Own sparse matrix solver** - DONE (v0.6.12 + Phase 2): `SpliceSolver`
  implements the `Solver` trait with AMD ordering, elimination tree and a
  Gilbert-Peierls sparse left-looking LU kernel with partial pivoting (real +
  complex, original-row storage with lazy `pinv` re-interpretation). Zero
  allocations per warm solve, O(nnz) memory (no dense work matrix); 21 us on
  tridiagonal 100x100 vs 359 us (nalgebra dense); OP/tran/AC results match
  FaerSolver within 1e-9. Status and benchmarks in `docs/notes/sparse-lu-design.md`
  section 9. Heap-queue AMD, numeric refactorization (cached pivot sequence +
  patterns) and cached stamp positions landed 2026-12-16; Splice now beats
  ngspice on the 10-1M-section rd-ladder (docs/notes/ngspice-comparison-2026-12-16.md).
  Possible future work: fused assembly, supernodal blocking.

# In-code notes relocated here (2026-12-15)

ci.py rejects TODO/FIXME markers in src, so open work is tracked here
instead of in the code:

- [x] **AC command dispatch** - DONE (2026-12-18): the four AC fields are one
  payload now (`AcSweep` in `src/sim/commands.rs`), carried through the
  dispatch, `run_ac`, `sweep_ac` and `generate_frequencies` as a single
  argument.
- [x] **pipeline tests placement** - DONE (2026-12-18): the tests moved to
  `src/sim/tests/pipeline.rs`; `extract_solver` is `pub(super)`.
- [x] **AC small-signal extraction belongs to the model** - DONE
  (2026-12-18): each bundle now owns `ac_params` (`DiodeBundle`/`Bjt0Bundle`/
  `Mos0Bundle`/`Jfet0Bundle`); `src/sim/ac.rs` only dispatches.
- [x] **main pipeline into-style** - STALE (2026-12-18): `prepare_simulation`
  is gone from production code and the runner already converts with
  `try_into` (`let simulation: Simulation = frontend.try_into()?`).
- [x] **Network port configurability** - DONE: the address comes from
  `SPLICE_NETWORK_ADDR` (default `0.0.0.0:8080`).
- [x] **Qualified use in AC params** - DONE: `src/sim/ac.rs` imports
  `total_capacitance` through a qualified `use` instead of the inline
  `crate::models::diode::` path.
- [x] **Nested iters in DC sweep** - DONE: `sweep_pairs` in `src/sim/dc.rs`
  uses an explicit `match` on the optional inner sweep; the remaining
  `flat_map`/`map` nesting is the Cartesian product itself and has no
  allocation-free single-iterator equivalent.
- [ ] **Silent integration-method fallback** -
  `src/sim/integration/companion.rs`: the `_ => &BACKWARD_EULER` arm is
  silent - it should at least warn the user.
- [x] **newton_profiling necessity** - RESOLVED (2026-12-18): the module is
  production code, now behind the opt-in `profiling` feature so the default
  binary carries none of it.
- [x] **Numeric conversion helpers at the plot boundary** - DONE
  (2026-12-18): `Numeric` is an alias today but must not be assumed to be
  `f64`; the plot backend now converts explicitly with `to_plot_f64`
  (`num::ToPrimitive`) wherever Numeric data reaches plotters, and the
  helpers take `Numeric` slices.

# Working again (fixed 2026-12-15):
test/diode_ac_simple.cir and test/zener_diode_test.cir now simulate
correctly; see the v0.6.12 changelog entry for the six fixes involved.
