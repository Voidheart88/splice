# ToDos

**Last Updated:** 2027-01-02
**Status:** v0.14.0. Recent landed (evidence: `just check` + `python scripts/ci.py src` green): Splice frontend selection/spec-matrix hardening; SPICE/Splice IC baseline (`.ic` node/branch-current forms, element IC for L, ground-referenced capacitor IC per 4B1) and tran `uic`/1B auto-UIC-when-IC-present behavior (IC plumbing consolidated in sim). Typed per-device model-param canonical storage for diode/BJT/MOS/JFET/SW/CSW (`TypedKindParams`, extras only for unknown keys) with precedence/resolution tests. Store decomposed into real modules (`common/families/ic/stamping/state/mod`). Open track: remaining GP extensions (area/temperature/XTF/ITF/... per `model-feature-gap.md`); Splice parser v2 scope items still needing product decisions remain tracked below.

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
- 2026-12-29: RSHUNT is off by default (0, like ngspice) and, when set,
  shunts **every** node to ground in every analysis (ngspice semantics -
  probed against ngspice 45); GMIN stays splice's floating-row singular
  guard at 1e-12 S. Previously RSHUNT defaulted to 1e9 applied to
  floating rows only, which diverged from ngspice on high-impedance
  connected nodes (the mos_common_source_ac corpus deviation).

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

- [x] **Splice v2: lower `ic {}` to simulation IR** (user decision 2026-01-01: sim/core addition allowed). DONE (MVP, 2026-01-01): IR field + Splice frontend lowering, unknown-node validation, initial-guess seeding, and TRAN initial-OP override (capacitor initial state follows IC-consistent OP). Extended (2027-01-02, evidence: frontend/sim tests + `just check`): 1B auto-UIC when any IC is present; 2B3 top-level `ic {}` auto-resolves node or inductor-name branch target (inductor current applied to inductor state); element `ic` accepted for `L` and ground-referenced `C` (4B1: ungrounded capacitor IC is an error). Remaining open: richer branch-current IC surface beyond inductor-state mapping / no exposed `I(L...)` solver var; explicit Splice UIC syntax.
- [x] **Splice v2: PWL waveform IR/lowering** (user decision 2026-01-01: sim/core/models addition allowed). DONE (2026-01-01): V/I PWL source bundles/IR/store/sim wiring and Splice lowering for named `pwl(pairs:[...])` tran waveforms.

1. [x] **Parameter sweeps (`.step`)** - DONE 2026-12-31 (MVP): linear range and `list` for V/I sources and `temp`, case-insensitive target lookup, per-step labeled results (CSV `step_*` column), explicit errors for invalid/zero increment and multiple `.step` directives (nested/cartesian not yet supported).
2. [x] **`.tran` UIC (Use Initial Conditions)** - DONE (2026-01-01, MVP) + extended (2027-01-02): SPICE/ngspice `.tran ... uic` parsed; TRAN skips DC OP when `uic` is set OR any IC is present (1B) and starts from zero state then applies ICs (unspecified states remain 0). Default (no `uic`, no ICs) keeps OP-start behavior. Element ICs: capacitor ground-referenced `IC=` mapped to node-voltage IC (4B1; ungrounded capacitor IC errors); inductor `IC=` applied to inductor initial current/state. `.ic` supports `v(node)` and `i(Lname)` forms; Splice top-level `ic {}` auto-resolves node/inductor-name targets (2B3).
3. **ngspice expression evaluation** - evaluate `{...}` expressions in `.param` and element values instead of only substituting simple parameters. The ngspice input module (`src/frontends/ngspice.rs`) currently substitutes `{name}`/`${name}` and rejects everything else (e.g. `{1/sqrt(2)}`, `{rv*2}`). Scope: arithmetic operators, parentheses, common math functions (`sqrt`, `sin`, `exp`, `log`, ...), parameter references and SI suffixes; ngspice also supports vectors in control blocks (`.let`, `$&` history references) - decide whether that is in scope. Requires a small expression evaluator (or a dependency) plus tests for precedence, functions and error cases.

4. [x] **Model help text / syntax reference** - DONE 2026-12-31 (v0.11.0): `splice models [name]` lists/shows colocated model/source/command help (grouped models->sources->commands, case-insensitive aliases, variants/invocation forms), with per-module `help.rs` topics, central registry, and drift-guard tests.
5. [x] **Simulation failure post-mortem** - DONE 2026-12-31 (v0.11.0): simulation failures report human-readable post-mortems (CLI/MCP/serve) with cause/source/where/hints; simulator errors carry phase/context and include DC/AC/TRAN point, Newton non-convergence, and transient timestep-too-small cases (no hot-loop allocs).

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

**Status:** Re-triaged 2026-12-18 | **Priority:** Critical
**Documentation:** `docs/notes/model-feature-gap.md` (the 2026-12-09 analysis)

The original analysis listed many parameters as missing; most structures and
parameters now exist. The state below was verified against the code on
2026-12-18 (a parameter counts as *applied* only when an equation reads it -
accessors, defaults and serde do not count).

### Landed since the analysis
- **Diode**: `BV`/`IBV` breakdown, `CJO`/`VJ`/`M`/`TT`, `ISR`/`NR`,
  `EG`/`XTI` temperature scaling (with `VJ`/`CJO`), `TNOM`.
- **BJT0**: `BR`, `ISE`/`ISC`, `NE`/`NC`, `CJE`/`CJC`/`VJE`/`VJC`/`MJE`/`MJC`
  (stamped in AC), `TF` (diffusion cap), `EG`/`XTI`.
- **MOS0**: `GAMMA`/`PHI`, `LEVEL` 1-3, `CBD`/`CBS`, `PB`/`MJ`,
  `CGSO`/`CGDO`/`CGBO`, `THETA`/`DELTA`, `LAMBDA`.
- **Infrastructure**: `.model` cards parse and resolve for BJT/MOSFET; model
  names come from the device lines.

### Open: parameters stored but not applied
- [ ] **Diode**: `RS` (series resistance), `IKF`; `KF`/`AF` wait for a noise
  analysis. (2026-12-29 audit: `RS` is parsed into the bag but never copied
  into `DiodeOptions` - worse than stored-but-unapplied.)
- [ ] **BJT0**: `NR`, `IKF`, `IKR`, `RB`/`RE`/`RC`, `TR`, `XTF`/`VTF`/`ITF`/`PTF`,
  `KF`/`AF`, `CJS`/`MJS`/`VJS`. (`RBM` silently overwrites `RB` - order-
  dependent alias, `bjt0/mod.rs:399-404`.)
- [x] **MOS0**: `TOX`, `NSUB`, `UO`, `LD`, `RDS` - DONE/stale (2026-12-29
  audit): `TOX` feeds the intrinsic capacitances, `LD` the effective KP,
  `RDS` the series resistance; `NSUB`/`UO` are applied as the parse-time
  KP/GAMMA derivation inputs (`mos0/mod.rs:374-384`).
- [ ] **JFET0**: `IKF`, `BR`, `NRS`/`NRD` (declared on `JfetOptions` but
  never even written by the resolver).

### Open: missing features
- [x] **Semiconductor capacitances in .tran (parity gap, 2026-12-29)** -
  FIXED 2026-12-29: JFET0 and Bjt0 stated capacitances now stamp their
  C/dt companion conductances and history currents outside DC (the same
  `CompanionCoeffs` pattern MOS0 and the diode already used), gated by the
  reactive-free flags so cap-less devices skip the evaluation entirely.
  Hand-derived companion pins guard both families; the committed corpus is
  result-neutral (no deck states these caps in .tran), vendor 9/9 and
  corpus 8/9 unchanged.
- [ ] **Diode reactive-by-default deviation** - `DiodeOptions` defaults
  `cjo: 1e-12`, `tt: 1e-7` (plain defaults, `diode/reactive.rs:69-70`)
  while ngspice defaults both to 0: every no-model diode gets a 1 pF
  junction capacitance ngspice would not have (invisible in DC, visible in
  AC/tran).
- [ ] **MOS intrinsic capacitances** - overlap and junction caps stamp; the
  intrinsic channel caps need `TOX` and a mobility.
- [x] **BJT1 junction capacitances** - FIXED 2026-12-29: `Bjt1Options`
  gained `CJE`/`CJC` (+ `VJE`/`VJC`/`MJE`/`MJC`, `TF`), exposed via serde
  and stamped in the AC reactive path and the transient companions, gated
  by the reactive-free flag; hand-derived pins guard both paths.
- [ ] **BJT GP surface + level fast path (compute rider on parity,
  2026-12-29)** - core landed 2026-12-29 (defaults 0930b38, Q remap
  eff9e77, fast path 27d7d0b, vendor regen): spice `Q` instances are
  Gummel-Poon (Bjt1) with ngspice-aligned defaults (va/var infinite,
  is 1e-16), the GP-relevant card params act in DC through
  `bjt1_resolve_model`, GP-neutral instances dispatch to the reduced EM
  chain bit-identically (1540 -> 172.7 ns/device, Bjt0 at ~146; the
  stamp path's boxed `ThreeTerminalBuilder` handlers - 14 heap
  allocations per device per iteration - were the real overhead and are
  gone), and the BC546B vendor bounds tightened ~30-76x (OP 96.3 mV ->
  2.7 mV, AC node 3 1117 -> 14.6). Open on this track:
  - [x] `RB`/`IRB`/`RBM`/`RE`/`RC` series resistances - DONE 2026-12-30:
    extrinsic parasitics folded through DC/TRAN/AC by Schur condensation
    (`J_ext = (I + J_int·R_t)⁻¹·J_int`, allocation-free `solve3`); base
    resistance frozen once per wrap start (SPICE2 IRB tan roll-off,
    ngspice secant). TRAN companions live at intrinsic junctions and are
    folded through RB/RC/RE (R-free path bit-identical); AC uses
    `Y_term(f) = (I + Y_int(f)·R_t)⁻¹·Y_int(f)`. BC546B OP now matches
    ngspice (PASS); AC residual tightened to 2.13e-3 / 0.151 (RB/RE/RC
    linearization gap). Direct-network self-consistency/Jacobian/AC/TRAN
    pins + DC/TRAN zero-allocation guard.
  - [x] `TR` reverse transit time - DONE 2026-12-30: B-C diffusion
    capacitance `TR*dIr/dVbc` applied in AC/TRAN (R-free + resistive
    fold) symmetric to TF; options/resolve/serde + hand-derived pin;
    BC546B refs unchanged (TR stated, reverse-biased at OP).
  - [x] `FC` forward-bias depletion coefficient - DONE 2026-12-30:
    ngspice FC linearization replaces hard 0.9*VJ clamp in shared
    junction capacitance (BJT0/BJT1 AC/TRAN); BC546B `fc` applied;
    AC bound re-measured (small shift 0.151->0.157 / 0.00213->0.00222).
  - [~] `XCJC` B-C depletion split - PARTIAL 2026-12-30: XCJC splits
    CJC depletion into internal (folded through RB/RC/RE at b'-c') and
    external (stamped at external b-c terminals) for AC/TRAN; TR diffusion
    stays internal. Structurally aligned, BC546B AC/OP unchanged/no
    regression. Not fully ngspice-exact when RC>0 (external portion uses
    c terminal, not internal c'). No dedicated ngspice XCJC deviation bound.
  - [x] `CJS`/`VJS`/`MJS` collector-substrate depletion cap - DONE 2026-12-30:
    3-terminal Q (substrate defaults to ground, ngspice default). CJS
    depletion cap stamped collector-to-ground in AC/TRAN (reactive+condensed
    AC, R-free + resistive TRAN; RC>0 uses external collector approximation
    same as XCJC). BC546B CJS=0 no-regression; hand-derived susceptance pin;
    ngspice CJS!=0 AC rolloff (5pF, 1MHz-100MHz) matched closely.
    Follow-up fix 2026-12-30: CJS junction uses reverse-bias Vpn=-Vc and
    Bjt1 reactive flags refresh after model resolve.
  - [x] `XTF`/`VTF`/`ITF` TF bias modulation - DONE 2026-12-30: ngspice
    formula `TF_eff = TF*(1 + XTF*x^2*exp(VBC/(1.44*VTF)))` (x=IF/(IF+ITF),
    VTF<=0/ITF<=0 disable terms) wired into Bjt1 diffusion cap (AC/TRAN).
    Validated against ngspice qbe/cpi ratios (local ngspice); BC546B no
    regression.
  - [x] `PTF` AC excess phase - DONE 2026-12-30: ngspice `bjtacld.c`
    `TD=(PTF*pi/180)*TF`, `gm'=(gm+go)*cos(TD*omega)-go`,
    `xgm=-(gm+go)*sin(TD*omega)` wired into Bjt1 AC (condensed + R-free
    complex path). Hand-derived pin; local ngspice confirms phase shift
    (`TF=1e-6,PTF=30,f=100kHz`: phase delta -0.329 rad, magnitude unchanged).
  - [x] `PTF` TRAN excess-phase delay - DONE 2026-12-30: ngspice `bjtload.c`
    Weil `cexbc` runtime state `[cexbc1,cexbc2,deltaPrev]` wired (fixed per
    device, committed on accepted TRAN step, no hot-loop allocs); ngspice
    vendor ref `bjt_ptf_tran` exists with measured loose bounds.
  - [x] `EG`/`XTI`/`XTB`/`TNOM` temperature scaling - DONE 2026-12-30:
    ngspice `bjttemp.c` TLEV=0/TLEVC=0 applied to Bjt1 (IS/BF/BR/ISE/ISC +
    junction V/C scaling) via store `apply_temperature()` (DC/AC/TRAN
    consistent). Hand-derived formula pin + local ngspice `.temp 50`
    saturated-operating-point match (`ic/ib`); BC546B no regression.
  - [ ] GP extensions (remaining): quasisaturation (full Kull GAMMA/VO/QCO;
    RCO linear intrinsic series resistance is applied/validated). PTF TRAN
    excess-phase delay is wired but still has a loose measured bound.
  - [ ] **4-terminal BJT substrate node (`Q` C B E S):** add optional 4th
    substrate terminal (parser + Bjt1/store/builder/stamping/sparsity/serde)
    so CJS/VJS/MJS can attach to a real non-ground substrate (ngspice 3-node
    default = ground remains supported). Note: may apply to other semiconductor
    devices too (MOSFET bulk/body handling, diode/junction substrate cases) -
    review device-by-device.
  - [ ] **Parasitic caps as MNA stamps (all models, not model-eval):** move
    parasitic/companion capacitance handling out of nonlinear model eval into
    explicit MNA matrix stamps (companion/stamp path) across device models,
    reducing per-iteration eval work and keeping hot-path allocation-free.
  - [ ] Bjt0/Bjt1 parameter unification rider (shared core options
    struct); Bjt0 is now serde-only.
- [ ] **Frontend model-statement surprises (2026-12-29 audit)** - model-name
  lookup is case-sensitive end-to-end (`DM` vs `.model dm` silently yields
  defaults); `.subckt`-internal D/Q/M devices cannot reference `.model`
  cards (`spice.rs:863-899`); kicad has no diode/JFET processing at all
  (`kicad/elements.rs:40-88`) and silently drops SI-suffixed model values
  (`kicad/models.rs:116-132`); kicad applies defaults at parse time while
  the SPICE path applies them at resolve time.
- [ ] **BJT parameter/model unification** - BJT1's parameter set is a strict
  subset of BJT0's (13 shared names, VAF as `va` vs `early_voltage`): a shared
  core options struct embedded by both removes duplicated parse/resolve code
  and shrinks per-device memory. Reuse `bjt0`'s junction/depletion-capacitance
  code when BJT1 capacitances land. Keep the per-model evaluation hot paths
  separate for now - they are selected per element type at assembly time, so
  merging them buys no runtime compute and would add a branch to the Newton
  loop; measure before touching it.
- [ ] **Temperature coefficients** `TRS1`/`TRS2`, `TBV1`, `TTT1`/`TTT2`, and
  BJT/MOS temperature scaling.
- [~] **Noise analysis** (`.noise`, MVP landed) - ngspice-style parse/engine/output wired; resistor thermal + diode shot/RS thermal/flicker (KF/AF) + BJT/MOSFET/JFET approximate noise contributions implemented; needs ngspice-reference validation cases and tighter per-device parity.
- [~] **Electro-thermal MVP** (started) - explicit thermal nodes (Kelvin, `0`=0K) + domain-conflict check; `TS` temp source, thermal R/C (domain inferred by node), resistor electro-thermal form (`tnode=` + `tc1/tc2`, `R(T)` + `P_diss` + full Jacobian) wired for OP/DC/TRAN; AC/noise emits warning when thermal active. Pending: broader device coverage, TRAN thermal-capacitor numeric settling tuning, docs/output polish.
- [ ] **Full Gummel-Poon integral charge control**; MOS LEVEL=2/3 refinements.
- [ ] **Accuracy vs ngspice**: diode reverse recovery, BJT switching
  transient, MOS capacitance (<10% goals).

### Open: validation
- [x] Load vendor model files (1N4148, BC546, 2N7000) - DONE (2026-12-26):
  vendor-derived libraries and validation decks under
  `src/tests/e2e/netlists/vendors/` (`.include`d, loaded by the spice
  frontend), probed by `test_vendor_model_files_load` (registry contents +
  vendor spot values + applied-vs-stored report). The libraries are in
  pristine vendor form since the parser fixes landed (2026-12-26): `+`
  continuations, `XCJC`/`XTB` and SI-suffixed values all parse.
- [x] Compare DC/TRAN/AC results against ngspice references in CI - DONE
  (2026-12-26): `scripts/vendor_ngspice_reference.py` generates one
  ngspice `.ref` file per deck/analysis (OP/DC/AC on Splice's axis, TRAN
  as ngspice's native trace); `test_vendor_decks_match_ngspice_references`
  compares in-process against the committed references with the MOS
  tolerance, so it runs without ngspice. Nodes above tolerance carry a
  `known_deviation` bound in the file - today's model gaps pinned:
  1N4148 DC 0.8 mV / TRAN 1.3 mV (RS unapplied), BC546B OP 95 mV/1.67 V
  and AC gain (RB/RE/RC unapplied), 2N7000 DC 1.9 V / TRAN 14.9 V
  (LEVEL=3 region/threshold handling - consistent with the MOS accuracy
  track). Re-run the script to regenerate after a model fix.
- [x] Verify defaults against ngspice and test parameter boundaries - DONE
  (2026-12-26): `test_defaults_match_ngspice` checks the built-in defaults
  against `showmod`-probed ngspice 45 defaults with a closed deviation
  list (diode `cjo`/`vj`/`tt`, BJT0 `vaf`/`var`/`mjs`, MOS0 `vt0`/`kp`/
  `phi`/`is`, JFET `pb`); `test_model_parameter_boundaries` runs ~65
  boundary-parameter decks - no panics, finite results or clean errors
  (errors are printed, not fixed).

### References

- **ngspice Manual**: https://ngspice.sourceforge.io/docs/ngspice-manual.pdf
- **BJT Models**: https://nmg.gitlab.io/ngspice-manual/bjts/bjtmodels_npn_pnp/gummel-poonbjtparameters_incl_modelextensions.html
- **MOSFET Models**: https://nmg.gitlab.io/ngspice-manual/mosfets/mosfetmodels_nmos_pmos/ngspicelevel1,2,3and6parameters.html
- **Model Parameters**: https://ngspice.sourceforge.io/modelparams.html
- **Vendor Libraries**:
  - Diodes Inc: https://www.diodes.com/design/tools/spice-models/
  - Infineon: https://www.infineon.com/cms/en/tools/solution-finder/product-finder/simulation-model/
  - Analog Devices: https://www.analog.com/en/design-center/simulation-models/spice-models.html

## Per-model open work (2026-12-18)

Only the open items; landed behaviour is in `changelog.md`.

- **Resistor**: none.
- **Capacitor / Inductor / CoupledInductors**: none - reactive companions
  complete.
- **Integrator**: its `pairs` (the BDF history right-hand side,
  `integrator::reactive::IntegratorBundle::pairs`) is never dispatched -
  `Element::get_time_variant_pairs` has no integrator arm, so the
  production time loop stamps the companion left-hand side
  (`output[n] - (dt/a0)*gain*input[n]`) without the history term and the
  block never actually integrates. Pre-existing, unreachable in practice:
  the grammar has no integrator rule (serde/network only). The AoS->SoA
  Phase 2 store migration preserved the gap exactly (the
  `IntegratorFamily` serves triplets only). Fix by wiring the history
  right-hand side into the time-variant dispatch (bundle `pairs` plus the
  `update_previous_output` call the production loop never makes) or by
  deleting the dead surface.
- **Voltage/current sources**: none - the STEP/PULSE fields accept SI
  suffixes on every source kind and the I-source STEP/PULSE/SIN grammar
  rules landed (2026-12-26).
- **Diode**: `RS`, `IKF` unapplied; `KF`/`AF` wait for noise. (The former
  "TT only in AC" note was stale: the transient companion stamps
  `total_capacitance`, which includes the TT diffusion term.)
- **BJT0**: serde-only now (spice `Q` is Gummel-Poon); its stored-only
  parameters (`NR`, `IKF`/`IKR`, `RB`/`RE`/`RC`, `TR`, `XTF`..., `CJS`)
  matter only for YAML decks.
- **BJT1** (the spice `Q` surface): `RB`/`IRB`/`RBM`/`RE`/`RC`, `TR`,
  `CJS`/`MJS`/`VJS`, `XCJC`, `XTF`/`VTF`/`ITF`/`PTF` unapplied; `CJE`/
  `CJC`/`TF` (plus `VJE`/`VJC`/`MJE`/`MJC`) stamp in AC and transient.
- **MOS0**: `NSUB`/`UO` feed the parse-time KP/GAMMA derivation only;
  intrinsic caps need `TOX` and a mobility; LEVEL 2/3 refinements.
- **JFET0**: `IKF`/`BR`/`NRS`/`NRD` unapplied.
- **Switch (Sw/Csw)**: none - the AC stamp uses the conductance frozen at
  the operating point since 2026-12-26 (it previously evaluated the switch
  at an empty solution vector, which both ignored the OP state and panicked
  on any switch with indexed control terminals).

## MOS0 accuracy track (planned 2026-12-18)

Branch `feat/mos-ngspice-accuracy` (one branch, merged when the plan is done).
Goal: the MOS results match ngspice per node with
`|a-b| <= 1e-3*max(|a|,|b|) + 1e-6`. ngspice_con.exe is available locally;
CI cannot depend on it.

### Phase 0 - repeatable harness
- [x] `scripts/mos_ngspice_compare.py`: runs a deck through both simulators,
  splits it per analysis, compares node results with the tolerance above
  (OP/DC/AC tables, TRAN interpolated onto Splice's time grid).
- [x] Ignored test `tests::ngspice_compare::test_mos_corpus_matches_ngspice`
  drives the script (skips when ngspice is missing).
- [x] Baseline (2026-12-18, debug binary): both MOS corpus decks pass -
  `mosfet_switch.cir` TRAN worst V(d) abs_err 1.27e-7,
  `test_dc_mosfet.cir` DC worst V(3) abs_err 1e-7. `test_dc_mosfet.cir` was
  made explicit (title, model name, bulk node, VTO/KP matching Splice's
  defaults) so ngspice can read it.

### Phase 1 - LEVEL 1 accuracy
- [ ] Match ngspice's LEVEL 1 equations exactly: body effect, `LAMBDA`,
  region handling (off/triode/saturation) and reverse mode.
- [ ] Apply every stored MOS parameter ngspice reads (`TOX`, `NSUB`, `UO`,
  `LD`, `RDS`, ...).
- [ ] Fix the Jacobian/companion inconsistencies the comparisons expose.
- [ ] Fix convergence problems on circuits ngspice solves.

Progress 2026-12-18: the junction exponential is shared with its derivative
(no more flat clamp), the MOS bulk junction conductances are stamped in the
Jacobian, and the AC `g_m` uses the square-law's `KP/2` with the body-effect
threshold. Open: the PMOS operating point now converges at the tight tolerance
(the bulk junction companion signs were inconsistent and a step-converged
Armijo trial skipped the residual check), but its value still differs from
ngspice: V(d) 3.97 V vs 0.12 V, so the PMOS region/threshold handling is
the remaining gap. The common-source AC gain matched at 10 Hz back then
(2.36084 V vs 2.36073 V - the missing CLM factor in `ac_params`); as of
2026-12-27 it sat outside the harness tolerance (splice 2.36536 vs
ngspice 2.36073, abs_err 4.6e-3 > tol 2.4e-3 at f=10). FIXED 2026-12-29:
the root cause was the comparison harness, not the model - it injected
`.options rshunt=1e9` into the ngspice deck only, and splice's RSHUNT was
floating-only while ngspice's shunts every node. RSHUNT now has ngspice
semantics in splice (every node when set, off by default, AC included) and
both harness decks carry the same options line; both sides shift by the
same -0.291% and the deck passes (splice 2.35848 vs ngspice 2.36073,
within tol). The residual 0.096% is a LEVEL-1 linearization nuance,
present with and without rshunt and absorbed by the tolerance. The
stash/rebuild A/B that "proved" the deviation unrelated to the store work
was real but inconclusive - it compared an unshunted splice against a
shunted ngspice either way.

### Phase 2 - intrinsic capacitances (TOX-based)
- [x] `Cox = eps_ox/TOX`; intrinsic `Cgs`/`Cgd`/`Cgb` per region, routed
  through the reactive AC path and the TRAN companion - verified by a unit
  test (Meyer split per region, `C/dt` in the transient stamp) and an
  output-level transient test: the measured gate RC time constant matches
  `RG*Cox*W*L` within 2% (windows where the signal is above the Newton
  tolerance). The ngspice
  TRAN comparison of the gate capacitance is unreliable: ngspice's first
  transient point starts the gate at ~1.49 V and decays with the same RC
  time constant as Splice, so the capacitance agrees but the early points
  do not - the comparison deck was dropped.

### Phase 3 - LEVEL 2/3
- [x] LEVEL 2/3 comparison decks (`mos_level2_op.cir`, `mos_level3_op.cir`)
  pass the harness: LEVEL 3 matches exactly (4.92473084 V), LEVEL 2 within
  tolerance (4.98176052 V vs 4.9845881 V). Further refinements of the
  equations remain part of the model-parity backlog.

**Done when:** the MOS corpus decks (plus gap decks) are within tolerance for
OP/DC/AC/TRAN, `just check` is green and the branch is merged.

## splice-klu status (2026-12-19)

The KLU-style solver is complete except for the merge: BTF, per-block
minimum-degree ordering, exact supernodal symbolic, real/complex numeric
panels with threshold pivoting and pivot replay, zero-allocation warm solve,
CLI wiring and pipeline parity (OP/TRAN/AC within 1e-9 of `FaerSolver`) are
all in place. Design and benchmarks: `notes/splice-klu-design.md`.

- Benchmark deviation: the fill-heavy mesh is 5-7x faster than
  `SpliceSolver` and the rd-ladder circuit 1.11x, but a pure tridiagonal
  chain is ~3x slower (the target was within 10%). The sparsity sweep shows
  the ratio follows the panel structure: 997 width-1 panels lose (0.38x),
  a slightly densified ladder wins 3.6x, the mesh peaks at 10x.
- [ ] **Hybrid width-1 path**: classify chain-like panels from
  `Supernode::width` in the symbolic stage and run a scalar column kernel
  for them in `numeric.rs` (direct scatter, one scalar update, pivot,
  store - no update-list or panel workspace). Then re-run
  `cargo test --release --lib splice_klu_bench -- --ignored --nocapture`.
  Either the ladder reaches the 10% bound or the documented deviation is
  accepted.
- [x] **rd-ladder-1k OP does not converge with splice-klu** - FIXED
  (verified 2026-12-26): `rd-ladder-1k.cir -s splice-klu` converges; the
  Newton convergence work (honest line search, LM damping, iterative
  refinement) landed after this item was written and resolved it.
- [ ] **Monte Carlo non-convergence** - NARROWED, then WIDENED
  (re-verified 2026-12-27 on v0.9.4): seed `...475` (n229) fails with
  `Auto` and `splice-klu`, converges with the other five backends - the
  `Auto` selection outcome feeds the `SolverSelector` statistics item
  below. Seed `...499` (n358) now fails with **all seven** backends -
  contradicting the 2026-12-26 note that it converges (the deck has no
  `gnd`/continuations/parenthesized waveforms/SIN, and `src/sim` is
  unchanged since v0.9.3, so the parser release is ruled out).
  Investigate the regression or correct the note. Reproduce:
  `reports/mc-repro/nonlinear-n358-e494-s16398103458263137499.cir`.

## Backend robustness & selection (2026-12-20)

The Monte Carlo batches show many non-converging runs, and often only one backend
fails on a circuit - a comparison opportunity for the backend choice.

Observed data (`reports/monte-carlo/failures.csv`, kept netlists in the queue):

- All failures are `The Simulation did not converge after 1000 steps
  (abstol=0.000001)` on random nonlinear/reactive circuits.
- Batch of 100: 20 failed runs over 9 netlists - `splice` failed on 4,
  `splice-klu` on 6, and one circuit (n=113) failed for both. The later batch
  had 48 of 494 circuits with at least one failure.
- On most failing circuits the *other* backend converges, so the failure is
  solver-dependent, not a bad MNA system.

- [x] Investigate the failure mode - DONE (2026-12-21), see
  `docs/notes/newton-convergence-diagnosis-2026-12-21.md`: 25-circuit corpus at
  a 20k cap → **0 diverging, 24 slow, 26 stalled pairs** (netlist rollup:
  14 stalled, 5 slow, 6 unsolvable). Stalls are strongly one-sided
  (`splice-klu` stalls where `splice` converges in 100-200 iterations).
  The residual trace is now part of the `profiling` feature.
- [ ] Use the asymmetry: retry a failed solve with the other backend (or
  warm-start it from the successful backend's last iterate) and log which
  backend rescued the circuit - now backed by the one-sided stall evidence.
- [ ] Feed the outcome into the solver choice: extend `SolverSelector` with
  convergence statistics per circuit shape, not only sparsity structure.
- [x] Junction limiting (`pnjlim`) - DONE (2026-12-21) for every exponential
  junction (diode, BJT0/BJT1 BE/BC, JFET gates, MOS bulk junctions):
  SPICE-style vcrit limiting with the previous Newton iterate threaded
  through every evaluation. It engages (unit-tested) but changed **nothing**
  on the 25-circuit corpus, so junction overshoot is not the stall driver.
- [x] gmin stepping - DONE (2026-12-21) as an automatic OP-only fallback
  (node-shunt homotopy 1e-3 -> gmin, warm start, retry with a smaller step,
  30-solve budget, every step logged). Measured: it engages on 3 of the 14
  both-fail pairs and does not converge them; the other both-stall netlists
  fail inside a **transient** timestep, where the homotopy does not run.
  See `docs/notes/gmin-stepping-2026-12-21.md`.
- [x] Timestep shrinking on a failed transient Newton - DONE (2026-12-21):
  the step is halved up to 5 times before aborting. Corpus: stalled pairs
  26 -> 23, slow 24 -> 27, 1 pair fixed at the default cap.
- [x] Investigate the residual plateau itself - DONE (2026-12-21): honest
  line search (never apply a non-improving step) + Levenberg-Marquardt
  damping retries + `SpliceSolver` one-step iterative refinement. Corpus at
  the 20k cap: 41/50 pairs converge (24 at the old baseline), pair buckets
  slow 45 / stalled 5 / diverging 0. Record: `docs/notes/residual-plateau-2026-12-21.md`.
- [ ] splice-klu ordering sensitivity to structural zeros: the full-diagonal
  pattern changes the pivot order even at `lambda = 0` (41 vs 38 converged
  pairs with/without the chain; `mixed-n24-e30` klu is the accepted regression).
- [ ] Hand-check the six both-stall corpus netlists (`unsolvable` candidates).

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
rejects new markers, so open work is tracked here instead. Relocated
2026-12-26 (release gate):

- [x] **`SPLICE_DEBUG_SOLVER` print** (`src/api.rs`) - DONE (2026-12-26): the
  eprintln gated a dead selection result (the API path always ran
  `FaerSparseSolver`), so the block was thrown away along with the unused
  `SolverSelector::recommend_solver` string stub and its two tests.
- [x] **`SPLICE_PROFILE_NEWTON` redundancy** (`src/sim/mod.rs`) - DONE
  (2026-12-26): the compile-time `profiling` feature is the only gate; with
  the feature enabled every OP Newton report prints (no env var).
- [x] **Solver tests depend on env vars** - DONE (2026-12-26): the
  random-system tests draw from one shared seed constant
  (`RANDOM_SYSTEM_SEED = 0x5CEED`) so all backends see the same system and a
  failure reproduces by re-running the suite; `SPLICE_TEST_SEED` is gone
  (`generate_solvable_system_seeded` takes the seed explicitly for tests that
  want their own system). The flaky-solver logger had no purpose left (fixed
  seeds make failures deterministic by construction, and the Monte Carlo bench
  is the random-failure recorder): `flaky_test_logger.rs`,
  `reproduced_failures.rs` (never contained a single repro) and
  `scripts/reproduce_failure.py` were deleted; the tolerance check survives as
  a plain `validate_solver_result` helper.

Further relocated markers (2026-12-15):

- [x] **Resumable Monte Carlo runs** - DONE: the CSVs are flushed per
  circuit, so a stop loses at most the circuit in flight (proved by two lost
  six-hour runs on 2026-12-20), and the bench now skips seeds that both
  solvers already recorded in `runs.csv`/`failures.csv` (2026-12-26), so a
  resumed run re-tests only the circuit that was in flight.
- [ ] **DeviceState for iteration memory** - idea: an explicit per-element
  state owned by the `Simulator` (`Vec<DeviceState>` sized in `try_init`, no
  hot-loop allocation) holding the previous junction voltages (for SPICE-style
  `pnjlim` in BJT/JFET/MOS evaluation) and the AC small-signal parameters
  (replacing the `ac_mode` fields and the extraction pass in `sim/ac.rs`).
  Models stay functions of `(x, &mut state)`. Only worth it together with an
  actual `pnjlim` implementation; the signature ripples through every device
  model and its call sites.
  Update 2026-12-27: the pnjlim precondition has landed (2026-12-21). The
  state-ownership half is now concrete: the AoS->SoA Phase 2 migration of
  the reactive families (Capacitor/Inductor/CoupledInductors/Integrator -
  their BDF history vectors and previous-value fields are the mutable
  per-timestep state that blocks a Phase 1 store migration; mapping and
  sizes in `docs/notes/aos-soa-goal-plan-2026-12-27.md`, commit 8 section)
  moves exactly this state into the device store.
  Update 2026-12-27 (Phase 2): the state-ownership half has landed - the
  VSource, Capacitor, Inductor and CoupledInductors families carry their
  per-timestep state in `Elements` with dual-write update paths (the
  Integrator's state is frozen in production, preserved as-is). What stays
  open in this item: the previous junction voltages for `pnjlim` and the AC
  small-signal parameter extraction - the Newton-side half of the idea.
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
- [~] **Typed per-device model parameters** - landed baseline (2027-01-02; evidence: `python scripts/ci.py src` + `just check` green): `ModelParams` stores canonical typed per-device params (`TypedKindParams` for diode/BJT/MOS/JFET/SW/CSW) with a compat extras map only for unknown keys; typed views/accessors (`new/from_map/get/insert/contains_key/iter`) are used, bag field is private, and focused precedence/resolution tests exist for diode/BJT/MOS/JFET/SW/CSW. Remaining: extend typed schema if new model keys are added; keep extras-map compat only where required.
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
- [x] **GMIN only for floating nodes** - DONE (2026-12-26): `add_gmin_rshunt`
  shunts only voltage rows whose constant-stamp diagonal is zero (true
  floating nodes); connected rows keep their exact stamps. With the default
  `RSHUNT = 1e9` this removes a ~1e-9 S parasitic from every connected node
  (ngspice-style: RSHUNT is the node shunt, GMIN lives in the junction
  stamps). The e2e corpus passes unchanged; the explicit-RShunt and
  gmin-assembly tests were rewritten for the new contract.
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
  in profiling builds (the former `SPLICE_PROFILE_NEWTON` env var is gone).
- [x] **Supernodal LU (KLU-style) for SpliceSolver** - DONE (v0.9.0): landed
  as the separate `splice-klu` solver (BTF, supernodal symbolic, threshold
  pivoting, zero-allocation warm solve) so both stay comparable; design and
  benchmarks in `docs/notes/splice-klu-design.md`.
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
- [x] **Silent integration-method fallback** - DONE (2026-12-26): orders
  outside 1-6 warn once per process (`method_coefficients`, via a `Once`
  guard - the companion is built per timestep); orders 1-6 are exact BDF
  coefficients, so only 0 and 7+ actually fall back.
- [x] **RSparse rejects empty complex pattern** - DONE (2026-12-26): `try_init`
  accepts an empty complex pattern (OP/TRAN never solve complex systems), so
  circuits whose elements declare no AC stamps (e.g. current sources only)
  run on RSparse; an AC solve on such a circuit fails in `solve_cplx`.
  Pre-existing, separate limitation: a 1-variable real pattern (1x1 matrix)
  hits a subtraction overflow inside rsparse 1.2.1's factorization, which the
  `catch_unwind` guard reports as `MatrixNonInvertible`.
- [x] **KiCad BJT model IS default inconsistency** - DONE (2026-12-26):
  `parse_bjt_model` now falls back to `Bjt0Options::default().is` (1e-16) for
  a parameter list without `is`, matching a bare model name; locked by a
  test asserting both paths produce the same `is`.
- [x] **newton_profiling necessity** - RESOLVED (2026-12-18): the module is
  production code, now behind the opt-in `profiling` feature so the default
  binary carries none of it.
- [x] **Numeric conversion helpers at the plot boundary** - DONE
  (2026-12-18): `Numeric` is an alias today but must not be assumed to be
  `f64`; the plot backend now converts explicitly with `to_plot_f64`
  (`num::ToPrimitive`) wherever Numeric data reaches plotters, and the
  helpers take `Numeric` slices.

## 🧪 Test suite quality (2026-12-21)

Goal plan with acceptance criteria: `docs/notes/test-suite-goal-plan-2026-12-21.md`.
Baseline: 948 tests, mutation score 67.5% (Dec-8), target >= 80%.
Per-module scores and evidence live in the goal plan's table; every closed
module has survivors classified in `mutation-allowlist.txt` and outcomes in
`mutants.out/<batch>/mutants.out/outcomes.json` (where the batch runner owns
the directory).

- [x] Apply the triage P0 exclusions to `.cargo/mutants.toml` with reasons - DONE (api.rs:583, plot draw_*/color/min-max, csv/raw I/O, newton internals, parse_option_value).
- [x] Close the `mos0` stamp-assembly cluster - DONE (2026-12-26): kill tests
  for evaluate/triples_from/pairs_from + LEVEL dispatch, dead
  `junction_capacitance` branch deleted, equivalents allowlisted; 78.6% -> 93.0%
  (`klu-mos0-mutation-goal-2026-12-25.md`).
- [x] Batch-runner bugs - DONE: directory args to `-f` silently matched
  nothing (`expand_files()` fix, f1b8940); Windows file-lock retries (ea2fc85).
- [x] Full-project `cargo mutants` run - EVALUATED 2026-12-26, stopped: at
  `-j 6` the full-package test suite costs ~58 s/mutant (6x a lib-only batch),
  projecting ~91 h for 5,643 mutants with ~5% spurious timeouts at the 30 s
  auto timeout; four process kills by session restarts sealed it. Per-module
  batches remain the path (see the goal plan's batch table).
- [ ] Record the per-module mutation baseline for the modules not yet
  covered: `src/sim` (everything except `ac.rs` and `newton_armijo.rs`),
  `src/frontends` (everything except kicad and spice), the HTML backend,
  `src/mcp` (everything except `session.rs`) and the crate root.
- [x] Fix no-assert tests (`src/frontends/tests/pest_parser_tests.rs`) -
  DONE (verified 2026-12-26): all 28 tests assert on the parsed `Rule`
  kinds; closed without further work.
- [ ] Wire `check-thresholds` + `check-docs` into `just check` (needs the
  protected justfile change; CI needs an outcomes artifact).
- [ ] Property-based tests for the evaluation-free hot loop (needs a
  proptest or quickcheck dev-dependency - pick one): for arbitrary
  in-bounds option sets (GP parameters, series resistances and
  capacitances stated or not), random terminal configurations (grounded
  terminals included) and random bias points, hold the invariants the
  hand pins check point-wise: the reactive-free flag provably predicts
  the skipped evaluation (a reactive-free device's AC susceptances and
  transient capacitance companions are exactly zero, so skip and no-skip
  stamps come out bit-identical), zero heap allocations per Newton stamp
  (including the resistive wrap's inner solve and 3x3 condensation),
  KCL-consistent terminal currents, the resistive drop equations closing
  at the converged internal point, and the stamped Jacobian matching
  numerical differentiation. Born 2026-12-29 from the Bjt1 boxed-builder
  allocations surviving the point-wise guards.
- [x] Clippy gate - DONE (2026-12-26): `just check`'s clippy (all-targets,
  all-features, `-D warnings -D clippy::nursery`) is green; the pre-existing
  debt (redundant `pub(crate)` in private modules, `mul_add`/`exp_m1` hints,
  dead test fns, no-assert test) was fixed, mostly via `cargo clippy --fix`.
- [x] `cargo fmt --check` drift - DONE (2026-12-26): repo-wide `cargo fmt`
  applied; `--check` is clean.

## 🔤 Parser compliance (audited 2026-12-26)

Audit of the two netlist frontends against classic SPICE (Berkeley) and
ngspice syntax. Full report: `docs/notes/parser-compliance-2026-12-26.md`
(probe harness: `reports/parser_audit/probe.py`, gitignored).

Architecture: the ngspice frontend is a preprocessor (title, comments,
continuations, `.control`, `.param`, `.options`) that delegates all
elements and models to the spice grammar - ngspice compliance =

- [ ] **Parser overhaul (explicit/less implicit; case policy):** design a
  stricter, more explicit parser despite ngspice-compat goal (explicit
  node/param definitions, fewer implicit defaults/position rules where
  ambiguous). Reconsider case-insensitivity (ngspice is case-insensitive;
  decide whether to keep a compat mode vs a stricter Splice mode). Keep
  ngspice-compat as an explicit mode, not by silent implicitness.
ngspice layer ∩ spice grammar.

### Spice parser vs classic SPICE

- [ ] Parenthesized waveform forms `EXP(...)`, `PWL(...)`, `SFFM(...)` -
  need new source models first (model parity, not syntax). The
  parenthesized forms of the existing sources landed (2026-12-26):
  `PULSE(...)`, `SIN(...)`, `STEP(...)` accept attached/detached parens
  and comma or space separators (V- and I-sources), with pairwise
  equality tests against the space form (`spice_syntax.rs`,
  `waveform_paren.cir` corpus deck).
- [x] `+` continuation lines - DONE (2026-12-26): `SpiceFrontend`
  pre-joins them before the pest parse, in the deck and in `.include`
  files, with ngspice semantics (comment continuations dropped, missing
  previous statement is a parse error). The vendor libraries load in
  their original multi-line form.
- [ ] Instance parameters: M `W=`/`L=`, D/Q/J area factor,
  `R1 1 2 RMOD 1k` (element + model name), C/L `IC=`.
- [ ] Missing elements: `B` behavioral, `E/G` `POLY(n)` and
  `VALUE={...}`, `T`/`O` transmission lines.
- [ ] Missing directives: `.nodeset`, `.lib`, `.param`, `.func`,
  `.four`, `.print/.plot`, `.tf`, `.pz`, `.sens`, `.measure`,
  `.global`; `.options` beyond gmin/rshunt/autotune (reltol/
  abstol/temp/maxiter/method exist only in the ngspice layer).
- [~] `.ic` directive (partial) - SPICE frontend parses `.ic v(node)=...` into
  `initial_conditions` IR and Splice v2 supports top-level `ic {}` (node-voltage
  MVP). Full ngspice `.ic` coverage (currents/inductors/UIC interplay) still open.
- [x] `.temp` directive - DONE (2026-12-31): standalone `.temp <value>` parsed as `SimulationOption::Temp` (ngspice frontend).
- [x] `.5` leading-dot numbers - DONE (2026-12-26): the `VALUE` rule
  accepts a leading dot (`.5`, `.1u`); locked by a unit test and the
  `leading_dot.cir` corpus deck (ngspice-compared).
- [x] `gnd` ground alias - DONE (2026-12-26): `gnd` in any case maps to
  node 0 in `frontends::get_variable` (ngspice compatible; KiCad keeps
  its net names - the mapping is not in the shared variable builder).
  Locked by a unit test and the `gnd_alias.cir` corpus deck.
- [x] `.include` paths reject `_` - DONE (2026-12-26): the path charset
  now accepts `_ - / \ : ~` (real file names, subdirectories, absolute
  Windows paths); locked by a unit test.
- [x] `MODEL_PARAM` allowlist misses real model parameters - DONE
  (2026-12-26): a catch-all `MODEL_PAR_GENERIC` rule sits at the END of
  the alternation, so unknown parameters (`XCJC`, `XTB`, CSW `IT`/`IH`,
  ...) land in the bag and are ignored by the resolvers (ngspice
  warn-and-continue); the named rules keep matching their parameters
  unchanged. The pristine BC546B card (with `XCJC`/`XTB`) loads.
- [x] V-source `SIN` frequency parses as a plain f64 - DONE (2026-12-26):
  all four sine values go through the SI-aware parser (`SIN 0 3 100k`
  works); the other waveform sources already used it. Locked by a
  pairwise-equality test (`100k` vs `100000`).

### ngspice frontend

- [ ] `{expr}` expressions not evaluated (literal `{name}` substitution
  only; `{rv*2}` hard-errors) - tracked in the Next Steps above.
- [x] `.temp` directive ignored while `.options temp=` works. - DONE
  2026-12-31: standalone `.temp <value>` is parsed as `SimulationOption::Temp`.
- [ ] `.control` command language: only op/tran/ac/dc/option mapped;
  `let/plot/print/meas/set/...` silently ignored (no output
  manipulation).
- [ ] `.step`, `.measure`, `.four`, `.func`, `.global`, `.if/.else`,
  `.save` accepted silently without effect.
- [ ] `${name}` substitution (SPICE frontend): no functional `${...}`
  substitution path is implemented; `${...}` currently fails parse as a value
  token (explicit, not silent). Decide/implement supported ngspice-compatible
  substitution semantics with focused tests (ngspice input module has separate
  `{name}`/`${name}` handling).
- [x] `.model ... CSW (it=... ih=...)` - DONE (2026-12-26): the catch-all
  `MODEL_PAR_GENERIC` rule accepts `IT`/`IH` (and every other unknown
  parameter), so `CswBundle::resolve_model` can read the
  current-controlled switch threshold from a netlist.

# Working again (fixed 2026-12-15):
test/diode_ac_simple.cir and test/zener_diode_test.cir now simulate
correctly; see the v0.6.12 changelog entry for the six fixes involved.

## 🔀 AoS -> SoA follow-ups (v0.10.0, recorded 2026-12-29)

The migration shipped in v0.10.0 (D7 met: rd-ladder-1k assembly -71.7%,
zero allocations per Newton assembly). Post-migration follow-ups - full
context in `docs/notes/aos-soa-goal-plan-2026-12-27.md` (Open items). The
first four landed in v0.10.1 (store-test hardening); the mutation-tier
decision stays open:

- [x] **Store-direct stamp-value pins** - the retired store-vs-bundle
  oracles (`models/tests/store.rs`, 28 tests) pinned the store's stamp
  functions through the bundle path; the durable replacement pins the
  store's constant/nonlinear/time-variant/AC stamp values directly
  (dispatch-style, no bundle oracle). The mutation triage scoped the
  worklist: `Elements::len`/`is_empty`/`has_nonlinear` pins, CSW
  control-branch + coupled-ownership pins, BJT guess-contribution pins,
  per-family AC stamp pins, pattern `push_*` pins, Summer/Gain/VCCS/
  Integrator stamp pins (~350 lines total).
- [x] **AC value-verification gap** (surfaced by the mutation triage) -
  no in-suite AC *value* verification exists for MOS/JFET/SW/CSW (no AC
  vendor decks for those families; the corpus AC decks are smoke-only).
  Close via new AC vendor decks (strongest) or the store-direct AC pins
  above. Diode/BJT AC are already covered by the vendor decks.
- [x] **Family-level pattern-completeness test** - the retired
  `pattern_completeness.rs` guarded the bundle `get_stamp_indices`
  declarations; the store-side invariant ("every position a family
  stamps is declared in `stamp_patterns`") deserves the same guard per
  family. Today it is covered only reactively (in-range sweeps + the
  end-to-end references).
- [x] **Bundle dispatch cleanup** (gated on the pins landing) - retire
  the cfg(test) AoS dispatch helpers (`get_constant_triples`,
  `get_time_variant_*`, `get_nonlinear_stamps`, `Stamps`,
  `triples_to_16`, `pairs2_to_4`, `is_vsource_with_name`,
  `get_vsource_value`, the bundle `triples()`/`pairs()`/`get_ac_*`
  methods) plus `dispatch_coverage.rs`. Production no longer calls any
  of them; they survive only as test targets.
- [ ] **Mutation tiers - reinstatement decision** (descoped 2026-12-29)
  - if reinstated: the store-batch triage is done (worklist above); the
    sim-core / frontends-core / models-core / frontend-spice / api
    batches have never run. Tier batches live in
    `scripts/mutants_batch.py`; results accumulate in `mutants.out/`.

Not todos (decided): the deck-order `Element` view projection is
dropped (the construction-type role is the confirmed interpretation of
the read-only-view criterion); `resolve_variables` stays for the public
API construction path.
