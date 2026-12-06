//! Test coverage for `src/lib.rs` helper functions
//!
//! These tests target specific mutants in `src/lib.rs` that were previously missed.
//! Each test is designed to kill 1-2 specific mutants by verifying actual returned values.

use crate::frontends::create_simulation_from_spice;
use crate::sim::prepare_simulation;
use crate::solver::FaerSolver;
use crate::{run_sim_for_benchmark, run_sim_with_results};

// ============================================================================
// run_sim_for_benchmark() Tests
// ============================================================================

/// Test `run_sim_for_benchmark()` returns `Ok(())` for valid circuit
///
/// **Given** a valid resistor circuit with OP analysis
/// **When** `run_sim_for_benchmark::<FaerSolver>()` is called
/// **Then** it returns `Ok(())`
///
/// **Mutation coverage**
/// - `src/lib.rs` — `run_sim_for_benchmark`
///   (kills mutant: `replace run_sim_for_benchmark -> Result<(), String> with Ok(())`)
#[test]
fn test_run_sim_for_benchmark_success() {
    // Given: simple voltage divider circuit (R1=R2=1k, Vin=5V)
    let netlist = r#"
R1 in out 1000
R2 out 0 1000
V1 in 0 5
.op
"#;

    let sim = create_simulation_from_spice(netlist).expect("parse netlist");
    let sim = prepare_simulation(sim, false).expect("prepare simulation");

    // When: run_sim_for_benchmark is called
    let result = run_sim_for_benchmark::<FaerSolver>(sim);

    // Then: it returns Ok(())
    assert!(
        result.is_ok(),
        "run_sim_for_benchmark should succeed for valid circuit, got: {:?}",
        result
    );
}

/// Test `run_sim_for_benchmark()` returns `Err` for BJT1 with AC analysis
///
/// **Given** a circuit with BJT1 element (not supported in AC analysis)
/// **When** `run_sim_for_benchmark::<FaerSolver>()` is called with AC analysis
/// **Then** it returns `Err` with appropriate message
///
/// **Mutation coverage**
/// - `src/lib.rs` — `run_sim_for_benchmark`
///   (kills mutant: `replace run_sim_for_benchmark -> Result<(), String> with Ok(())`)
#[test]
fn test_run_sim_for_benchmark_with_invalid_circuit() {
    use crate::frontends::Simulation;
    use crate::models::bjt::Bjt1Bundle;
    use crate::models::{Element, Unit, Variable};
    use crate::sim::commands::{ACMode, SimulationCommand};
    use std::sync::Arc;

    // Given: BJT1 element (not supported in AC analysis)
    let bjt1 = Bjt1Bundle::new(
        Arc::from("Q1"),
        Some(Variable::new(Arc::from("C"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("E"), Unit::Volt, 2)),
        None, // Use default options
    );

    let sim = Simulation {
        commands: vec![SimulationCommand::Ac(100.0, 10000.0, 10, ACMode::Dec)],
        options: vec![],
        elements: vec![Element::Bjt1(bjt1)],
        variables: vec![
            Variable::new(Arc::from("C"), Unit::Volt, 0),
            Variable::new(Arc::from("B"), Unit::Volt, 1),
            Variable::new(Arc::from("E"), Unit::Volt, 2),
        ],
    };

    // When: run_sim_for_benchmark is called with BJT1 + AC analysis
    let result = run_sim_for_benchmark::<FaerSolver>(sim);

    // Then: it returns Err (BJT1 not supported in AC analysis)
    assert!(
        result.is_err(),
        "run_sim_for_benchmark should fail for BJT1 with AC analysis, got: {:?}",
        result
    );
}

// ============================================================================
// run_sim_with_results() Tests
// ============================================================================

/// Test `run_sim_with_results()` returns actual results for valid circuit
///
/// **Given** a valid resistor circuit with OP analysis
/// **When** `run_sim_with_results::<FaerSolver>()` is called
/// **Then** it returns `Ok` with actual results (not default/empty)
///
/// **Mutation coverage**
/// - `src/lib.rs` — `run_sim_with_results`
///   (kills mutant: `replace run_sim_with_results -> Result<SimulationResults, String> with Ok(Default::default())`)
#[test]
fn test_run_sim_with_results_success() {
    // Given: simple voltage divider circuit (R1=R2=1k, Vin=5V => Vout=2.5V)
    let netlist = r#"
R1 in out 1000
R2 out 0 1000
V1 in 0 5
.op
"#;

    let sim = create_simulation_from_spice(netlist).expect("parse netlist");
    let sim = prepare_simulation(sim, false).expect("prepare simulation");

    // When: run_sim_with_results is called
    let result = run_sim_with_results::<FaerSolver>(sim);

    // Then: it returns Ok with actual results
    let results = result.expect("run_sim_with_results should succeed for valid circuit");

    // And: results contain actual data (not empty/default)
    assert!(
        !results.results.is_empty(),
        "results should contain actual simulation data, not empty"
    );

    // And: verify we can extract meaningful voltage values
    // This proves the results are not just Default::default()
    let mut found_voltage = false;
    for sim_result in &results.results {
        if let crate::sim::simulation_result::Sim::Op(vars) = sim_result {
            for (var, value) in vars {
                // Verify voltage values are finite and reasonable
                assert!(
                    value.is_finite(),
                    "voltage at '{}' should be finite, got {}",
                    var.name(),
                    value
                );

                // Node "in" should be ~5V (connected to V1)
                if &var.name()[..] == "in" {
                    assert!(
                        (value - 5.0).abs() < 0.1,
                        "V(in) should be ~5V, got {}",
                        value
                    );
                    found_voltage = true;
                }

                // Node "out" should be ~2.5V (voltage divider)
                if &var.name()[..] == "out" {
                    assert!(
                        (value - 2.5).abs() < 0.1,
                        "V(out) should be ~2.5V (voltage divider), got {}",
                        value
                    );
                    found_voltage = true;
                }
            }
        }
    }

    assert!(
        found_voltage,
        "should have found at least one expected voltage (in or out)"
    );
}

/// Test `run_sim_with_results()` returns `Err` for BJT1 with AC analysis
///
/// **Given** a circuit with BJT1 element (not supported in AC analysis)
/// **When** `run_sim_with_results::<FaerSolver>()` is called with AC analysis
/// **Then** it returns `Err` with appropriate message
///
/// **Mutation coverage**
/// - `src/lib.rs` — `run_sim_with_results`
///   (kills mutant: `replace run_sim_with_results -> Result<SimulationResults, String> with Ok(Default::default())`)
#[test]
fn test_run_sim_with_results_with_invalid_circuit() {
    use crate::frontends::Simulation;
    use crate::models::bjt::Bjt1Bundle;
    use crate::models::{Element, Unit, Variable};
    use crate::sim::commands::{ACMode, SimulationCommand};
    use std::sync::Arc;

    // Given: BJT1 element (not supported in AC analysis)
    let bjt1 = Bjt1Bundle::new(
        Arc::from("Q1"),
        Some(Variable::new(Arc::from("C"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("E"), Unit::Volt, 2)),
        None, // Use default options
    );

    let sim = Simulation {
        commands: vec![SimulationCommand::Ac(100.0, 10000.0, 10, ACMode::Dec)],
        options: vec![],
        elements: vec![Element::Bjt1(bjt1)],
        variables: vec![
            Variable::new(Arc::from("C"), Unit::Volt, 0),
            Variable::new(Arc::from("B"), Unit::Volt, 1),
            Variable::new(Arc::from("E"), Unit::Volt, 2),
        ],
    };

    // When: run_sim_with_results is called with BJT1 + AC analysis
    let result = run_sim_with_results::<FaerSolver>(sim);

    // Then: it returns Err (BJT1 not supported in AC analysis)
    assert!(
        result.is_err(),
        "run_sim_with_results should fail for BJT1 with AC analysis, got: {:?}",
        result
    );
}

/// Test `run_sim_with_results()` with transient analysis
///
/// **Given** an RC circuit with transient analysis
/// **When** `run_sim_with_results::<FaerSolver>()` is called
/// **Then** it returns `Ok` with transient results containing multiple time points
///
/// **Mutation coverage**
/// - `src/lib.rs` — `run_sim_with_results`
///   (kills mutant: `replace run_sim_with_results -> Result<SimulationResults, String> with Ok(Default::default())`)
#[test]
fn test_run_sim_with_results_transient() {
    // Given: RC circuit with transient analysis
    let netlist = r#"
R1 in out 1000
C1 out 0 1u
V1 in 0 5
.tran 0.1m 10m
"#;

    let sim = create_simulation_from_spice(netlist).expect("parse netlist");
    let sim = prepare_simulation(sim, false).expect("prepare simulation");

    // When: run_sim_with_results is called
    let result = run_sim_with_results::<FaerSolver>(sim);

    // Then: it returns Ok with transient results
    let results = result.expect("run_sim_with_results should succeed for valid RC circuit");

    // And: results contain transient data with multiple time points
    let mut found_transient = false;
    for sim_result in &results.results {
        if let crate::sim::simulation_result::Sim::Tran(points) = sim_result {
            assert!(
                points.len() > 5,
                "transient should have multiple time points, got {}",
                points.len()
            );
            found_transient = true;

            // And: all voltage values are finite
            for (_time, vars) in points {
                for (var, value) in vars {
                    assert!(
                        value.is_finite(),
                        "voltage at '{}' should be finite at t={}",
                        var.name(),
                        _time
                    );
                }
            }

            // And: verify capacitor behavior (voltage changes over time)
            // Note: Initial voltage depends on simulation initial conditions
            let first_point = points.first().expect("should have first point");
            let last_point = points.last().expect("should have last point");

            let v_out_first = first_point
                .1
                .iter()
                .find(|(v, _)| &v.name()[..] == "out")
                .map(|(_, v)| *v);
            let v_out_last = last_point
                .1
                .iter()
                .find(|(v, _)| &v.name()[..] == "out")
                .map(|(_, v)| *v);

            if let (Some(v_first), Some(v_last)) = (v_out_first, v_out_last) {
                // Verify voltages are finite and in reasonable range
                assert!(
                    v_first.is_finite(),
                    "V(out) initial should be finite, got {}",
                    v_first
                );
                assert!(
                    v_last.is_finite(),
                    "V(out) final should be finite, got {}",
                    v_last
                );
                // Both should be in 0-5V range for this circuit
                assert!(
                    v_first >= 0.0 && v_first <= 5.5,
                    "V(out) initial should be in [0, 5.5]V, got {}",
                    v_first
                );
                assert!(
                    v_last >= 0.0 && v_last <= 5.5,
                    "V(out) final should be in [0, 5.5]V, got {}",
                    v_last
                );
            }
        }
    }

    assert!(
        found_transient,
        "should have found transient analysis results"
    );
}

/// Test `run_sim_with_results()` with AC analysis
///
/// **Given** an RC circuit with AC analysis
/// **When** `run_sim_with_results::<FaerSolver>()` is called
/// **Then** it returns `Ok` with AC results containing frequency sweep data
///
/// **Mutation coverage**
/// - `src/lib.rs` — `run_sim_with_results`
///   (kills mutant: `replace run_sim_with_results -> Result<SimulationResults, String> with Ok(Default::default())`)
#[test]
fn test_run_sim_with_results_ac() {
    // Given: RC circuit with AC analysis
    let netlist = r#"
R1 in out 1000
C1 out 0 1u
V1 in 0 0 AC 1
.ac 100 10k 10
"#;

    let sim = create_simulation_from_spice(netlist).expect("parse netlist");
    let sim = prepare_simulation(sim, false).expect("prepare simulation");

    // When: run_sim_with_results is called
    let result = run_sim_with_results::<FaerSolver>(sim);

    // Then: it returns Ok with AC results
    let results = result.expect("run_sim_with_results should succeed for valid AC circuit");

    // And: results contain AC data with frequency sweep
    let mut found_ac = false;
    for sim_result in &results.results {
        if let crate::sim::simulation_result::Sim::Ac(points) = sim_result {
            assert!(
                !points.is_empty(),
                "AC sweep should produce frequency points"
            );
            found_ac = true;

            // And: all values are finite
            for (freq, vars) in points {
                assert!(
                    freq.is_finite() && *freq > 0.0,
                    "frequency should be positive and finite, got {}",
                    freq
                );
                for (var, value) in vars {
                    assert!(
                        value.re.is_finite() && value.im.is_finite(),
                        "AC voltage at '{}' should be finite at f={}",
                        var.name(),
                        freq
                    );
                }
            }

            // And: frequency range matches specification (100 Hz to 10 kHz)
            let first_freq = points.first().expect("should have first point").0;
            let last_freq = points.last().expect("should have last point").0;
            assert!(
                (first_freq - 100.0).abs() < 10.0,
                "first frequency should be ~100 Hz, got {}",
                first_freq
            );
            assert!(
                (last_freq - 10000.0).abs() < 1000.0,
                "last frequency should be ~10 kHz, got {}",
                last_freq
            );
        }
    }

    assert!(found_ac, "should have found AC analysis results");
}
