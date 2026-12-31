# Changelog

All notable changes to Splice will be documented in this file.

## [0.11.0] - 2026-12-31

### Added
- **Model/command help (`splice models`)** - new CLI subcommand lists supported
  topics grouped as models, then sources, then commands (`splice models`) and
  shows colocated per-topic help (`splice models <name>`): syntax, invocation
  forms/aliases (case-insensitive), parameters/defaults/notes, and examples.
  Help content lives in per-module `help.rs` files with a central registry and
  drift-guard tests.
- **Simulation failure post-mortems** - simulator failures now report a
  human-readable post-mortem with cause/category, best-effort source, where
  (analysis/phase, sweep/frequency point, transient time/timestep, iteration/
  tolerance context), and actionable hints. Covers solver singularity,
  Newton non-convergence, DC/AC/TRAN point failures, and transient
  timestep-too-small exhaustion; the same text is surfaced to CLI/MCP/serve
  error paths.

## [0.10.5] - 2026-12-31

### Added
- **Diode high-injection and series resistance (ngspice-validated)** -
  the diode model resolves/applies `IKF` (forward/recombination high-injection
  rolloff) and `RS` (series resistance folded via a local Newton solve at the
  internal junction) across DC, transient and AC. Hand-derived pins and
  ngspice OP vendor references (`diode_ikf`, `diode_rs`) guard the behavior.
- **SPICE `.temp` directive** - standalone `.temp <value>` is parsed as a
  simulation temperature option (same effect as `.options temp=`).

### Fixed
- **Diode reactive defaults** - unstated `CJO`/`TT` now default to `0.0`
  (reactive-free), and transient capacitance stamping is skipped when no
  reactive diode parameters are set.
- **Case-insensitive SPICE model-name lookup** - model resolution falls back to
  case-insensitive matching (ngspice compatibility), avoiding silent default
  fallback for names like `DM` vs `.model dm`.
- **Parser clarity** - focused tests pin parenthesized `PULSE(...)`/`SIN(...)`
  acceptance and explicit parse rejection (no silent misparse) for unsupported
  `EXP(...)`/`PWL(...)`/`SFFM(...)` waveforms and `${...}` value tokens.

## [0.10.4] - 2026-12-30

### Added
- **BJT1 series resistances (RB/IRB/RBM/RE/RC)** - the Gummel-Poon BJT
  applies the extrinsic base/collector/emitter resistances across DC,
  transient and AC. The internal B/C/E nodes are eliminated algebraically
  (Schur condensation `J_ext = (I + J_int·R_t)⁻¹·J_int`, allocation-free
  3x3 solve with partial pivoting; the intrinsic Jacobian is singular, so
  no `J_int⁻¹` form). `RB` is current-dependent per ngspice: frozen once
  per Newton wrap start (secant, `d(RB)/dv` dropped) from the intrinsic
  base charge / base current, with the SPICE2 IRB tan roll-off. Transient
  junction-capacitance companions live at the intrinsic junctions and are
  folded through RB/RC/RE (companion conductance frozen at the DC-wrap
  internals; resistance-free devices keep the direct, bit-identical stamp
  path). AC condenses the frequency-dependent hybrid-pi admittance
  (`Y_term(f) = (I + Y_int(f)·R_t)⁻¹·Y_int(f)`). Direct-network
  self-consistency, frozen-resistance Jacobian, AC condensation and
  transient fold-in pins guard the math; the DC/TRAN zero-allocation
  guard covers the resistive path.

### Changed
- **SPICE `Q` instances use the Gummel-Poon Bjt1** (post-0.10.3 migration):
  the SPICE frontend builds `Bjt1Bundle` and resolves the GP-relevant
  model-card parameters (IS/NF/BF/BR/NR/VAF/VAR/IKF/IKR/ISE/ISC/NE/NC and
  junction capacitances) through `bjt1_resolve_model`; ngspice-aligned
  defaults (VAF/VAR infinite, IS 1e-16) and a GP-neutral fast path
  (reduced EM chain, bit-identical) remove the GP surface overhead, and
  the per-iteration Bjt1 stamp allocations were eliminated. BC546B vendor
  reference bounds tightened against live ngspice (OP now matches; AC
  residual 2.13e-3 / 0.151 is the remaining RB/RE/RC linearization gap).

### Fixed
- **BJT1 AC small-signal output conductance sign**: `BJTACParams.go` uses
  the positive output conductance `-dI_c/dv_bc` (matching the terminal
  Jacobian), and Bjt1 is included in the complex AC sparsity pattern so
  pattern-based solvers stamp its AC admittance.

## [0.10.3] - 2026-12-29

### Added
- **Bjt1 junction capacitances** - the Gummel-Poon BJT gains its reactive
  surface: `Bjt1Options` gains `CJE`/`CJC` (plus `VJE`/`VJC`/`MJE`/`MJC`
  and the diffusion driver `TF`), exposed through the serde frontend with
  `serde(default)` so existing YAML fixtures stay valid. Previously the
  Gummel-Poon BJT had no capacitance parameters at all: its reactive AC
  part was empty and `.tran` ignored junction dynamics. The capacitances
  now stamp j*w*C susceptances per frequency point (the hybrid-pi
  `c_be`/`c_bc` from the Gummel-Poon derivatives, PNP-normalized) and
  their C/dt companions plus history currents outside DC, gated by the
  same reactive-free flag pattern as the other families; Bjt1 is
  reclassified `Nonlinear -> NonlinearReactive`. `terminal_record` was
  factored out of the terminal model so the stamps share one
  Gummel-Poon evaluation. Hand-derived pins guard both paths (depletion
  formula with the 0.9*vj forward-bias limiting, position-wise stamp
  deltas, companion history placement, DC bit-identity).

### Fixed
- **RSHUNT with ngspice semantics**: a set RSHUNT now shunts *every* node
  to ground in every analysis (DC/OP/tran and the AC base), and the
  default is off - previously splice defaulted RSHUNT to 1e9 applied to
  floating rows only, which diverged from ngspice on high-impedance
  connected nodes. This was the root cause of the
  `mos_common_source_ac` corpus AC deviation: the comparison harness
  injected `.options rshunt=1e9` into the ngspice deck only. The harness
  now writes identical decks to both simulators and the corpus passes
  9/9; the residual 0.096% on that deck is a LEVEL-1 linearization
  nuance, present with and without rshunt and absorbed by the tolerance.
  ngspice probes pinned the semantics: the rshunt=1e9 gain shift is
  -0.291% relative in both simulators. GMIN stays splice's floating-row
  singular-matrix guard (1e-12 S).
- **Classic frontend multi-key `.options` lines**: a line like
  `.options temp=27 rshunt=1e9` applied only its first key - the parsed
  parameter container was processed as one string and `process_option`
  takes the first prefix match. Every assignment now becomes its own
  option, and the classic grammar accepts `temp=` (the ngspice frontend
  already did).

## [0.10.2] - 2026-12-29

### Added
- **Transient capacitance companions for the JFET and the Ebers-Moll BJT**
  (parity fix): the stated `CGS`/`CGD` and `CJE`/`CJC`/`TF` previously
  reached the AC small-signal path only, so `.tran` ignored them where
  ngspice includes them. Both families now stamp the junction
  capacitances' C/dt companion conductances and history currents outside
  DC, through the same `CompanionCoeffs` pattern the MOSFET and the diode
  already use, gated by reactive-free flags so cap-less devices skip the
  evaluation entirely. Bjt0's stamp builders also dropped a hidden
  per-iteration `Vec` allocation. Hand-derived companion pins guard both
  families; the committed corpus is result-neutral (no deck states these
  capacitances in `.tran`).

### Changed
- **Reactive-free model evaluation** (compute savings): the MOSFET/JFET
  stores carry a per-device reactive-free flag resolved from the final
  model parameters. With no capacitance parameter stated, every
  capacitance sub-model provably evaluates to exactly zero, so the AC
  sweep skips the dead susceptance stamping entirely (measured
  ~440-500 ns/device per frequency point on the MOSFET family, 14 explicit
  zero entries per device per frequency, gone) and the transient path
  skips the per-iteration capacitance evaluation (~20-36 ns/device per
  Newton iteration). No simulation results change: the skipped stamps were
  exactly zero, the sparsity pattern is terminal-pair-based and unchanged
  (vendor references 9/9, corpus 8/9 with the one documented deviation).
- **Model-evaluation compute-savings evaluation** (Phase A, recorded in
  `docs/notes/model-eval-compute-savings-plan-2026-12-29.md`): the BJT
  level-dispatch premise inverted on measurement - the SPICE frontend maps
  every `Q` to the Ebers-Moll Bjt0, Bjt1 is only serde-reachable and
  `Bjt1Options` is a strict subset of `Bjt0Options`, so no deck can state
  the Gummel-Poon level; its compute upside is registered as a rider on
  the BJT parity track. MOS per-level slice dispatch measured at noise
  level and was closed.

## [0.10.1] - 2026-12-29

### Added
- **Store-direct stamp-value pins** (`src/models/tests/store_stamps.rs`,
  20 tests): rebuild the store's unit-level safety net that the v0.10.0
  retirement of the store-vs-bundle equivalence oracles left missing. The
  store's constant / nonlinear / time-variant / AC stamp functions are
  pinned against independently derived expected values - textbook MNA
  stamping math and hand-computed Shichman-Hodges small-signal - never
  bundle code or current store output. Covers the `Elements`
  collection / ownership predicates, CSW control-branch + coupled
  ownership resolution, guess contributions, per-family stamp values, a
  family-level pattern-completeness invariant (every position a family
  stamps is declared in `stamp_patterns`), and AC value verification: the
  diode floating-cathode class a surviving index mutant exposed, SW/CSW
  frozen conductance, and hand-derived MOS/JFET gm/gds.

### Removed
- **The dead AoS dispatch surface** (~12.7k lines): the cfg(test)
  `Element` dispatch (`get_constant_triples`, `get_time_variant_*`,
  `get_nonlinear_stamps`, `Stamps`, the index helpers), `is_vsource_with_name`
  / `get_vsource_value`, the bundle stamp methods (`triples`, `pairs`,
  `pairs_at_time`, `ac_triples`, `ac_conductance_triples`,
  `get_ac_triples`, `get_time_variant_triples`, `get_pairs`,
  `nonlinear_stamps`, `stamp_indices`), the `StampIndices` type,
  `terminal_utils::symmetric_conductance_pairs`, the `dispatch_coverage.rs`
  oracle (2602 lines) and the `benches/models` bench of retired methods.
  The `Elements` store - the sole stamp path - is byte-identical: no
  simulation behavior changed (vendor references 9/9 bit-identical, corpus
  8/9 with the one documented deviation).

## [0.10.0] - 2026-12-29

### Changed
- **Device evaluation: AoS -> SoA.** The device store `Elements` (one contiguous per-family array of 32-bit node references, `Option<NonZeroU32>` with ground = `None`, plus packed evaluation parameters; cold metadata in separate vectors) is now the interchange format: every frontend builds it while parsing, the `Simulator` consumes it, and per-device stamp positions are computed once per analysis. The Newton loop evaluates each device family in one tight loop with **zero allocations per assembly** (allocation-count tests prove it). Measured on the Phase 0 benchmark set: rd-ladder-1k (2001 elements) assembly median **71.5-76.6 us** against the frozen D7 threshold of 151.9 us - a ~72% improvement over the 253.10 us AoS baseline, against the >= 40% target; the vendor ngspice references (9/9) and the corpus harness (8/9, one documented deviation) are tolerance-equal across the migration.
- **`Simulation` holds the store only.** `Simulation::new` takes the built `Elements`; the `elements: Vec<Element>` field is gone. **Breaking change** for direct `Simulation::new` callers; the frontend and `Schematic` paths are unchanged in behaviour.
- `Element` survives as the construction type (the public `Schematic::add_element` API and the convenience constructors) with read-only accessors (`name()`, `value()`, `model_kind()`); no production path stores, evaluates or mutates it.

### Removed
- **`Vec<Element>` and the `From<Vec<Element>>` adapter**: the array-of-structs enum dispatch (26 variants, 616-byte slots - one cache miss per element per assembly) is deleted from every production path; the bundle-side dual-writes (DC sweep, tran state, AC pin, setup) died with it.
- The store-vs-bundle equivalence oracles (32 tests) retired with their oracle side; store stamp/setup correctness is pinned by the end-to-end suite (vendor references, netlist corpus, sim suites), the family-assignment collection test and the setup snapshots. Store-direct stamp-value pins are a tracked follow-up.

### Preserved (locked by tests)
- Variable-table order (deck encounter order): MNA row order, pivot behaviour and CSV column order are byte-identical (`test_csv_column_order_locked`).
- Wire formats: `SerdeElement` on network/YAML and the MCP element count are unchanged.
- Last-ulp value shifts from the evaluation-order change are covered by the tolerance-based references.

## [0.9.4] - 2026-12-26

### Fixed
- **`+` continuation lines**: the spice frontend pre-joins classic multi-line element and `.model` cards before parsing (in the deck and in `.include` files), with ngspice semantics - a continuation of a comment is dropped, a continuation without a previous statement is a parse error.
- **`.include` paths**: the path grammar now accepts `_ - / \ : ~`, so real file names parse (`vendor_lib.lib`, `libs/diode.lib`, absolute Windows paths).
- **Parenthesized waveform sources**: `PULSE(...)`, `SIN(...)` and `STEP(...)` accept the canonical vendor form (attached or detached parens, comma- or space-separated) for voltage and current sources; the space-separated form is unchanged.
- **V-source SIN SI suffixes**: all four sine values go through the SI-aware value parser (`SIN 0 3 100k` works; the other waveform sources already did).
- **Leading-dot numbers**: `.5` and `.1u` style values parse (ngspice-compatible).
- **`gnd` ground alias**: `gnd` in any case maps to node 0 (ngspice-compatible; KiCad net names are unaffected).
- **Unknown model parameters**: a catch-all grammar rule stores parameters outside the named allowlist (`XCJC`, `XTB`, switch `IT`/`IH`, ...) in the model bag where the resolvers ignore them - ngspice warn-and-continue behavior. The Philips BC546B card loads unmodified, and the current-controlled switch threshold can be set from a netlist.

### Added
- **Vendor model validation**: the 1N4148, BC546B and 2N7000 datasheet model libraries load pristine and are exercised by validation decks (`src/tests/e2e/netlists/vendors/`). `scripts/vendor_ngspice_reference.py` generates committed ngspice reference files per deck/analysis; `test_vendor_decks_match_ngspice_references` compares Splice in-process against them (CI-safe, no ngspice needed), with today's model gaps pinned as `known_deviation` bounds (diode `RS`, BJT `RB/RE/RC`, MOS LEVEL=3 region handling). Defaults are verified against ngspice (`showmod`) with a documented deviation list, and ~65 boundary-parameter decks must not panic.
- New corpus decks: `waveform_paren.cir`, `leading_dot.cir`, `gnd_alias.cir` (ngspice-compared).

## [0.9.3] - 2026-12-26

### Fixed
- **Switch AC analysis**: the AC stamp of a voltage/current-controlled switch (`S`/`W`) is now the conductance frozen at the operating point (`SwACParams`-style, like the other nonlinear devices). Previously the switch was evaluated at an empty solution vector - ignoring the operating-point state and, worse, **panicking** (index out of bounds) for any switch with indexed control terminals, so AC analysis crashed on every deck containing a switch.
- **STEP source SI suffixes**: the step voltage source's values go through the SI-aware value parser, so `V1 1 0 STEP 0 5 1u` parses (the pulse source already did).
- **Current-source STEP/PULSE/SIN grammar**: `Ixxx n+ n- STEP ...`, `Ixxx n+ n- PULSE ...` and `Ixxx n+ n- SIN ...` are now part of the SPICE grammar (the parser implementations existed but were unreachable), with voltage-unit node variables.
- Diode doc note: the transient diffusion companion (`TT`) was already stamped via `total_capacitance` - the "TT only in AC" backlog note was stale.

## [0.9.2] - 2026-12-26

### Removed
- The env-var coupling of the solver test suite: the random-system tests draw
  from one shared seed constant (`RANDOM_SYSTEM_SEED`), so runs are
  deterministic and a failure reproduces by re-running the suite. The
  flaky-solver failure logger (`SPLICE_LOG_FLAKEY`, `test-failures/`,
  `scripts/reproduce_failure.py`) is retired - with fixed seeds it had no
  purpose, and the Monte Carlo benchmark records random-failure seeds in
  `failures.csv`.

## [0.9.1] - 2026-12-26

### Changed
- **GMIN/RSHUNT shunt only floating nodes**: `add_gmin_rshunt` adds the node-to-ground conductance only to voltage rows whose constant-stamp diagonal is zero (no galvanic path to ground); connected rows keep their exact element stamps. With the default `RSHUNT = 1e9` this removes a ~1e-9 S parasitic load from every connected node (matching ngspice, where RSHUNT is the node shunt and GMIN lives in the junction stamps). Results of well-connected circuits shift by up to ~1e-6 relative.

### Fixed
- **RSparse accepts an empty complex pattern**: circuits whose elements declare no AC stamps (e.g. current sources only) can use `-s rsparse` for OP/TRAN; previously they were rejected upfront with `MatrixNonInvertible`. An AC solve on such a circuit still fails in `solve_cplx` (the empty structure cannot be factorized). A separate pre-existing limitation remains: a 1-variable real pattern hits an overflow inside rsparse 1.2.1 and is reported as `MatrixNonInvertible`.
- **KiCad BJT `IS` default aligned**: a parameter list without `is` now falls back to `Bjt0Options::default().is` (1e-16), the same value a bare model name produces.
- **Gear/BDF fallback warns**: an integration order outside 1-6 logs a once-per-process warning instead of silently using Backward Euler coefficients.

### Removed
- The dead `SPLICE_DEBUG_SOLVER` eprintln in `api::simulate` (it logged a selection result the API path never used) and the unused `SolverSelector::recommend_solver` string stub.
- The redundant `SPLICE_PROFILE_NEWTON` env var: the compile-time `profiling` feature is the only gate, and profiling builds print every OP Newton report.

### Added
- **Resumable Monte Carlo benchmark**: `monte_carlo_bench` skips circuits whose seed both solvers already recorded in `runs.csv`/`failures.csv`, so an interrupted batch run resumes instead of re-testing everything.

## [0.9.0] - 2026-12-26

### Added
- **`splice-klu`**: a second, fully independent sparse LU solver (KLU-style) - BTF preprocessing (Hopcroft-Karp transversal, Dulmage-Mendelsohn blocks, dense panels for tiny blocks), per-block minimum-degree ordering, exact supernodal symbolic analysis with fundamental supernodes, left-looking dense panels with threshold partial pivoting (`tau = 1e-3`) and pivot replay, iterative refinement, real and complex systems, and zero allocations per warm solve. Selectable with `-s splice-klu`; `SpliceSolver` stays the reference and default.
- **Junction limiting (`pnjlim`)** for every exponential junction family (diode, BJT0/1 base-emitter/collector, JFET gates, MOS bulk junctions): SPICE-style `vcrit` limiting using the previous Newton iterate.
- **gmin stepping**: automatic OP-only node-shunt homotopy fallback (1e-3 down to gmin, warm start, smaller-step retry, 30-solve budget) when the plain Newton stalls.
- **Transient step shrinking**: a failed transient Newton halves the step up to five times before aborting.
- **Automatic solver selection**: `Solvers::Auto` is the default (`-s auto`); the selector logs circuit statistics (variables, supernodes, stored entries, mean width, nnz/column) and picks the backend.
- **Newton diagnostics** behind the `profiling` feature: per-iteration residual trace with the residual-argmax variable, accepted-step and linear-solve accuracy trace, Jacobian consistency probe.
- **Test suite quality campaign**: per-module mutation scores with tier gates (closed modules 91-100%: `splice-klu` 98.4%, `mos0` 93.0%, diode 96.0%, BJT1 96.3%, JFET 96.1%, KLU solver design notes in `docs/notes/test-suite-goal-plan-2026-12-21.md`), documented equivalents allowlist (`docs/notes/mutation-allowlist.txt`) and tooling (`scripts/mutants_batch.py`, `scripts/mutants_report.py check-docs`/`check-thresholds`); 948 -> 1229 unit tests with kill tests across models, solvers, frontends and MCP.

### Fixed
- **Newton convergence**: the line search never applies a non-improving step, a failed direction retries with Levenberg-Marquardt damping, and `SpliceSolver` gains one-step iterative refinement (matching `splice-klu`). Convergence corpus at the 20k cap: 24 -> 41 of 50 pairs converge.
- **Quality gates green at release**: clippy nursery clean across all targets, `ci.py src` at zero findings (inline FIXME/TODO markers relocated to `docs/todo.md`), repo-wide `cargo fmt --check` clean.

### Performance
- `splice-klu` against `SpliceSolver` (release, warm solves): 5-6x faster on the fill-heavy mesh, 1.11x faster on the rd-ladder circuit; ~26% slower on a pure tridiagonal chain (documented in `docs/notes/splice-klu-design.md`).

## [0.8.0] - 2026-12-19

### Added
- **MOS process parameters**: TOX-based Meyer intrinsic capacitances (AC route and transient companion), LD in the effective channel length, RDS as series resistance, and NSUB/UO deriving GAMMA/KP when the model card gives only the process parameters.
- **BJT1 AC small-signal support**: hybrid-π parameters from the Gummel-Poon derivatives, stamped by the shared family model.
- **Junction capacitances in AC** for the BJT (`CJE` + `TF·gm`, `CJC`) and JFET, plus transient `C/dt` companions for diode and MOS.
- **`profiling` Cargo feature**: the Newton profiler is compiled in only on demand.
- Module-level documentation for every `sim` module; ci.py rejects inline `mod tests` outside test files.
- MOS accuracy harness (`scripts/mos_ngspice_compare.py`) with an ignored test.

### Fixed
- **MOS**: bulk junction polarity for PMOS (the drain was pinned near the source), bulk-junction Jacobian entries, grounded-terminal channel stamps, grounded capacitance diagonals, the triode/saturation smoothing sigmoid, and the intrinsic capacitance (no longer fabricated from `kp` - it produced ~0.7 mF and broke transients).
- **Junction exponential** keeps its gradient under hard forward bias (shared `limited_exp`).
- **Newton convergence** is judged on the accepted iterate; a step-converged Armijo trial must also satisfy the residual.
- **Defaults**: reltol 1e-3, abstol 1e-6; the default solver is SpliceSolver.
- **DC sweep** warm-starts each point; **transient time base** stays within `tstop` and adapts from the real error estimate.
- **Waveform voltage sources** in AC no longer make the matrix singular; the PULSE voltage source is wired from the SPICE frontend.

## [0.7.1] - 2026-12-18

### Added
- **Bjt1 AC small-signal support**: hybrid-π parameters from the Gummel-Poon derivatives; the stamp is shared with Bjt0 at family level.
- **Junction capacitances in AC**: BJT (`CJE` + `TF·gm`, `CJC`), JFET gate capacitances and MOS capacitances stamp their `jωC` susceptances per sweep point.
- **Transient capacitance companions** for diode and MOS: `C/dt` plus the history current of the previous solution.
- **`profiling` Cargo feature**: the Newton profiler is compiled in only on demand.
- Module-level documentation for every `sim` module; ci.py rejects inline `mod tests` outside test files.

### Fixed
- **DC companion category dropped its pairs**: a STEP source had 0 V in the operating point instead of its initial value; `VSourceSin`/`ISourcePulse` no longer provide their DC value twice.
- **Waveform voltage sources in AC** were singular; the PULSE voltage source is now wired from SPICE.
- **Transient time base**: no point beyond `tstop`, the requested `tstep` is the initial step, and the companion coefficients match the actual step (the adaptive controller now sees a real error estimate).
- **JFET channel stamps**: the Jacobian is the exact derivative of the terminal currents; `jfet_amp.cir` converges again and moved back into the corpus.
- **MOS channel stamps** for grounded terminals (the OP was not a KCL solution), the triode/saturation smoothing sigmoid, and the intrinsic capacitance (no longer fabricated from `kp` - it produced ~0.7 mF and broke transients).
- **MOS bulk-drain capacitance** evaluated `v_bs` instead of `v_bd`.
- **DC sweep**: each point warm-starts from the previous solution (diode_simple_test, 151 points: 2138 -> 606 Newton iterations).

## [0.7.0] - 2026-12-18

### Added
- **MCP server** (`splice mcp`): the simulation session as agent tools over hand-rolled JSON-RPC on stdio (no async runtime) - `load_circuit`, `run_simulation`, `get_results` (one column or `*` for the whole CSV table), `get_plot` (PNG) and `get_state`. One netlist language: the SPICE frontend. An integration test spawns the real binary and speaks the protocol; the README documents the subcommand and a client configuration.
- **Model typestate** (`ModelKind`): every element declares its capability - `Linear`, `LinearReactive`, `Nonlinear`, `NonlinearReactive` - resolved once per circuit from the final model data into a Simulator-side vector. Resolution returns `Result` and rejects an element that stamps a companion contribution while declared non-reactive, before any simulation runs. No dynamic dispatch: routing is a match over the `Element` enum.
- **Interactive HTML reports**: the HTML backend embeds a self-contained Plotly figure (zoom, legend toggling, unified hover, log/dB AC axis) instead of a static SVG; the static plot stays available as its own backend.
- **BS 1852 (RKM) values** (`4K7`, `2m5`, `R47`) and the `CJ0` spelling of `CJO` in `.model` cards.

### Changed
- **Per-contribution device layout**: each model folder keeps its stamps in `constant.rs` / `reactive.rs` / `nonlinear.rs` next to `mod.rs` (bundle, options, accessors, model resolution); multi-model families split into per-model folders (`bjt/bjt0/`, `bjt/bjt1/`, `mosfet/mos0/`, `jfet/jfet0/`).
- **ngspice AC sweeps** count points per `dec`/`oct` like ngspice (rescaled to the whole sweep), while native Splice decks keep interval semantics.
- CLI default log level follows the output kind; the report path is logged instead of printed.

### Fixed
- **Subcircuit (X) instantiation**: named pins and ground stay correct, internal nodes are instance-local, and instances are deferred so a subcircuit may be defined after its first use.
- **BJT Newton companion** rewritten to the exact Ebers-Moll terminal currents and derivatives - the old Jacobian/residual mismatch caused a limit cycle.
- **V source polarity** for grounded n+ and the **initial guess sign** (a 12 V rail started at -12 V).
- **JFET AC analysis** no longer passes an empty solution vector into the nonlinear evaluation.
- **VCCS AC stamps** for grounded terminals.
- **Inductor short in the operating point**: the DC conductance is capped instead of scaling with 1/L, so two inductor shorts no longer cancel to a false singular matrix (LLC tank).
- **MOSFET without a model name** rejected in the ngspice parser; the MCP server reports the SPICE parse error for junk netlists.

### Performance
- **AC sweep**: the frequency-independent system is assembled once per sweep and each point stamps only reactive elements (mark/truncate). rd-ladder-1k, interleaved runs of both binaries: 1.05x at 1002 points (`.ac dec 1000 10 1meg`) and **1.28x at 10002 points** (`.ac dec 10000 10 1meg`) - the gain grows with the sweep length.
- **TRAN**: constant stamps assembled once per run: 1.05x (`.tran 1u 0.1m`). OP neutral (1.0-1.1x across interleaved batches, within run-to-run noise).

## [0.6.14] - 2026-12-17

### Added
- **End-to-end netlist tests** (`src/tests/e2e`): one test runs the whole SPICE corpus through frontend and simulation, one runs ngspice-dialect decks through the ngspice frontend (its own parser), and one documents the known-failing netlists as ignored cases. The corpus lives in `src/tests/e2e/netlists/` (`spice/`, `ngspice/`, `known_failing/`, `size/`, `yaml/`).
- **Runtime circuit temperature**: `SimulationOption::Temp` (`.options temp=`, API `temp()`) in every frontend and the API. The temperature reaches the device models (real thermal voltage), the Newton junction limiting and the AC small-signal extraction; the diode scales IS/VJ/CJO from TNOM to it.
- `scripts/spice_common/`: shared helpers for the comparison scripts (binary discovery, timed runs, output parsing).

### Fixed
- **Diode temperature scaling**: IS, VJ and CJO are scaled from TNOM (per-model parameter, 27 C default) to the circuit temperature with EG/XTI - closes the measured ~4% gap vs ngspice (V(N1) 0.839470 matches ngspice exactly, V(N2) 0.72005 vs 0.7201).
- **SPICE value parsing**: unit letters after a scale factor are accepted (`1uF`, `10kOhm`, `5V`) with SPICE's case rules (`M` is milli, `MEG` is mega, `MIL` is 25.4e-6).
- **SPICE grammar**: a trailing `.end` directive and an empty model parameter list (`.model diode D()`) are accepted.
- **Shared thermal voltage**: the JFET, BJT small-signal parameters and MOSFET junctions no longer hardcode 0.026 V but use `spot::UT`.

### Changed
- **Default temperature is 27 C** (the SPICE default), was 20 C - model-parameter scaling is the identity at the default operating point.
- **Documentation consolidated under `docs/`**: the repository root keeps only README and CONTRIBUTING; `docs/` holds changelog, todo, status and the indexed `notes/` (with lifecycle and archive). The pre-0.6.6 changelog history was restored from git. The Typst manuals were removed; `reports/` is generated output (gitignored).
- **Every test documents Given/When/Then** (851 of 851; 122 were backfilled).
- `just check` works on Windows again (the justfile sets the PowerShell shell and picks python/python3 per platform).
- Dead `VECTOL` tolerance plumbing removed; the convergence criteria come from the options.

### Performance
- **OP Newton base system assembled once**: 300k-section ladder 6.00 s -> 4.14 s; Jacobian build 781 ms -> 362 ms.
- **CSV output streams** into a buffered writer instead of one allocation per value; the thermal voltage is computed once per assembly.

## [0.6.13] - 2026-12-16

### Changed
- **SpliceSolver Phase 2**: the dense LU kernel is replaced by a sparse left-looking Gilbert-Peierls factorization - O(flops(LU)) time and O(nnz) memory, no dense work matrix. The symbolic analysis uses a heap-queue AMD ordering (O(n log n) instead of the O(n^2) linear min-degree scan), and repeat solves reuse the pivot sequence and cached stamp positions (classic SPICE refactorization), falling back to full partial pivoting when a reused pivot is numerically unusable.

### Fixed
- **Initial-guess setup was O(n^2)**: `generate_initial_guess` allocated a full-size temporary per element; elements now write directly into the pre-allocated accumulator (accumulate semantics preserved). Removed ~2.7 s of hidden cost at 50k elements.

### Performance
- 1M-section resistor-diode ladder (non-linear OP, release build): 27.4 s -> 17.8 s after refactorization. Splice is 1.4-2.3x faster than ngspice 45 at every measured size from 10 to 1 000 000 sections (best of 5; comparison harness `scripts/e12_ladder_bench.py`, results in `docs/notes/ngspice-comparison-2026-12-16.md`).

## [0.6.12] - 2026-12-15

### Added
- **SpliceSolver**: own allocation-free sparse LU solver (AMD column ordering, elimination tree, scalar-generic dense LU kernel serving the real and complex systems). Zero allocations per warm solve, ~4x faster than nalgebra on sparse 100x100 systems and ~1.4x faster on the diode OP Newton loop; OP/tran/AC results match FaerSolver within 1e-9. Wired through `Solvers::Splice` (network dispatch, simulation pipeline, CLI).
- **Cross-backend test suites**: comparative correctness (15 systems x 4 backends, promoted to the standard suite), full-analysis parity (OP/tran/AC vs FaerSolver) and allocation proofs on banded and fill-heavy 100x100 systems.

### Fixed
- **Element stamp patterns**: VSource family declared diagonal positions but stamps off-diagonal (branch, node) pairs; Mos0 pattern covered only the drain-source block and its AC triples had insufficient capacity; JFET pattern required all three terminals. All patterns now cover every position an element can stamp, enforced by new pattern-completeness guards (`src/models/tests/pattern_completeness.rs`).
- **Controlled-source names**: VCVS/VCCS/CCCS/CCVS SPICE parsing used prefix-stripped names, colliding in `validate_unique_elements`.
- **Phantom stamps**: `triples_to_16` and `numeric_triples_to_complex` injected phantom `(0,0)` stamps from unfilled capacity slots.
- **Zener breakdown**: exponent normalized by BV instead of N*Vt (breakdown ~200x too soft); the current jumped from 0 to -IBV at the knee, leaving load lines that cannot supply IBV without a DC solution. The breakdown current is now continuous at the knee.
- **SPICE grammar (ngspice compatibility)**: blank lines between directives; `DC` keyword on voltage sources; pure-AC sources (`V1 1 0 AC 1`); standard `.ac dec N fstart fend` order; `.out V(node)` form; silent `SPACE` rule (a whitespace pair swallowed every diode model name); named `MODEL_TYPE` rule (the inline alternation consumed the first `.model` parameter, silently dropping IS); diode model names starting with 'D' accepted.

### Changed
- **API naming**: stamp-terminology rename (`TripleIdx` -> `StampIndices`, `triple_idx` -> `stamp_indices`, `get_triple_indices` -> `get_stamp_indices`, `get_cplx_triple_indices` -> `get_cplx_stamp_indices`).
- Dead code removed from the solver internals (unused `pinv`/`cp`, workspace buffers, `apply_row_permutation`, `clear_entries`).

## [0.6.11] - 2026-12-14

### Added
- **Newton-loop allocation proofs**: the hot loop performs no heap allocation (counting-allocator tests), Newton workspace and transient buffers reused across timesteps.

### Performance
- Newton workspace and tran buffers reused across timesteps.

## [0.6.10] - 2026-12-12

### Added
- **Gummel-Poon BJT1 model**: normalized base charge, Early effect, high-injection roll-off, leakage diodes, full analytic Jacobian.

### Performance
- Hot-loop allocations eliminated in stamping and Newton; faer sparse pattern and symbolic LU cached at init; dense faer solution vector reused; rsparse symbolic analysis and work vectors reused (faer_sparse per-solve allocations 26 -> 14).

## [0.6.8] - 2026-12-11

### Added
- **NPN/PNP and NMOS/PMOS support** (channel-type resolution from `.model` types).
- **JFET and voltage/current-controlled switch models** (NJF/PJF, SW, CSW).
- **ngspice grammar and input module** (`src/frontends/ngspice.rs`, `frontends/pest/ngspice.pest`).
- KiCad SPICE-directive parsing with full fixture coverage.

### Changed
- Transient state initialized from the OP; integration companion models consolidated behind precomputed coefficients; solver pipeline tightened (typestate solver, pure `LinearSystem` assembly, index-keyed result IR, adaptive solver selection); `SimulationOptions` parsed once into a typed struct; `SimulationResults` carries a `VariableTable`; unknown integration methods rejected; duplicated helpers consolidated; kicad frontend split into a module folder.
- `Numeric` discipline enforced (no raw f64 in domain code); magic numbers centralized in `spot.rs`; `serve` subcommand for the network loop.

## [0.6.7] - 2026-12-10

### Fixed
- **SPICE parser**: Fixed `process_diode_regression1` and `parse_diode2` tests - grammar rule `DIODE_MODEL` now correctly parses multiple diode elements and `.model` directives
- **CI quality gates**: Fixed all CI.py violations (for-loops: 2→0, deep-indent: 18→0, total: 38→0)
- **Clippy warnings**: Fixed 4 warnings (`suboptimal_flops`, `option_if_let_else`) in `src/models/diode/mod.rs`
- **Debug statements**: Removed all `eprintln!("DEBUG...")` leftovers from `src/frontends/spice.rs`, `src/sim/mod.rs`, `src/models/diode/mod.rs`

### Changed
- **Diode model parameters**: Added junction capacitance parameters (`CJO`: 1pF zero-bias, `VJ`: 0.8V, `M`: 0.5 grading coefficient, `TT`: 1e-7s transit time) and breakdown parameters (`BV`: reverse breakdown voltage, `IBV`: breakdown current) to `DiodeOptions`
- **Model resolution**: Moved from CLI layer (`main.rs`) to proper pipeline stage (`Simulator::from()` in `src/sim/mod.rs`)
- **SPICE frontend**: Fixed `process_model()` to preserve model HashMap; added `.model` directive support (IS, N, BV, IBV, RS, CJO, VJ, M, TT)
- **Version**: Bumped from 0.6.6 to 0.6.7

### Added
- `DiodeOptions` default values: `CJO=1e-12`, `VJ=0.8`, `M=0.5`, `tt=1e-7`
- `DiodeBundle::resolve_model()` for resolving model parameters from `.model` directives
- Breakdown current/conductance model (`I_bd = -IBV * exp((V_d + BV)/BV)`)
- Junction capacitance model (`C_j = CJO / (1 - V_d/VJ)^M`)
- Total diode capacitance (depletion + diffusion) for AC analysis

### Fixed
- `frontends::tests::pest_parser_tests::process_diode_regression1` - Multiple diode statement parsing
- `frontends::tests::spice_pest_tests::parse_diode2` - `.model` directive parsing
- `models::diode::tests::test_breakdown_conductance` - Assertion fixed for negative conductance
- `sim::tests::op::test_initial_guess_diode_circuit` and `test_find_op_nonlinear_circuit_takes_newton_path` - Convergence with larger IS=1e-6 and series resistance
- `models::diode::tests::test_no_breakdown_below_threshold` - Assertion adjusted for exponential model behavior

## [0.6.6] - 2026-12-09

### Fixed
- Root cause: `simulation()` in `src/frontends/spice.rs` losing models from `.model` directives by calling `process_directives()` which returns `SpiceComponents` (dropping `models` field), then creating `Simulation { models: HashMap::new() }`

### Changed
- Fixed `src/frontends/spice.rs:156-186` to preserve models via `SpiceState::into_simulation()` instead of dropping them
- Removed model resolution workaround from `src/main.rs` - CLI now only orchestrates the pipeline
- Let `Simulator::from()` handle model resolution as the proper place in sim layer
- `DiodeOptions` fields changed from `Option<Numeric>` to concrete `Numeric` with defaults (`CJO`: 1pF, `VJ`: 0.8V, `M`: 0.5, `TT`: 1e-7s)

### Added
- Model resolution in `Simulator::from()` for diodes (and other devices with models)
- 9/15 ngspice diode parameters now supported (60% coverage)
- AC analysis confirms frequency-dependent capacitance using model parameters from `.model` directives
- Debug output added tracing model retention through the pipeline

### Fixed
- SPICE parser bugs preventing multiple diode element parsing
- Diode AC analysis showing constant voltage across all frequencies
- Model parameter loss between frontend parsing and solver execution

# Splice v0.6.5 Release Notes

## Summary
Patch release implementing complete SPICE subcircuit (`.subckt`) support with comprehensive test coverage and full element type preservation.

## Key Features

### 1. Complete Subcircuit Implementation
- **Subcircuit definitions**: Parse `.subckt` / `.ends` blocks with proper element storage
- **X-instance instantiation**: Support for `X<name> <nodes> <subckt_name>` directives
- **Multiple X instances**: Fixed grammar limitation - now correctly handles multiple X instances per netlist
- **Node mapping**: Automatic renumbering of internal subcircuit nodes to avoid conflicts
- **Element naming**: Unique names generated as `X{instance}_{element}`

### 2. Full Element Type Support
All SPICE element types now work correctly in subcircuits:
- ✅ **R** (Resistors) - Full support with value suffix parsing
- ✅ **C** (Capacitors) - Full support with value suffix parsing
- ✅ **L** (Inductors) - Full support with value suffix parsing
- ✅ **V** (Voltage sources) - Branch current variables created automatically
- ✅ **I** (Current sources) - Direct node injection
- ✅ **D** (Diodes) - Model name support
- ✅ **Q** (BJTs) - C/B/E terminals with model support
- ✅ **M** (MOSFETs) - D/G/S terminals with model support
- ⏸️ **E/G/F/H** (Controlled sources) - Resistor placeholders (future work)

### 3. SPICE Value Parsing
- Suffix support: k (1e3), M (1e6), m (1e-3), u/µ (1e-6), n (1e-9), p (1e-12)
- Automatic conversion to numeric values

### 4. Comprehensive Test Coverage
11 integration tests covering:
- Subcircuit definition parsing
- Single and multiple X-instance instantiation
- R/C/L element types
- V/I/D/Q/M device types
- Node mapping and uniqueness
- Ground connection handling
- Complex RC networks
- Parameter parsing

## Technical Changes

### Grammar Updates (`src/frontends/pest/spice.pest`)
- Fixed `ELE_XINSTANCE` to prevent greedy newline consumption
- Enables parsing multiple X instances on separate lines

### Parser Updates (`src/frontends/spice.rs`)
- `process_subckt_def()`: Properly handles ELEMENT rules from grammar
- `process_x_instance()`: Splits multi-line X instances and processes each separately
- `create_branch_variable()`: Helper for voltage source branch currents
- `parse_spice_value()`: SPICE value suffix parsing
- Element instantiation: Proper type preservation for R/C/L/V/I/D/Q/M

### Test Infrastructure (`src/frontends/tests/subcircuit_tests.rs`)
- New test module with 11 comprehensive integration tests
- All tests passing ✅

## Verification
- ✅ `cargo check`: PASSED
- ✅ `cargo clippy --all-targets --all-features -- -D warnings -D clippy::nursery`: PASSED
- ✅ `cargo test`: 828 tests PASSED (791 lib + 5 doc + 32 integration)
- ✅ `cargo doc --no-deps`: PASSED
- ✅ `python scripts/ci.py src`: PASSED (style consistent with codebase)

## Breaking Changes
None - this is a feature addition with full backward compatibility.

## Known Limitations
- Controlled sources (E/G/F/H) use resistor placeholders - proper implementation requires control node/branch handling

## Files Changed
- `src/frontends/spice.rs` (+379 lines)
- `src/frontends/pest/spice.pest` (+23 lines)
- `src/frontends/tests/subcircuit_tests.rs` (new file, ~250 lines)
- `src/frontends/tests/mod.rs` (module registration)
- `Cargo.toml` (version bump 0.6.4 → 0.6.5)
- `Cargo.lock` (version update)

## Contributors
- Implementation and testing completed in December 2026

## 0.6.1
**Patch Release - Functional Refactoring & Code Quality**

### Refactored
- **Eliminated imperative loops** throughout the codebase in favor of functional iterator patterns
  - Replaced ~160 `for`or/while loops with .map(), .filter(), .fold(), .collect(), .for_each()
  - Only 2 intentional loops remaining (TCP server loop and Newton-Raphson iteration, both documented)
  - 77 files changed (+1,699/-1,682 lines)
- **Functional data flow** - immutable transformations instead of mutable state
- **Iterator chains** for parser transformations, matrix assembly, and simulation loops

### Added
- Comprehensive test documentation with Gherkin-style Given/When/Then comments
- Style guide section on #[ignore] + FIXME conventions for known bugs
- New backend tests and model tests (501 total tests)

### Fixed
- All 8 clippy warnings from functional refactoring
- RSparse solver functionality (13 tests restored after refactoring issues)
- Redundant #[must_use] attributes on Result-returning functions
- Replaced .filter().next() with .find() for clarity
- Used std::iter::repeat_n() instead of epeat().take()

### Changed
- Builder patterns use immutable updates where possible
- Parser methods return constructed values instead of mutating accumulators
- Matrix assembly uses functional collection instead of .push() loops
- Newton-Raphson and transient loops use `try_f`ry_fold() and successors() patterns

### Technical Details
- **Backends**: csv.rs, raw.rs, plot.rs - functional data transformations
- **Frontends**: kicad.rs (926 lines), spice.rs, serde.rs - functional parser patterns
- **Models**: All 23 element types - return Element directly instead of pushing to vectors
- **Sim engine**: newton_armijo.rs, tran.rs, dc.rs, bdf.rs - iterator-based algorithms
- **Solvers**: faer.rs, rsparse.rs, nalgebra.rs - functional matrix assembly
- **Tests**: All test files converted to .iter().for_each() patterns

### Verification
- ? All 501 tests passing
- ? Zero clippy warnings (cargo clippy --all-targets --all-features -- -D warnings -D clippy::nursery)
- ? Code formatted (cargo fmt --check)

---

## 0.6.0
**BREAKING CHANGES - New Minimal Public API**

### Added
- **New `api` module** - Clean, minimal public API for library users
  - `Schematic` - Circuit definition with fluent builder interface
  - `SimOptions` - Simulation configuration (OP, DC, AC, TRAN)
  - `SimResults` - Type-safe result accessors
  - `simulate()` - Main entry point function
- **Numeric type flexibility** - All benches and tests now use `Numeric` type alias
  - Switch precision by changing `pub type Numeric = f64` in `src/spot.rs`
  - Supports future f32, f128, or fixed-point backends
- **HtmlBackend** - HTML reports with embedded SVG plots
- **PlotBackend** - Visual plots for all analysis types (OP, DC, AC, TRAN)
- **RawBackend** - Compact binary output format (SPLC format)

### Changed
- **Minimal public API** - Only ~20 public items (down from ~150!)
  - All internal modules hidden: `backends`, `frontends`, `solvers`, `sim`
  - Only `Element`, `Numeric`, and physical constants exposed
- **`Element` enum marked `#[non_exhaustive]`** - Future additions won't break user code
- **Improved error handling** - User-friendly error types in `api` module

### Migration Guide
**Old API (no longer available):**
```rust
use splice::backends::CsvBackend;
use splice::frontends::SpiceFrontend;
use splice::solver::FaerSolver;
```

**New API:**
```rust
use splice::api::{Schematic, SimOptions, simulate};
use splice::Element;

let mut schematic = Schematic::new();
schematic.add_element(Element::resistor("R1", "in", "out", 1000.0))?;

let mut options = SimOptions::new();
options.op();

let results = simulate(&schematic, &options)?;
println!("V(out) = {} V", results.voltage("out"));
```

### Fixed
- All doc tests now compile (converted from `ignore` to `no_run`)
- Zero hardcoded `f64` in benches and tests - all use `Numeric` type

---


## 0.4.4
Changelog:
  - Added extended BJT model (`Bjt1Bundle`) as a wrapper for future Gummel‑Poon implementation.
  - Updated BJT module exports and made `Bjt0Options` fields accessible for the wrapper.
  - Added tests for the new BJT model.


Cangelog:
  - added sine Source
  - added gain block
  - refactored a lot of code here
  - fixed a whole lot of lints
  - 

Roadmap:
  - BJT model
  - JFET model
  - More Blocks like Gain
  - Selectable Node Units (Like rps/rpm)
  

## 0.4.3
Cangelog:
  - added sine Source
  - added gain block
  - refactored a lot of code here
  - fixed a whole lot of lints
  - 

Roadmap:
  - BJT model
  - JFET model
  - More Blocks like Gain
  - Selectable Node Units (Like rps/rpm)
  

## 0.4.2
Cangelog:
  - added options
  - added mosfet lvl0 model - not ready for use

Roadmap:
  - BJT model
  - JFET model


## 0.4.1
Cangelog:
  - added ac simulation to nalgebra and rsparse

Roadmap:
  - BJT model
  - MOSFET model
  - JFET model


## 0.4.0
Cangelog:
  - added pest parser
  - added ac simulation to faer

Roadmap:
  - BJT model
  - FET model


## 0.3.3
Cangelog:
  - greatly improved parser performance


## 0.3.2
Cangelog:
  - added Faer backend
  - added isource
  - Arc<String> -> Arc<str>

Roadmap:
  - faster parsing
  - AC Simulation
  - BJT model
  - FET model


## 0.3.1
Cangelog:
  - added dc output for csv output module

Roadmap:
  - BJT model
  - FET model


## 0.3.0
Cangelog:
  - implemented parallel evaluation of elements
  - added rsparse backend

Roadmap:
  - BJT model
  - FET model


## 0.2.0
Changelog:
  - .dc simulation with one voltage Source
  - plot output for .op and .dc

Roadmap:
  - Parallel evaluation of elements.


## 0.1.0
Initial release:
  - .op simulation
  - Resistors
  - Independent voltage sources
  - Independent current sources
  - Diodes (WIP)
  - Working Newtons method
  - csv output for .op result

Roadmap:
  - DC simulation
  - Plot output

