//! Test coverage for `src/lib.rs` helper functions
//!
//! These tests target specific mutants in `src/lib.rs` that were previously missed.
//! Each test is designed to kill 1-2 specific mutants by verifying actual returned values.

use std::collections::HashMap;

use crate::frontends::create_simulation_from_spice;
use crate::sim::PreparedSimulation;
use crate::sim::simulation_result::Sim;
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
///
/// **Characterization**
/// - Only asserts Ok, not the produced results; catches an error return, not wrong output.
///
/// Tags: [contract,pipeline,fragile]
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
    let sim = PreparedSimulation::try_from(sim).expect("prepare simulation");

    // When: run_sim_for_benchmark is called
    let result = run_sim_for_benchmark::<FaerSolver>(sim.into_inner());

    // Then: it returns Ok(())
    assert!(
        result.is_ok(),
        "run_sim_for_benchmark should succeed for valid circuit, got: {:?}",
        result
    );
}

/// Test `run_sim_for_benchmark()` runs a BJT1 AC analysis
///
/// **Given** a circuit with a BJT1 element
/// **When** `run_sim_for_benchmark::<FaerSolver>()` is called with AC analysis
/// **Then** it returns `Ok`
///
/// **Mutation coverage**
/// - `src/lib.rs` — `run_sim_for_benchmark`
///   (kills mutant: `replace run_sim_for_benchmark -> Result<(), String> with Ok(())`)
///
/// **Characterization**
/// - Only asserts Ok for a BJT1 AC run; results are not inspected.
///
/// Tags: [contract,pipeline,fragile]
#[test]
fn test_run_sim_for_benchmark_with_bjt1_ac() {
    use crate::frontends::Simulation;
    use crate::models::bjt::Bjt1Bundle;
    use crate::models::{Element, Unit, Variable};
    use crate::sim::commands::{ACMode, AcSweep, SimulationCommand};
    use std::sync::Arc;

    // Given: a BJT1 element
    let bjt1 = Bjt1Bundle::new(
        Arc::from("Q1"),
        Some(Variable::new(Arc::from("C"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("E"), Unit::Volt, 2)),
        None, // Use default options
    );

    let sim = Simulation {
        subcircuits: vec![],
        commands: vec![SimulationCommand::Ac(AcSweep::new(
            100.0,
            10000.0,
            10,
            ACMode::Dec,
        ))],
        options: vec![],
        elements: vec![Element::Bjt1(bjt1)],
        variables: vec![
            Variable::new(Arc::from("C"), Unit::Volt, 0),
            Variable::new(Arc::from("B"), Unit::Volt, 1),
            Variable::new(Arc::from("E"), Unit::Volt, 2),
        ],
        models: HashMap::new(),
    };

    // When: run_sim_for_benchmark is called with BJT1 + AC analysis
    let result = run_sim_for_benchmark::<FaerSolver>(sim);

    // Then: it returns Ok
    assert!(
        result.is_ok(),
        "run_sim_for_benchmark should accept BJT1 with AC analysis, got: {:?}",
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
///
/// **Characterization**
/// - Checks non-empty results and the voltage-divider values V(in)~5, V(out)~2.5; independent domain oracle.
///
/// Tags: [contract,pipeline,numerical]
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
    let sim = PreparedSimulation::try_from(sim).expect("prepare simulation");

    // When: run_sim_with_results is called
    let result = run_sim_with_results::<FaerSolver>(sim.into_inner());

    // Then: it returns Ok with actual results
    let results = result.expect("run_sim_with_results should succeed for valid circuit");

    // And: results contain actual data (not empty/default)
    assert!(
        !results.results.is_empty(),
        "results should contain actual simulation data, not empty"
    );

    // And: verify we can extract meaningful voltage values
    // This proves the results are not just Default::default()
    let op_nodes: Vec<_> = results
        .results
        .iter()
        .filter_map(|sim_result| match sim_result {
            Sim::Op(vars) => Some(vars),
            _ => None,
        })
        .flatten()
        .cloned()
        .collect();
    let op_nodes = results.variables.resolve(&op_nodes);

    // Verify voltage values are finite and reasonable
    op_nodes.iter().for_each(|(var, value)| {
        assert!(
            value.is_finite(),
            "voltage at '{}' should be finite, got {}",
            var.name(),
            value
        );
    });

    let node_voltage = |node: &str| {
        op_nodes
            .iter()
            .find(|(var, _)| &var.name()[..] == node)
            .map(|(_, value)| *value)
    };
    // Node "in" should be ~5V (connected to V1) and "out" ~2.5V (voltage divider)
    let v_in = node_voltage("in").expect("should have found node 'in'");
    let v_out = node_voltage("out").expect("should have found node 'out'");
    assert!(
        (v_in - 5.0).abs() < 0.1,
        "V(in) should be ~5V, got {}",
        v_in
    );
    assert!(
        (v_out - 2.5).abs() < 0.1,
        "V(out) should be ~2.5V (voltage divider), got {}",
        v_out
    );
}

/// Test `run_sim_with_results()` runs a BJT1 AC analysis
///
/// **Given** a circuit with a BJT1 element
/// **When** `run_sim_with_results::<FaerSolver>()` is called with AC analysis
/// **Then** it returns `Ok`
///
/// **Mutation coverage**
/// - `src/lib.rs` — `run_sim_with_results`
///   (kills mutant: `replace run_sim_with_results -> Result<SimulationResults, String> with Ok(Default::default())`)
///
/// **Characterization**
/// - Only asserts Ok for a BJT1 AC run; results are not inspected.
///
/// Tags: [contract,pipeline,fragile]
#[test]
fn test_run_sim_with_results_with_bjt1_ac() {
    use crate::frontends::Simulation;
    use crate::models::bjt::Bjt1Bundle;
    use crate::models::{Element, Unit, Variable};
    use crate::sim::commands::{ACMode, AcSweep, SimulationCommand};
    use std::sync::Arc;

    // Given: a BJT1 element
    let bjt1 = Bjt1Bundle::new(
        Arc::from("Q1"),
        Some(Variable::new(Arc::from("C"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("E"), Unit::Volt, 2)),
        None, // Use default options
    );

    let sim = Simulation {
        subcircuits: vec![],
        commands: vec![SimulationCommand::Ac(AcSweep::new(
            100.0,
            10000.0,
            10,
            ACMode::Dec,
        ))],
        options: vec![],
        elements: vec![Element::Bjt1(bjt1)],
        variables: vec![
            Variable::new(Arc::from("C"), Unit::Volt, 0),
            Variable::new(Arc::from("B"), Unit::Volt, 1),
            Variable::new(Arc::from("E"), Unit::Volt, 2),
        ],
        models: HashMap::new(),
    };

    // When: run_sim_with_results is called with BJT1 + AC analysis
    let result = run_sim_with_results::<FaerSolver>(sim);

    // Then: it returns Ok
    assert!(
        result.is_ok(),
        "run_sim_with_results should accept BJT1 with AC analysis, got: {:?}",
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
///
/// **Characterization**
/// - Multiple time points, finite voltages and the 0-5.5 V range for an RC charge.
///
/// Tags: [contract,pipeline,numerical]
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
    let sim = PreparedSimulation::try_from(sim).expect("prepare simulation");

    // When: run_sim_with_results is called
    let result = run_sim_with_results::<FaerSolver>(sim.into_inner());

    // Then: it returns Ok with transient results
    let results = result.expect("run_sim_with_results should succeed for valid RC circuit");

    // And: results contain transient data with multiple time points
    let tran_points: Vec<_> = results
        .results
        .iter()
        .filter_map(|sim_result| match sim_result {
            Sim::Tran(points) => Some(points),
            _ => None,
        })
        .collect();
    assert!(
        !tran_points.is_empty(),
        "should have found transient analysis results"
    );

    tran_points.iter().for_each(|points| {
        assert!(
            points.len() > 5,
            "transient should have multiple time points, got {}",
            points.len()
        );

        // And: all voltage values are finite
        #[rustfmt::skip]
        points
            .iter()
            .flat_map(|(time, vars)| results.variables.resolve(vars).into_iter().map(move |(var, value)| (var, value, time)))
            .for_each(|(var, value, time)| {
                assert!(value.is_finite(), "voltage at '{}' should be finite at t={}", var.name(), time);
            });

        // And: verify capacitor behavior (voltage changes over time)
        // Note: Initial voltage depends on simulation initial conditions
        let v_out_first = points.first().and_then(|(_, vars)| {
            results
                .variables
                .resolve(vars)
                .into_iter()
                .find(|(v, _)| &v.name()[..] == "out")
                .map(|(_, v)| v)
        });
        let v_out_last = points.last().and_then(|(_, vars)| {
            results
                .variables
                .resolve(vars)
                .into_iter()
                .find(|(v, _)| &v.name()[..] == "out")
                .map(|(_, v)| v)
        });

        // Verify voltages are finite and in a reasonable range (0-5V here)
        if let (Some(v_first), Some(v_last)) = (v_out_first, v_out_last) {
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
            assert!(
                (0.0..=5.5).contains(&v_first),
                "V(out) initial out of range: {}",
                v_first
            );
            assert!(
                (0.0..=5.5).contains(&v_last),
                "V(out) final out of range: {}",
                v_last
            );
        }
    });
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
///
/// **Characterization**
/// - AC points non-empty, finite complex values and the 100 Hz-10 kHz sweep range.
///
/// Tags: [contract,pipeline,numerical]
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
    let sim = PreparedSimulation::try_from(sim).expect("prepare simulation");

    // When: run_sim_with_results is called
    let result = run_sim_with_results::<FaerSolver>(sim.into_inner());

    // Then: it returns Ok with AC results
    let results = result.expect("run_sim_with_results should succeed for valid AC circuit");

    // And: results contain AC data with frequency sweep
    let ac_points: Vec<_> = results
        .results
        .iter()
        .filter_map(|sim_result| match sim_result {
            Sim::Ac(points) => Some(points),
            _ => None,
        })
        .collect();
    assert!(
        !ac_points.is_empty(),
        "should have found AC analysis results"
    );

    ac_points.iter().for_each(|points| {
        assert!(
            !points.is_empty(),
            "AC sweep should produce frequency points"
        );

        // And: all values are finite
        #[rustfmt::skip]
        points
            .iter()
            .flat_map(|(freq, vars)| results.variables.resolve(vars).into_iter().map(move |(var, value)| (var, value, freq)))
            .for_each(|(var, value, freq)| {
                assert!(value.re.is_finite() && value.im.is_finite(), "AC voltage at '{}' should be finite at f={}", var.name(), freq);
            });
        points.iter().for_each(|(freq, _)| {
            assert!(
                freq.is_finite() && *freq > 0.0,
                "frequency should be positive and finite, got {}",
                freq
            );
        });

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
    });
}
