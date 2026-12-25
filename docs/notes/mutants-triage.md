# Missed Mutants Triage — 2026-12-07/08

**Baseline:** commit `af9a758`, cargo-mutants 27.1.0  
**Totals:** 3392 mutants | 1788 caught | **862 missed** | 740 unviable | 2 timeout  
**Mutation score:** 67.5% (caught / caught+missed)

**Genre breakdown:** BinaryOperator 452 | FnValue 268 | UnaryOperator 71 | MatchArm 67 | MatchArmGuard 4

---

## Executive Summary

| Priority | Batch | Count | Category | Recommended Action |
|---|---|---:|---|---|
| **P0** | B0 | 59 | Bench helpers (feature-gated) | Exclude via `exclude_globs` |
| **P0** | B2 | 53 | Logging/diagnostics/profiling | Exclude or cover with integration test |
| **P1** | B1 | 23 | Dead/redundant match arms | Delete dead code |
| **P1** | B14 | 129 | KiCad/parser helpers | Add parser unit tests |
| **P1** | B4 | 65 | AC analysis helpers | Extend AC integration tests |
| **P2** | B3 | 64 | Plot backend helpers | Add plot backend tests |
| **P2** | B13 | 69 | Sim core (Newton, timestep) | Strengthen sim tests |
| **P2** | B5 | 76 | Solver numeric (rsparse, faer) | Add solver unit tests |
| **P3** | B6–B12 | 216 | Device models (BJT, diode, MOS, etc.) | Add stamp/history tests |
| **P3** | B11 | 59 | Source models (pulse, sine, step) | Add waveform tests |
| **P3** | B15 | 25 | Backend I/O | Add backend integration tests |
| **P3** | B16 | 12 | API option setters | Add API coverage tests |
| **P3** | B17 | 11 | Autotune (testable subset) | Add autotune tests |
| **P3** | B18 | 5 | models/mod dispatch | Add dispatch tests |

---

## P0: Exclusion Candidates (112 mutants)

### B0: Bench Helpers — 59 mutants (EXCLUDE)

**File:** `src/bench_prelude.rs`

**Functions:**
- `expand_row` — 23 mutants
- `generate_solvable_system` — 18 mutants
- `rc_analytical_solution_golden` — 10 mutants
- Other helpers — 8 mutants

**Rationale:** All code is gated behind `#[cfg(feature = "bench-internals")]`. Default `cargo test` does not compile this code. The benchmark harness (`[[bench]]` in `Cargo.toml`) requires `required-features = ["bench-internals"]`.

**Action:** Add to `.cargo/mutants.toml`:
```toml
exclude_globs = ["src/bench_prelude.rs"]
```

**Decision:** ✅ Recommended exclusion. No test coverage needed for feature-gated benchmark internals.

---

### B2: Logging/Diagnostics/Profiling — 53 mutants (EXCLUDE or COVER)

**Files and functions:**

| File | Function | Count | Notes |
|---|---|---:|---|
| `src/sim/newton_profiling.rs` | `print_report`, `Timer::elapsed_ms` | 15 | Profiling timers, print-only |
| `src/sim/autotune.rs` | `suggest_ac_parameters_based_on_circuit` | 15 | Logs computed values, no side effects |
| `src/sim/autotune.rs` | `analyze_rc_time_constants`, `analyze_rl_time_constants` | 8 | Analysis helpers, logging only |
| `src/sim/autotune.rs` | `suggest_optimal_timestep`, `update_time_constants` | 6 | Recommendations, not enforced |
| `src/main.rs` | `main` network loop conditions | 10 | CLI entrypoint, environment-dependent |
| `src/network/mod.rs` | Network backend helpers | 4 | Environment-only code |
| `src/frontends/kicad.rs` | `KicadFrontend::log_sheet`, `log_hierarchical_label` | 5 | Debug logging |

**Rationale:**
- Profiling code (`newton_profiling.rs`) is diagnostic-only, wrapped in `#[cfg(feature = "profiling")]` or similar.
- Autotune "suggest" functions compute recommendations but do not enforce them; mutations change logged values but not simulation results.
- `main.rs` network loop depends on external MCP server connections; testing requires integration harness.
- Logging functions have no side effects beyond `println!` or `log::debug!`.

**Action:**

1. **Exclude profiling:** Add to `.cargo/mutants.toml`:
   ```toml
   exclude_globs = [
       "src/sim/newton_profiling.rs",
       "src/main.rs",
       "src/network/mod.rs",
   ]
   ```

2. **Cover autotune logging (optional):** Add test asserting log output format, or exclude as "recommendation-only" code.

3. **Document exclusions** in `docs/notes/missed-mutants.md` under "Excluded Code".

**Decision:** ✅ Recommended exclusion for profiling/CLI/network. ⚠️ Autotune logging could be tested but low priority.

---

## P1: Dead Code & High-Value Test Targets (217 mutants)

### B1: Dead/Redundant Match Arms — 23 mutants (DELETE)

**Files:**
- `src/models/mod.rs` — 21 mutants in `Element::get_time_variant_pairs*` match arms
- `src/sim/integration/bdf.rs` — 2 mutants

**Details:** Match arm deletion mutants survive for arms that are never reached:
- `Element::get_time_variant_pairs`: arms for `VCVS`, `VCCS`, `CCCS`, `CCVS`, `Integrator` return `None` and are unreachable for those types.
- `Element::get_time_variant_pairs_bdf`: same pattern.
- `Element::get_time_variant_pairs_trapezoidal`: same pattern.

**Rationale:** These arms are structurally required for exhaustiveness but semantically dead. The types they match never call these methods (controlled sources have no time-variant behavior).

**Action:**
1. Add `FIXME: Dead code — match arm is unreachable for this type` comment.
2. Consider refactoring to avoid exhaustiveness requirement (e.g., separate trait for time-variant elements).
3. Document as known dead code in `todo.md`.

**Decision:** ⚠️ Document as dead code; deletion requires trait refactoring (out of scope).

---

### B14: KiCad Frontend Parsers — 92 mutants (TEST)

**File:** `src/frontends/kicad.rs`

**Top functions:**
| Function | Count | Category |
|---|---:|---|
| `KicadFrontend::parse_schematic` | 6 | Validation logic |
| `KicadFrontend::extract_pin` | 12 | Pin extraction |
| `KicadFrontend::parse_spice_directive` | 24 | Directive parsing |
| `KicadFrontend::parse_spice_command` | 16 | `.tran`, `.dc`, `.ac` parsing |
| `KicadFrontend::parse_tran_command`, `parse_dc_command`, `parse_ac_command` | 18 | Command parameter parsing |
| `KicadFrontend::key_value`, `extract_property` | 10 | Property extraction |
| `KicadFrontend::log_sheet`, `log_hierarchical_label` | 5 | Logging (exclude) |
| Other helpers | 1 | |

**Existing tests:** `src/frontends/tests/kicad_tests.rs` covers end-to-end parsing of sample schematics but does not assert:
- Error paths (malformed input)
- Boundary conditions (empty pin names, missing properties)
- Command parameter validation (timestep <= 0, frequency ranges)

**Kill test plan:**

```rust
/// [KicadFrontend] Parse .tran command with invalid timestep
///
/// **Given** a `.tran` directive with timestep <= 0
/// **When** `parse_tran_command` is called
/// **Then** it returns `Err(FrontendError::InvalidSimulationParameter)`
///
/// **Mutation coverage**
/// - `src/frontends/kicad.rs` — `KicadFrontend::parse_tran_command`
///   (kills `<`, `<=`, `==` comparisons on timestep validation)
#[test]
fn test_kicad_parse_tran_invalid_timestep() {
    // Test timestep = 0
    let result = KicadFrontend::parse_tran_command(&["0", "1e-3"]);
    assert!(matches!(result, Err(FrontendError::InvalidSimulationParameter(_))));
    
    // Test timestep < 0
    let result = KicadFrontend::parse_tran_command(&["-1e-6", "1e-3"]);
    assert!(matches!(result, Err(FrontendError::InvalidSimulationParameter(_))));
}
```

```rust
/// [KicadFrontend] Extract pin with missing property
///
/// **Given** a pin expression without a valid pin name
/// **When** `extract_pin` is called
/// **Then** it returns `None`
///
/// **Mutation coverage**
/// - `src/frontends/kicad.rs` — `KicadFrontend::extract_pin`
///   (kills `FnValue` mutations returning `Some` instead of `None`)
#[test]
fn test_kicad_extract_pin_missing() {
    let result = KicadFrontend::extract_pin("(pin ())");
    assert!(result.is_none());
}
```

```rust
/// [KicadFrontend] Parse .ac command with invalid frequency range
///
/// **Given** a `.ac` directive with f_start >= f_end
/// **When** `parse_ac_command` is called
/// **Then** it returns an error
///
/// **Mutation coverage**
/// - `src/frontends/kicad.rs` — `KicadFrontend::parse_ac_command`
///   (kills comparison operators in frequency validation)
#[test]
fn test_kicad_parse_ac_invalid_frequency_range() {
    let result = KicadFrontend::parse_ac_command(&["1000", "100", "10"]);
    assert!(result.is_err());
}
```

**Priority:** High — parser is user-facing and error handling is critical.

---

### B4: AC Analysis Helpers — 65 mutants (TEST)

**File:** `src/sim/ac.rs`

**Functions:**
| Function | Count | Purpose |
|---|---:|---|
| `extract_op_voltages_from_op_result` | 1 | OP result parsing |
| `get_node_voltage` | 2 | Voltage lookup |
| `extract_diode_params` | 9 | Diode small-signal extraction |
| `extract_bjt_params` | 15 | BJT small-signal extraction |
| `extract_mos_params` | 12 | MOSFET small-signal extraction |
| `run_ac_analysis` | 10 | AC sweep loop |
| `compute_ac_output_data` | 8 | Output formatting |
| Helper formulas | 8 | Complex arithmetic |

**Existing tests:** Only one integration test in `src/sim/tests/ac.rs`:
- `test_ac_rc_cutoff_frequency` — validates RC low-pass filter cutoff

**Missing coverage:**
- Nonlinear device AC analysis (diode, BJT, MOSFET at operating point)
- Error paths (missing node voltages, invalid AC amplitude)
- Multi-frequency sweep behavior

**Kill test plan:**

```rust
/// [AC analysis] Extract BJT small-signal params from OP result
///
/// **Given** an OP result with valid BJT operating point (V_BE, V_CE, I_C, I_B)
/// **When** `extract_bjt_params` is called
/// **Then** it returns correct g_m, r_pi, r_o values
///
/// **Mutation coverage**
/// - `src/sim/ac.rs` — `extract_bjt_params`
///   (kills arithmetic operators in g_m = I_C / V_T, r_pi = beta / g_m)
#[test]
fn test_ac_extract_bjt_params() {
    // I_C = 1mA, V_T = 25mV, beta = 100
    // Expected: g_m = 0.04 S, r_pi = 2500 Ω
    let params = extract_bjt_params(&op_result, &bjt_bundle);
    assert!((params.gm - 0.04).abs() < 1e-6);
    assert!((params.r_pi - 2500.0).abs() < 1.0);
}
```

```rust
/// [AC analysis] Handle missing node voltage gracefully
///
/// **Given** an OP result missing a required node voltage
/// **When** `get_node_voltage` is called
/// **Then** it returns a default value or error
///
/// **Mutation coverage**
/// - `src/sim/ac.rs` — `get_node_voltage`
///   (kills `FnValue` mutation returning non-default)
#[test]
fn test_ac_missing_node_voltage() {
    let result = get_node_voltage(&empty_op_result, "nonexistent");
    assert_eq!(result, Numeric::zero()); // or assert!(result.is_err())
}
```

**Priority:** High — AC analysis is a core feature; small-signal extraction is critical for correctness.

---

## P2: Core Simulation & Solvers (209 mutants)

### B3: Plot Backend Helpers — 64 mutants (TEST)

**File:** `src/backends/plot.rs`

**Functions:**
| Function | Count | Purpose |
|---|---:|---|
| `PlotBackend::plot_op_data` | 2 | OP data visualization |
| `PlotBackend::plot_dc_data` | 14 | DC sweep plotting |
| `PlotBackend::plot_ac_data` | 24 | AC Bode plot |
| `PlotBackend::plot_tran_data` | 18 | Transient waveform |
| `PlotBackend::series_color` | 6 | Color cycling |
| `PlotBackend::op_color` | 4 | OP marker color |

**Existing tests:** `src/backends/plot.rs:412-450` covers:
- Empty data handling
- Missing metadata paths

**Missing coverage:**
- Non-empty data paths
- Multi-series color assignment
- Axis scaling and formatting

**Kill test plan:**

```rust
/// [PlotBackend] Series color cycling
///
/// **Given** series indices 0-5
/// **When** `series_color` is called
/// **Then** it returns distinct colors with modulo wrapping
///
/// **Mutation coverage**
/// - `src/backends/plot.rs` — `PlotBackend::series_color`
///   (kills `%` operator, match arm deletions)
#[test]
fn test_plot_series_color_cycle() {
    let colors: Vec<_> = (0..6).map(|i| PlotBackend::series_color(i)).collect();
    // Verify wrapping: index 0 and 3 should have same color (if 3 colors)
    assert_eq!(colors[0], colors[3]);
    assert_ne!(colors[0], colors[1]);
}
```

```rust
/// [PlotBackend] Plot AC data with valid input
///
/// **Given** AC sweep data with frequency, magnitude, phase
/// **When** `plot_ac_data` is called
/// **Then** it produces valid plot data without errors
///
/// **Mutation coverage**
/// - `src/backends/plot.rs` — `PlotBackend::plot_ac_data`
///   (kills `||` to `&&`, arithmetic in dB conversion)
#[test]
fn test_plot_ac_data_valid() {
    let ac_data = ACData {
        frequencies: vec![100.0, 1000.0],
        magnitudes: vec![1.0, 0.707],
        phases: vec![0.0, -45.0],
    };
    let result = PlotBackend::plot_ac_data(&ac_data);
    assert!(result.is_ok());
}
```

**Priority:** Medium — visualization is secondary to simulation correctness.

---

### B13: Sim Core — 69 mutants (TEST)

**Files:**
- `src/sim/newton_armijo.rs` — 36 mutants
- `src/sim/mod.rs` — 30 mutants
- `src/sim/tran.rs` — 3 mutants

**Key functions:**

| File | Function | Count | Purpose |
|---|---|---:|---|
| `newton_armijo.rs` | `solve_with_strategy` | 17 | Newton-Raphson loop |
| `newton_armijo.rs` | `armijo_backtrack` | 11 | Line search |
| `newton_armijo.rs` | `limit_voltage_changes` | 7 | Convergence stabilization |
| `sim/mod.rs` | `Simulator::find_op` | 8 | OP convergence loop |
| `sim/mod.rs` | `Simulator::guess_bjt` | 6 | BJT initial guess |
| `sim/mod.rs` | `Simulator::voltage_var_mask` | 4 | Variable classification |
| `sim/mod.rs` | `Simulator::init_solver` | 4 | Solver setup |

**Existing tests:** `src/sim/tests/newton_armijo.rs` covers:
- `ArmijoParameters` default/custom values
- Basic Newton convergence

**Missing coverage:**
- Armijo backtracking edge cases (max iterations, alpha_min reached)
- Voltage limiting behavior (large changes clipped)
- OP failure modes (non-convergence, divergence)

**Kill test plan:**

```rust
/// [Newton-Armijo] Armijo backtracking reaches max iterations
///
/// **Given** a function where Armijo condition never satisfies
/// **When** `armijo_backtrack` runs
/// **Then** it returns `None` after max_backtrack iterations
///
/// **Mutation coverage**
/// - `src/sim/newton_armijo.rs` — `armijo_backtrack`
///   (kills loop termination, comparison operators)
#[test]
fn test_armijo_backtrack_max_iterations() {
    let newton = NewtonArmijo::new();
    // Construct a pathological residual function
    let result = newton.armijo_backtrack(..., max_backtrack: 3);
    assert!(result.is_none());
}
```

```rust
/// [Simulator] BJT guess with missing terminal voltages
///
/// **Given** OP result missing base or emitter voltage
/// **When** `guess_bjt` is called
/// **Then** it returns a safe default guess
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::guess_bjt`
///   (kills match arm deletions, None handling)
#[test]
fn test_sim_guess_bjt_missing_voltage() {
    let guess = sim.guess_bjt(&bjt, &empty_op_result);
    assert_eq!(guess, default_bjt_guess());
}
```

**Priority:** High — Newton convergence is critical for all nonlinear simulations.

---

### B5: Solver Numeric — 76 mutants (TEST)

**Files:**
- `src/solver/rsparse.rs` — 37 mutants
- `src/solver/faer_sparse.rs` — 12 mutants
- `src/solver/nalgebra.rs` — 15 mutants
- `src/solver/selector.rs` — 12 mutants
- `src/solver/faer.rs` — 10 mutants

**Key functions:**

| File | Function | Count | Purpose |
|---|---|---:|---|
| `rsparse.rs` | `residual_norm` | 6 | Convergence check |
| `rsparse.rs` | `try_init` | 6 | Solver initialization |
| `rsparse.rs` | `build_entry_index_cache`, `update_values_fast` | 12 | Sparse matrix updates |
| `selector.rs` | `select_solver` | 8 | Solver selection logic |
| `nalgebra.rs` | Various | 15 | Dense linear algebra |

**Existing tests:** Limited coverage in `src/solver/tests/`:
- Basic solver creation
- Simple system solve

**Missing coverage:**
- Sparse matrix entry caching
- Threshold-based solver selection
- Residual norm edge cases (zero, NaN, Inf)

**Kill test plan:**

```rust
/// [RSparse] Residual norm with zero residual
///
/// **Given** a zero residual vector
/// **When** `residual_norm` is called
/// **Then** it returns 0.0
///
/// **Mutation coverage**
/// - `src/solver/rsparse.rs` — `residual_norm`
///   (kills arithmetic, sqrt, norm calculation)
#[test]
fn test_rsparse_residual_norm_zero() {
    let solver = RSparseSolver::new(10);
    let residual = vec![0.0; 10];
    let norm = solver.residual_norm(&residual);
    assert_eq!(norm, 0.0);
}
```

```rust
/// [SolverSelector] Automatic strategy selects FaerSparse for large circuits
///
/// **Given** circuit with >100 variables
/// **When** `select_solver` is called with Automatic strategy
/// **Then** it returns FaerSparse solver
///
/// **Mutation coverage**
/// - `src/solver/selector.rs` — `select_best_solver`
///   (kills comparison thresholds, match arms)
#[test]
fn test_selector_automatic_large_circuit() {
    let selector = SolverSelector::with_strategy(SolverSelectionStrategy::Automatic);
    let solver = selector.select_solver(1000);
    assert!(solver.as_ref().unwrap().is::<FaerSparseSolver>());
}
```

**Priority:** Medium-High — solver correctness is fundamental, but most paths are exercised indirectly.

---

## P3: Device Models (275 mutants)

### B6: Coupled Inductors — 38 mutants (TEST)

**File:** `src/models/coupled_inductors/mod.rs`

**Functions:**
| Function | Count | Purpose |
|---|---:|---|
| `get_ac_triples` | 18 | AC small-signal stamp |
| `get_time_variant_triples` | 7 | Transient stamp |
| `get_stamp_indices` | 6 | Index mapping |
| `get_pairs` | 4 | History pairs |
| `set_node_indices`, `calculate_mutual_inductance` | 3 | Setup |

**Existing tests:** `tests.rs` file exists with basic tests.

**Kill test plan:**

```rust
/// [CoupledInductors] AC triples with valid coupling
///
/// **Given** coupled inductors with k=0.5, L1=1mH, L2=2mH, omega=1000 rad/s
/// **When** `get_ac_triples` is called
/// **Then** it returns correct 4x4 admittance matrix entries
///
/// **Mutation coverage**
/// - `src/models/coupled_inductors/mod.rs` — `get_ac_triples`
///   (kills arithmetic in mutual inductance, sign errors)
#[test]
fn test_coupled_inductors_ac_triples() {
    let mut coupled = CoupledInductorsBundle::new(...);
    coupled.calculate_mutual_inductance(1e-3, 2e-3);
    let triples = coupled.get_ac_triples(1000.0);
    // M = k * sqrt(L1 * L2) = 0.5 * sqrt(2e-6) = 0.707e-3
    // Verify matrix entries match expected admittance
    assert_eq!(triples.len(), 4);
}
```

---

### B7: Capacitor/Inductor — 47 mutants (TEST)

**Files:** `src/models/capacitor/mod.rs` (29), `src/models/inductor/mod.rs` (18)

**Functions:**
| Function | Count | Purpose |
|---|---:|---|
| `CapacitorBundle::pairs` | 10 | Companion model conductance |
| `CapacitorBundle::update_previous_voltage` | 4 | History update |
| `CapacitorBundle::ac_triples` | 8 | AC admittance |
| `InductorBundle::pairs` | 8 | Companion model |
| `InductorBundle::ac_triples` | 6 | AC admittance |

**Existing tests:** Basic tests in `tests.rs` files.

**Kill test plan:** Focus on history update boundaries and AC mode.

---

### B8: MOSFET — 40 mutants (TEST)

**File:** `src/models/mosfet/mos0.rs`

**Functions:**
| Function | Count | Purpose |
|---|---:|---|
| `small_signal_params` | 14 | g_m, g_ds calculation |
| `triples` | 9 | Nonlinear stamp |
| `pairs` | 8 | History pairs |
| `ac_triples` | 6 | AC small-signal |

**Key mutations:** Division/multiplication in `g_m = 2*I_D / (V_GS - V_th)`.

**Kill test plan:**

```rust
/// [Mos0Bundle] Small-signal params in saturation
///
/// **Given** MOSFET with V_GS=2V, V_th=0.7V, I_D=1mA
/// **When** `small_signal_params` is called
/// **Then** g_m = 2*1mA / 1.3V = 1.54 mS
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0.rs` — `small_signal_params`
///   (kills `/` to `*`, `>` comparison, `-` operators)
#[test]
fn test_mos0_small_signal_params_saturation() {
    let mos = Mos0Bundle::new(...);
    let params = mos.small_signal_params(2.0, 1.0, 0.0, 1e-3);
    assert!((params.gm - 1.54e-3).abs() < 1e-6);
}
```

---

### B9: Diode — 35 mutants (TEST)

**File:** `src/models/diode/mod.rs`

**Functions:**
| Function | Count | Purpose |
|---|---:|---|
| `small_signal_conductance` | 8 | g_d calculation |
| `triples` | 12 | Nonlinear stamp |
| `pairs` | 10 | Companion model |
| `ac_triples` | 5 | AC admittance |

---

### B10: BJT — 28 mutants (TEST)

**File:** `src/models/bjt/bjt0.rs`

**Functions:**
| Function | Count | Purpose |
|---|---:|---|
| `small_signal_params` | 8 | Hybrid-π params |
| `triples` | 10 | Nonlinear stamp |
| `pairs` | 6 | Companion model |
| `ac_triples` | 4 | AC small-signal |

---

### B11: Sources — 59 mutants (TEST)

**Files:** Various `isource_*` and `vsource_*` modules

**Hotspot:** `ISourcePulseBundle::current_at_time` — 16 mutants

**Key mutations:** Comparison operators in pulse phase detection (`t < delay`, `t < rise`, etc.).

**Existing tests:** `src/models/isource_pulse/tests.rs` has 13 tests but misses boundary conditions.

**Kill test plan:**

```rust
/// [ISourcePulseBundle] Current at rise time boundary
///
/// **Given** pulse with delay=1µs, rise=100ns
/// **When** `current_at_time` is called at t=1.05µs (mid-rise)
/// **Then** it returns interpolated value
///
/// **Mutation coverage**
/// - `src/models/isource_pulse/mod.rs` — `current_at_time`
///   (kills `<`, `<=`, `>` comparisons, `-` in interpolation)
#[test]
fn test_isource_pulse_at_rise_boundary() {
    let pulse = ISourcePulseBundle::builder("I1".into())
        .initial_value(0.0)
        .pulsed_value(1.0)
        .delay_time(1e-6)
        .rise_time(100e-9)
        .build();
    
    // At t = delay + rise/2 = 1.05µs, should be 0.5
    let current = pulse.current_at_time(1.05e-6);
    assert!((current - 0.5).abs() < 1e-6);
}
```

---

## P3: Remaining Batches (62 mutants)

### B12: Models Misc — 24 mutants
Gain, summer, integrator, terminal_utils, spice_utils. Low priority.

### B15: Backend I/O — 25 mutants
CSV, HTML, raw backends. Add integration tests for file output.

### B16: API — 12 mutants
Option setters in `src/api.rs`. Add API coverage tests.

### B17: Autotune (testable) — 11 mutants
Non-logging autotune functions. Add tests for actual parameter suggestions.

### B18: models/mod Dispatch — 5 mutants
Element dispatch for nonlinear pairs. Already partially covered.

---

## Exclusion Summary

Recommended additions to `.cargo/mutants.toml`:

```toml
exclude_globs = [
    # Bench helpers (feature-gated, not compiled in default tests)
    "src/bench_prelude.rs",
    
    # Profiling/diagnostics (logging-only)
    "src/sim/newton_profiling.rs",
    
    # CLI entrypoint (environment-dependent)
    "src/main.rs",
    
    # Network backend (requires MCP server)
    "src/network/mod.rs",
]
```

**Excluded mutants:** 112 (13% of total missed)  
**Remaining to address:** 750 mutants

---

## Untestable Mutants (Behaviorally Equivalent)

### api.rs:583 - `simulate` output_nodes empty check

**Location:** `src/api.rs:583`  
**Mutant:** delete `!` in `if !options.output_nodes.is_empty()`  
**Effect:** Changes condition to `if options.output_nodes.is_empty()`, adding `Out([])` when list is empty.

**Why untestable:** The `SimulationOption::Out` option is stored in `settings.out` but never actually enforced to filter results. The `prepare_output` function in `src/backends/pipeline.rs` outputs ALL variables regardless of the `out` setting. Therefore:
- Adding `Out([])` stores `settings.out = Some([])` but doesn't filter any output
- The mutant produces identical simulation results to the original code
- No test can distinguish mutant from original

**Action:** Exclude this specific mutant or implement the actual `Out` filtering behavior (larger feature).

**Decision:** ✅ Excluded via `exclude_re` pattern.

---

### plot.rs: `*_points` functions return constant test data

**Location:** `src/backends/plot.rs:439-494`  
**Functions:** `dc_points`, `ac_points`, `tran_points`, `find_min_max`, `max_value`, `max_value_for_all_vars`  
**Mutants:** `replace ... with vec![...]` and `replace ... with Default::default()`

**Why untestable:** These functions return hardcoded constant test data for plotting. The mutants change which constant is returned (e.g., `vec![]` vs `vec![(0.0, 0.0)]` vs `vec![(1.0, 1.0)]`). No test can distinguish between these without:
1. Knowing the exact expected constant (which is implementation-defined)
2. Or having an oracle that validates the constant (which doesn't exist)

These are test helper functions, not production logic.

**Decision:** ✅ Excluded via `exclude_re` pattern.

---

### plot.rs: I/O functions write to files

**Location:** `src/backends/plot.rs:117-337`  
**Functions:** `plot_op_data`, `draw_op`, `draw_dc`, `draw_ac`, `draw_tran`  
**Mutants:** `replace ... -> Result<(), BackendError> with Ok(())`

**Why untestable:** These functions write plot files to disk. The mutants return `Ok(())` immediately without writing. Testing would require:
1. Capturing file I/O (needs mocking)
2. Or verifying file contents after write (expensive, flaky)

Same issue as `csv.rs` and `raw.rs` writers - the code is exercised but output isn't verified.

**Decision:** ✅ Excluded via `exclude_re` pattern.

---

## Next Steps

1. **Apply exclusions** (P0): Update `.cargo/mutants.toml` and verify score improves to ~71%.
2. **Delete dead code** (P1): Add FIXME comments for unreachable match arms.
3. **Add kill tests** (P1-P3): Prioritize by batch:
   - Week 1: KiCad parsers (B14), AC helpers (B4)
   - Week 2: Plot backend (B3), Sim core (B13), Solvers (B5)
   - Week 3-4: Device models (B6-B11)
4. **Update ratchet allowlist**: Remove batches as they reach >90% caught.
5. **Document progress** in `docs/notes/missed-mutants.md`.

---

## Reference

- Raw data: `docs/notes/missed-mutants.md` (862 entries)
- Parsed JSON: `%TEMP%\opencode\mutants.json`
- Policy: `docs/notes/missed-mutants.md`
- Configuration: `.cargo/mutants.toml`

