# Changelog

All notable changes to Splice will be documented in this file.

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