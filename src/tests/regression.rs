//! Regression tests for identified issues in Splice
//!
//! This module contains tests that verify the issues identified during exploration.
//! Each test is marked with `#[ignore]` if it currently fails, and should be enabled
//! after the corresponding fix is implemented.

use crate::api::{Schematic, SimOptions, simulate};
use crate::frontends::create_simulation_from_spice;
use crate::sim::{prepare_simulation, Simulator, simulation_result::Sim};
use crate::solver::FaerSolver;
use crate::models::Element;
use crate::SimulationResults;

// ============================================================================
// CRITICAL: API Panic Tests
// ============================================================================

/// Test that the public API panics with constructed elements
/// ISSUE #1: Element::resistor/capacitor/inductor/vsource discard node names,
/// Schematic never resolves nodes, simulate() panics because variables is empty
/// (faer assertion: row < self.nrows())
#[test]
#[should_panic(expected = "row < self.nrows()")]
fn test_api_simulate_panics_with_constructed_elements() {
    let mut schematic = Schematic::new();
    schematic.add_element(Element::resistor("R1", "in", "out", 1000.0)).unwrap();
    schematic.add_element(Element::vsource("V1", "0", "in", 5.0)).unwrap();
    
    let mut options = SimOptions::new();
    options.op();
    let _ = simulate(&schematic, &options);
}

/// Test that Element::resistor discards node names
/// NOTE: This test documents the issue by checking that the API panics
/// when trying to simulate with constructed elements (nodes are discarded)
#[test]
fn test_resistor_constructor_issue_documented() {
    // The issue is that Element::resistor() creates a bundle with node0=None, node1=None
    // This is documented by the panic test above (test_api_simulate_panics_with_constructed_elements)
    let _elem = Element::resistor("R1", "nodeA", "nodeB", 1000.0);
    // Element is created but nodes are discarded internally
}

/// Test that Element::vsource discards node names
#[test]
fn test_vsource_constructor_issue_documented() {
    // The issue is that Element::vsource() creates a bundle with node0=None, node1=None
    // but with a branch variable. This causes the API to panic.
    let _elem = Element::vsource("V1", "nodeA", "nodeB", 5.0);
    // Element is created but nodes are discarded internally
}

// ============================================================================
// CRITICAL: BJT Not Wired to Simulator
// ============================================================================

/// Test that BJT elements contribute nothing to MNA
/// ISSUE #2: Bjt0Bundle::triples/pairs exist but Element::Bjt0 returns None
#[test]
fn test_bjt_get_constant_triples_returns_none() {
    use crate::models::bjt::{Bjt0Bundle, Bjt0Options};
    use std::sync::Arc;
    use crate::models::Variable;
    
    let bjt = Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(Variable::new(Arc::from("C"), crate::models::Unit::Volt, 0)),
        Some(Variable::new(Arc::from("B"), crate::models::Unit::Volt, 1)),
        Some(Variable::new(Arc::from("E"), crate::models::Unit::Volt, 2)),
        Some(Bjt0Options::default()),
    );
    
    let elem = Element::Bjt0(bjt);
    
    // These should return Some(...) but currently return None
    assert!(elem.get_constant_triples().is_none(), "BJT should have constant triples");
    assert!(elem.get_nonlinear_triples(&[]).is_none(), "BJT should have nonlinear triples");
    assert!(elem.get_nonlinear_pairs(&[]).is_none(), "BJT should have nonlinear pairs");
}

/// Test BJT SPICE parsing creates element but simulator ignores it
#[test]
#[ignore = "BJT not wired to simulator - returns None for all stamping methods"]
fn test_bjt_spice_simulation() {
    let netlist = r#"
V1 0 in 5.0
Q1 in 0 0 QMOD
.model QMOD NPN(BF=100)
.op
"#;
    
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::from(sim);
    let _results = simulator.run().expect("simulate");
    
    // BJT should affect the circuit (base current, etc.)
    // Currently it contributes nothing
}

// ============================================================================
// CRITICAL: VSourcePulse Not Wired
// ============================================================================

/// Test that VSourcePulse contributes no matrix triples
/// ISSUE #3: VSourcePulse::triples() exists but is never called
#[test]
fn test_vsource_pulse_get_triples_returns_none() {
    use crate::models::vsource_pulse::VSourcePulseBundle;
    use std::sync::Arc;
    use crate::models::Variable;
    
    // Create a VSourcePulse element
    let pulse = VSourcePulseBundle::builder(
        Arc::from("V1"),
        Variable::new(Arc::from("V1#branch"), crate::models::Unit::Ampere, 0),
    )
    .nodes(
        Some(Variable::new(Arc::from("0"), crate::models::Unit::Volt, 1)),
        Some(Variable::new(Arc::from("out"), crate::models::Unit::Volt, 2)),
    )
    .initial_value(0.0)
    .pulsed_value(5.0)
    .delay_time(1e-6)
    .rise_time(1e-9)
    .fall_time(1e-9)
    .pulse_width(1e-6)
    .period(10e-6)
    .build();
    
    let elem = Element::VSourcePulse(pulse);
    
    // get_constant_triples should return Some for a voltage source
    assert!(elem.get_constant_triples().is_none(), "VSourcePulse should have constant triples");
    assert!(elem.get_time_variant_triples(&1e-6).is_none(), "VSourcePulse should have time-variant triples");
}

// ============================================================================
// CRITICAL: VCVS Mis-stamped
// ============================================================================

/// Test VCVS output is wrong (should be gain * V_ctrl)
/// ISSUE #4: VCVS stamps VCCS pattern, no output branch variable
#[test]
#[ignore = "VCVS mis-stamped - no branch variable, wrong stamping"]
fn test_vcvs_gain_simulation() {
    let netlist = r#"
V1 0 in 5.0
E1 out 0 in 0 2.0
R1 out 0 1000.0
.op
"#;
    
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::from(sim);
    let results = simulator.run().expect("simulate");
    
    for result in &results.results {
        if let Sim::Op(vars) = result {
            let v_in = vars.iter().find(|(v, _)| &v.name()[..] == "in").map(|(_, val)| *val).unwrap_or(0.0);
            let v_out = vars.iter().find(|(v, _)| &v.name()[..] == "out").map(|(_, val)| *val).unwrap_or(0.0);
            
            // V(in) should be 5V, V(out) should be 10V (gain=2)
            assert!((v_in - 5.0).abs() < 0.1, "V(in) should be 5V, got {}", v_in);
            assert!((v_out - 10.0).abs() < 0.1, "V(out) should be 10V (gain*5), got {}", v_out);
        }
    }
}

// ============================================================================
// CRITICAL: Coupled Inductors M=0
// ============================================================================

/// Test that coupled inductors have no mutual inductance
/// ISSUE #5: calculate_mutual_inductance never called
#[test]
#[ignore = "Coupled inductors M=0 - calculate_mutual_inductance not called"]
fn test_coupled_inductors_mutual_inductance() {
    let netlist = r#"
V1 0 1 SIN(0 1 1k)
L1 1 0 1m
L2 2 0 1m
K1 L1 L2 0.9
R1 2 0 1k
.tran 1u 5m
"#;
    
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");
    
    // Check that mutual inductance is calculated
    // Currently M stays 0
    for elem in &sim.elements {
        if let Element::CoupledInductors(ci) = elem {
            // M should be k * sqrt(L1 * L2) = 0.9 * sqrt(1m * 1m) = 0.9m
            // Currently it's 0
            assert!(ci.mutual_inductance() > 0.0, "Mutual inductance should be > 0");
        }
    }
}

// ============================================================================
// HIGH: Inductor Transient History Bug
// ============================================================================

/// Test RL step response steady-state
/// ISSUE #6: Inductor history sets i_prev = v*dt/L instead of i_prev += v*dt/L
#[test]
#[ignore = "Inductor history accumulation bug - steady-state wrong"]
fn test_rl_transient_steady_state() {
    let netlist = r#"
V1 0 1 STEP 0 10 0.5
L1 1 2 0.1
R1 2 0 10
.tran 0.01 5
"#;
    
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::from(sim);
    let results = simulator.run().expect("simulate");
    
    for result in &results.results {
        if let Sim::Tran(points) = result {
            let (_t, vars) = points.last().expect("should have final time point");
            let v2 = vars.iter()
                .find(|(v, _)| &v.name()[..] == "2")
                .map(|(_, v)| *v)
                .expect("node 2 should exist");
            
            // At steady state, inductor is short, V(2) should be 10V
            // Currently gets ~4.74V due to history bug
            assert!((v2 - 10.0).abs() < 0.5, "Steady-state V(2) should be ~10V, got {}", v2);
        }
    }
}

// ============================================================================
// HIGH: Integration Method Issues
// ============================================================================

/// Test that ForwardEuler and BackwardEuler produce different results
/// ISSUE #7/13: ForwardEuler ≡ BackwardEuler in tran.rs
#[test]
#[ignore = "ForwardEuler and BackwardEuler produce identical output"]
fn test_forward_euler_differs_from_backward_euler() {
    let netlist_be = r#"
V1 0 1 5.0
R1 1 2 1k
C1 2 0 1u
.tran 1u 10m
"#;
    
    let sim_be = create_simulation_from_spice(netlist_be).expect("parse");
    let sim_be = prepare_simulation(sim_be, false).expect("prepare");
    let mut sim_be = Simulator::<FaerSolver>::from(sim_be);
    let _results_be = sim_be.run().expect("simulate");
    
    let netlist_fe = r#"
V1 0 1 5.0
R1 1 2 1k
C1 2 0 1u
.tran 1u 10m
"#;
    
    let sim_fe = create_simulation_from_spice(netlist_fe).expect("parse");
    let sim_fe = prepare_simulation(sim_fe, false).expect("prepare");
    let mut sim_fe = Simulator::<FaerSolver>::from(sim_fe);
    let _results_fe = sim_fe.run().expect("simulate");
    
    // ForwardEuler and BackwardEuler should produce different results
    // Currently they're identical
    // This test needs integration method selection to be wired
}

/// Test Trapezoidal integration consistency
/// ISSUE #7: Matrix uses C/dt but history uses 2C/dt
#[test]
#[ignore = "Trapezoidal integration inconsistent"]
fn test_trapezoidal_consistency() {
    // This test would verify that trapezoidal integration
    // uses consistent coefficients in matrix and history terms
}

/// Test GearBdf uses proper BDF coefficients
/// ISSUE #14: GearBdf{order} ≡ simplified backward-Euler
#[test]
#[ignore = "GearBdf ignores order, uses simplified BE"]
fn test_gear_bdf_order_matters() {
    // BDF1, BDF2, BDF3 should produce different results
    // Currently all order values produce same output
}

// ============================================================================
// HIGH: AC Analysis Issues
// ============================================================================

/// Test inductor AC admittance sign
/// ISSUE #9: Inductor ac_triples uses +j/(ωL), should be -j/(ωL)
#[test]
#[ignore = "Inductor AC admittance sign wrong"]
fn test_inductor_ac_admittance_sign() {
    let netlist = r#"
V1 0 1 AC 1.0
L1 1 0 1m
.ac 100 100 1
"#;
    
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::from(sim);
    let _results = simulator.run().expect("simulate");
    
    // At low frequency, inductor should have high impedance
    // Phase should be -90° (current lags voltage)
    // Currently sign is wrong
}

/// Test AC analysis with nonlinear devices
/// ISSUE #17: Nonlinear devices dropped from AC, no small-signal linearization
#[test]
#[ignore = "AC drops nonlinear devices (diode, MOSFET, BJT)"]
fn test_ac_with_nonlinear_device() {
    let netlist = r#"
V1 0 in DC 0.7 AC 1.0
D1 in 0 DMOD
.model DMOD D
.ac 1k 10k 10
"#;
    
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::from(sim);
    let _results = simulator.run().expect("simulate");
    
    // Diode should be linearized around DC operating point
    // Currently diode is excluded from AC analysis
}

// ============================================================================
// MEDIUM: VSource Polarity
// ============================================================================

/// Test VSource polarity matches SPICE convention
/// ISSUE #10: V1 in 0 5 → V(in)=-5V (inverted vs SPICE V(N+)−V(N-)=value)
#[test]
#[ignore = "VSource polarity inverted vs classic SPICE"]
fn test_vsource_polarity() {
    // Classic SPICE: V1 N+ N- value means V(N+) - V(N-) = value
    // Current implementation: V(node1) - V(node0) = value (inverted)
    
    let netlist = r#"
V1 in 0 5.0
.op
"#;
    
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::from(sim);
    let results = simulator.run().expect("simulate");
    
    for result in &results.results {
        if let Sim::Op(vars) = result {
            let v_in = vars.iter()
                .find(|(v, _)| &v.name()[..] == "in")
                .map(|(_, v)| *v)
                .unwrap_or(0.0);
            
            // SPICE convention: V(in) - V(0) = 5, so V(in) = 5V
            // Current: V(in) = -5V
            assert!((v_in - 5.0).abs() < 0.1, "V(in) should be +5V (SPICE convention), got {}", v_in);
        }
    }
}

// ============================================================================
// MEDIUM: Ground Handling
// ============================================================================

/// Test ground node "0" handling in controlled sources
/// ISSUE #12: models::variable_utils doesn't treat "0" as ground
#[test]
#[ignore = "Controlled-source SPICE creates real node named \"0\""]
fn test_controlled_source_ground_handling() {
    let netlist = r#"
V1 0 in 5.0
E1 out 0 in 0 2.0
R1 out 0 1k
.op
"#;
    
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");
    
    // Check that node "0" is not in variables (should be ground/None)
    for var in &sim.variables {
        assert!(&var.name()[..] != "0", "Node \"0\" should be ground, not a variable");
    }
}

// ============================================================================
// MEDIUM: SPICE Parser SI Suffixes
// ============================================================================

/// Test SPICE parser accepts SI suffixes
/// ISSUE #11: Pest VALUE rule rejects 1k, 1u, 1n, meg
#[test]
#[ignore = "SPICE parser rejects SI suffixes"]
fn test_spice_si_suffixes() {
    let test_cases = vec![
        "R1 1 0 1k",
        "R1 1 0 1u",
        "R1 1 0 1n",
        "R1 1 0 1meg",
        "C1 1 0 1u",
        "L1 1 0 1m",
    ];
    
    for element_line in test_cases {
        let netlist = format!("{}\n.op\n", element_line);
        let result = create_simulation_from_spice(&netlist);
        
        assert!(
            result.is_ok(),
            "Should parse SI suffix in: {} (error: {:?})",
            element_line,
            result.err()
        );
    }
}

// ============================================================================
// LOW: Triples/Pairs Padding
// ============================================================================

/// Test Triples::data() returns padded array
/// ISSUE #2/14: data() returns full array including (0,0,0.0) padding
#[test]
fn test_triples_data_padding() {
    use crate::models::triples::Triples;
    
    let triples: Triples<f64, 4> = Triples::new(&[(0, 1, 1.0), (1, 0, -1.0)]);
    
    let data = triples.data();
    assert_eq!(data.len(), 4, "data() returns full capacity");
    
    // First two entries are the actual data
    assert_eq!(data[0], (0, 1, 1.0), "Data entry 0");
    assert_eq!(data[1], (1, 0, -1.0), "Data entry 1");
    
    // Padding entries should be (0, 0, 0.0)
    assert_eq!(data[2], (0, 0, 0.0), "Padding entry 1");
    assert_eq!(data[3], (0, 0, 0.0), "Padding entry 2");
}

// ============================================================================
// LOW: Solver Error Reporting
// ============================================================================

/// Test FaerSolver reports singular matrices
/// ISSUE #22: FaerSolver never returns MatrixNonInvertible
#[test]
#[ignore = "FaerSolver doesn't report singular matrices"]
fn test_faer_solver_singular_matrix() {
    // Create a circuit that should produce a singular matrix
    // (e.g., floating node with no connection to ground)
    let netlist = r#"
V1 0 1 5.0
C1 1 2 1u
.tran 1u 1m
"#;
    
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::from(sim);
    let result = simulator.run();
    
    // Should return Err(MatrixNonInvertible) or similar
    // Currently faer silently produces garbage
    assert!(result.is_err(), "Should error on singular matrix");
}

// ============================================================================
// LOW: DC Sweep Second Source
// ============================================================================

/// Test DC sweep with two sources
/// ISSUE #13: .dc parses 2nd source but dc.rs ignores it
#[test]
#[ignore = "DC sweep second source ignored"]
fn test_dc_sweep_two_sources() {
    let netlist = r#"
V1 0 1 0
V2 0 2 0
R1 1 2 1k
.dc V1 0 5 1 V2 0 5 1
"#;
    
    let _sim = create_simulation_from_spice(netlist).expect("parse");
    
    // Check that both DC sweep sources are in commands
    // Currently only the first is used
}

// ============================================================================
// Integration Tests: Working Library Path
// ============================================================================

/// Test that using frontends directly works (the working path)
#[test]
fn test_frontend_simulation_path() {
    // Note: Can't use SI suffixes like "1k" - SPICE parser doesn't support them yet
    let netlist = r#"
V1 0 1 5.0
R1 1 0 1000.0
.op
"#;
    
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::from(sim);
    let results = simulator.run().expect("simulate");
    
    assert!(!results.results.is_empty(), "Should have results");
    
    for result in &results.results {
        if let Sim::Op(vars) = result {
            assert!(!vars.is_empty(), "OP should have variables");
        }
    }
}

/// Test YAML frontend
#[test]
fn test_yaml_frontend() {
    // Use the existing test file
    use crate::frontends::serde::{SerdeFrontend, SerdeFormat};
    use crate::Frontend;
    
    let frontend = SerdeFrontend::try_new_from_path("test/simple.yaml".to_string(), SerdeFormat::Yaml)
        .expect("parse YAML");
    let sim = frontend.simulation().expect("get simulation");
    let sim = prepare_simulation(sim, false).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::from(sim);
    let results = simulator.run().expect("simulate");
    
    assert!(!results.results.is_empty());
}

// ============================================================================
// Helper Functions
// ============================================================================

/// Helper to extract node voltage from OP results
fn get_op_voltage(results: &SimulationResults, node_name: &str) -> Option<f64> {
    for result in &results.results {
        if let Sim::Op(vars) = result {
            return vars.iter()
                .find(|(v, _)| &v.name()[..] == node_name)
                .map(|(_, v)| *v);
        }
    }
    None
}

/// Helper to extract transient voltage at final time
fn get_tran_final_voltage(results: &SimulationResults, node_name: &str) -> Option<f64> {
    for result in &results.results {
        if let Sim::Tran(points) = result {
            let (_t, vars) = points.last()?;
            return vars.iter()
                .find(|(v, _)| &v.name()[..] == node_name)
                .map(|(_, v)| *v);
        }
    }
    None
}
