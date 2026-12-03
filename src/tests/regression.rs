//! Regression tests for identified issues in Splice
//!
//! Tests marked `#[ignore = "..."]` document known bugs/unimplemented behavior.
//! Remove `#[ignore]` after the corresponding fix is implemented.

use crate::SimulationResults;
use crate::api::{Schematic, SimOptions, simulate};
use crate::frontends::create_simulation_from_spice;
use crate::models::Element;
use crate::sim::{Simulator, prepare_simulation, simulation_result::Sim};
use crate::solver::FaerSolver;

// ============================================================================
// CRITICAL: API Panic Tests
// ============================================================================

/// ISSUE #1: Element constructors discard node names, Schematic never resolves
/// nodes, simulate() panics because variables is empty.
#[test]
#[should_panic(expected = "row < self.nrows()")]
fn test_api_simulate_panics_with_constructed_elements() {
    let mut schematic = Schematic::new();
    schematic
        .add_element(Element::resistor("R1", "in", "out", 1000.0))
        .unwrap();
    schematic
        .add_element(Element::vsource("V1", "0", "in", 5.0))
        .unwrap();

    let mut options = SimOptions::new();
    options.op();
    let _ = simulate(&schematic, &options).unwrap();
}

/// Documents that Element::resistor() currently discards node names.
#[test]
fn test_resistor_constructor_issue_documented() {
    let elem = Element::resistor("R1", "nodeA", "nodeB", 1000.0);
    // Nodes are discarded by the constructor today; element exists but is not
    // connectable through the public Schematic API.
    assert_eq!(&elem.name()[..], "R1");
}

/// Documents that Element::vsource() currently discards node names.
#[test]
fn test_vsource_constructor_issue_documented() {
    let elem = Element::vsource("V1", "nodeA", "nodeB", 5.0);
    assert_eq!(&elem.name()[..], "V1");
}

// ============================================================================
// CRITICAL: BJT Not Wired to Simulator
// ============================================================================

/// ISSUE #2: Bjt0Bundle::triples/pairs exist but Element::Bjt0 returns None.
#[test]
fn test_bjt_get_constant_triples_returns_none() {
    use crate::models::Variable;
    use crate::models::bjt::{Bjt0Bundle, Bjt0Options};
    use std::sync::Arc;

    let bjt = Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(Variable::new(Arc::from("C"), crate::models::Unit::Volt, 0)),
        Some(Variable::new(Arc::from("B"), crate::models::Unit::Volt, 1)),
        Some(Variable::new(Arc::from("E"), crate::models::Unit::Volt, 2)),
        Some(Bjt0Options::default()),
    );

    let elem = Element::Bjt0(bjt);

    // Current behavior: BJT stamping is not wired into Element dispatch.
    assert!(
        elem.get_constant_triples().is_none(),
        "BJT currently has no constant triples through Element"
    );
    assert!(
        elem.get_nonlinear_triples(&[]).is_none(),
        "BJT currently has no nonlinear triples through Element"
    );
    assert!(
        elem.get_nonlinear_pairs(&[]).is_none(),
        "BJT currently has no nonlinear pairs through Element"
    );
}

/// ISSUE #2: BJT is parsed but should affect simulation once wired.
#[test]
#[ignore = "known issue: BJT model is not wired into simulator stamping"]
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
    let results = simulator.run().expect("simulate");

    // Once wired, BJT should participate and produce a valid OP result.
    let v_in = get_op_voltage(&results, "in").expect("node in should exist");
    assert!(v_in.is_finite(), "V(in) should be finite, got {v_in}");
}

// ============================================================================
// CRITICAL: VSourcePulse Not Wired
// ============================================================================

/// ISSUE #3: VSourcePulse::triples() exists but is never called by Element.
#[test]
fn test_vsource_pulse_get_triples_returns_none() {
    use crate::models::Variable;
    use crate::models::vsource_pulse::VSourcePulseBundle;
    use std::sync::Arc;

    let pulse = VSourcePulseBundle::builder(
        Arc::from("V1"),
        Variable::new(Arc::from("V1#branch"), crate::models::Unit::Ampere, 0),
    )
    .nodes(
        Some(Variable::new(Arc::from("0"), crate::models::Unit::Volt, 1)),
        Some(Variable::new(
            Arc::from("out"),
            crate::models::Unit::Volt,
            2,
        )),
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

    // Current behavior: pulse source not wired into Element stamping.
    assert!(
        elem.get_constant_triples().is_none(),
        "VSourcePulse currently has no constant triples through Element"
    );
    assert!(
        elem.get_time_variant_triples(&1e-6).is_none(),
        "VSourcePulse currently has no time-variant triples through Element"
    );
}

// ============================================================================
// CRITICAL: VCVS Mis-stamped
// ============================================================================

/// ISSUE #4: VCVS stamps VCCS pattern, no output branch variable.
#[test]
#[ignore = "known issue: VCVS is mis-stamped"]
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

    let v_in = get_op_voltage(&results, "in").expect("node in should exist");
    let v_out = get_op_voltage(&results, "out").expect("node out should exist");

    // SPICE: V(in)=5V, V(out)=gain*V(in)=10V.
    assert!((v_in - 5.0).abs() < 0.1, "V(in) should be 5V, got {v_in}");
    assert!(
        (v_out - 10.0).abs() < 0.1,
        "V(out) should be 10V (gain*5), got {v_out}"
    );
}

// ============================================================================
// CRITICAL: Coupled Inductors M=0
// ============================================================================

/// ISSUE #5: calculate_mutual_inductance never called during setup.
#[test]
fn test_coupled_inductors_mutual_inductance() {
    let netlist = r#"
V1 0 1 1
L1 1 0 0.001
L2 2 0 0.001
K1 L1 L2 0.9
R1 2 0 1000
.tran 0.000001 0.005
"#;

    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");

    let mut found = false;
    for elem in &sim.elements {
        if let Element::CoupledInductors(ci) = elem {
            found = true;
            let expected = 0.9_f64 * (0.001_f64 * 0.001_f64).sqrt();
            assert!(
                (ci.mutual_inductance() - expected).abs() < 1e-12,
                "Mutual inductance should be {expected}, got {}",
                ci.mutual_inductance()
            );
        }
    }
    assert!(found, "expected a CoupledInductors element");
}

// ============================================================================
// HIGH: Inductor Transient History Bug
// ============================================================================

/// ISSUE #6: Inductor history sets i_prev = v*dt/L instead of i_prev += v*dt/L.
#[test]
#[ignore = "known issue: inductor transient history accumulation is incorrect"]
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

    let v2 = get_tran_final_voltage(&results, "2").expect("node 2 should exist");
    // At steady state, inductor is short: V(2) should be ~10V.
    assert!(
        (v2 - 10.0).abs() < 0.5,
        "Steady-state V(2) should be ~10V, got {v2}"
    );
}

// ============================================================================
// HIGH: Integration Method Issues
// ============================================================================

/// ISSUE #7/13: ForwardEuler ≡ BackwardEuler in tran.rs.
#[test]
#[ignore = "known issue: ForwardEuler behaves like BackwardEuler / method selection not exposed"]
fn test_forward_euler_differs_from_backward_euler() {
    let netlist = r#"
V1 0 1 5.0
R1 1 2 1000
C1 2 0 0.000001
.tran 0.000001 0.01
"#;

    let sim_be = create_simulation_from_spice(netlist).expect("parse");
    let sim_be = prepare_simulation(sim_be, false).expect("prepare");
    let mut sim_be: Simulator<FaerSolver> = Simulator::from(sim_be);
    let results_be = sim_be.run().expect("simulate");

    // TODO: once integration method selection is exposed in API/frontend,
    // run same circuit with ForwardEuler and compare waveforms.
    let v_be = get_tran_final_voltage(&results_be, "2").expect("node 2 should exist");
    assert!(v_be.is_finite(), "BE final voltage should be finite");
}

/// ISSUE #7: Trapezoidal matrix/history coefficient consistency.
#[test]
#[ignore = "known issue: trapezoidal integration consistency not verified/fixed"]
fn test_trapezoidal_consistency() {
    let netlist = r#"
V1 0 1 5.0
R1 1 2 1000
C1 2 0 0.000001
.tran 0.000001 0.01
"#;
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::from(sim);
    let results = simulator.run().expect("simulate");
    let v2 = get_tran_final_voltage(&results, "2").expect("node 2 should exist");
    // RC should charge toward 5V; exact trapezoidal consistency to be asserted
    // once method selection is exposed.
    assert!(v2 > 0.0 && v2 <= 5.5, "V(2) should be charging, got {v2}");
}

/// ISSUE #14: GearBdf{order} ignores order / simplified.
#[test]
#[ignore = "known issue: GearBdf order handling not implemented"]
fn test_gear_bdf_order_matters() {
    let netlist = r#"
V1 0 1 5.0
R1 1 2 1000
C1 2 0 0.000001
.tran 0.000001 0.01
"#;
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::from(sim);
    let results = simulator.run().expect("simulate");
    let v2 = get_tran_final_voltage(&results, "2").expect("node 2 should exist");
    assert!(v2.is_finite(), "BDF result should be finite");
}

// ============================================================================
// HIGH: AC Analysis Issues
// ============================================================================

/// ISSUE #9: Inductor ac_triples uses +j/(ωL), should be -j/(ωL).
#[test]
fn test_inductor_ac_admittance_sign() {
    // Series R-L divider: V2/V1 = j*w*L / (R + j*w*L).
    // At 100 Hz, R=1, L=1mH => wL=0.628319, phase(V2/V1) ~= +57.86 deg.
    // With wrong sign (+j/(wL), capacitive behavior) phase becomes negative.
    let netlist = r#"
V1 0 1 0 AC 1.0
R1 1 2 1
L1 2 0 0.001
.ac 100 100 1
"#;

    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::from(sim);
    let results = simulator.run().expect("simulate");

    for result in &results.results {
        if let Sim::Ac(points) = result {
            let (_, vars) = points.first().expect("AC point");
            let v1 = vars
                .iter()
                .find(|(v, _)| &v.name()[..] == "1")
                .map(|(_, v)| *v)
                .expect("node 1");
            let v2 = vars
                .iter()
                .find(|(v, _)| &v.name()[..] == "2")
                .map(|(_, v)| *v)
                .expect("node 2");
            let ratio = v2 / v1;
            let phase = ratio.im.atan2(ratio.re).to_degrees();
            let mag = (ratio.re * ratio.re + ratio.im * ratio.im).sqrt();
            let expected_phase = 57.858_f64;
            let expected_mag = 0.531_736_f64;
            assert!(
                (phase - expected_phase).abs() < 1.0,
                "expected inductive phase ~{expected_phase} deg, got {phase} deg"
            );
            assert!(
                (mag - expected_mag).abs() < 1e-3,
                "expected |V2/V1| ~{expected_mag}, got {mag}"
            );
        }
    }
}

/// ISSUE #17: Nonlinear devices dropped from AC, no small-signal linearization.
#[test]
#[ignore = "known issue: nonlinear devices not linearized for AC"]
fn test_ac_with_nonlinear_device() {
    let netlist = r#"
V1 0 in DC 0.7 AC 1.0
D1 in 0 DMOD
.model DMOD D
.ac 1000 10000 10
"#;

    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::from(sim);
    let results = simulator.run().expect("simulate");

    let has_ac = results.results.iter().any(|r| matches!(r, Sim::Ac(_)));
    assert!(has_ac, "AC results should be present");
}

// ============================================================================
// MEDIUM: VSource Polarity
// ============================================================================

/// ISSUE #10: V1 in 0 5 → V(in)=-5V (inverted vs SPICE V(N+)-V(N-)=value).
#[test]
#[ignore = "known issue: VSource polarity inverted vs SPICE convention"]
fn test_vsource_polarity() {
    let netlist = r#"
V1 in 0 5.0
.op
"#;

    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::from(sim);
    let results = simulator.run().expect("simulate");

    let v_in = get_op_voltage(&results, "in").expect("node in should exist");
    // SPICE convention: V(in) - V(0) = 5V.
    assert!(
        (v_in - 5.0).abs() < 0.1,
        "V(in) should be +5V (SPICE convention), got {v_in}"
    );
}

// ============================================================================
// MEDIUM: Ground Handling
// ============================================================================

/// ISSUE #12: models::variable_utils doesn't treat "0" as ground.
#[test]
#[ignore = "known issue: ground handling in controlled sources/variable utils"]
fn test_controlled_source_ground_handling() {
    let netlist = r#"
V1 0 in 5.0
E1 out 0 in 0 2.0
R1 out 0 1000
.op
"#;

    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");

    for var in &sim.variables {
        assert_ne!(
            &var.name()[..],
            "0",
            "Node \"0\" should be ground, not a variable"
        );
    }
}

// ============================================================================
// MEDIUM: SPICE Parser SI Suffixes
// ============================================================================

/// ISSUE #11: Pest VALUE rule rejects 1k, 1u, 1n, meg.
#[test]
fn test_spice_si_suffixes() {
    let test_cases = [
        ("R1 1 0 1k", 1_000.0),
        ("R1 1 0 1u", 1e-6),
        ("R1 1 0 1n", 1e-9),
        ("R1 1 0 1meg", 1_000_000.0),
        ("C1 1 0 1u", 1e-6),
        ("L1 1 0 1m", 1e-3),
    ];

    for (element_line, expected) in test_cases {
        let netlist = format!("{element_line}\n.op\n");
        let sim = create_simulation_from_spice(&netlist)
            .unwrap_or_else(|e| panic!("Should parse SI suffix in: {element_line} (error: {e:?})"));
        let value = match &sim.elements[0] {
            Element::Resistor(r) => r.value(),
            Element::Capacitor(c) => c.value,
            Element::Inductor(l) => l.value,
            other => panic!("unexpected element for {element_line}: {other:?}"),
        };
        assert!(
            (value - expected).abs() < 1e-18_f64.max(expected.abs() * 1e-12_f64),
            "wrong value for {element_line}: got {value}, expected {expected}"
        );
    }
}

// ============================================================================
// LOW: Triples/Pairs Padding
// ============================================================================

/// ISSUE: Triples::data() returns full padded array including (0,0,0.0).
#[test]
fn test_triples_data_padding() {
    use crate::models::triples::Triples;

    let triples: Triples<f64, 4> = Triples::new(&[(0, 1, 1.0), (1, 0, -1.0)]);

    let data = triples.data();
    assert_eq!(data.len(), 4, "data() returns full capacity");
    assert_eq!(data[0], (0, 1, 1.0));
    assert_eq!(data[1], (1, 0, -1.0));
    assert_eq!(data[2], (0, 0, 0.0), "padding entry");
    assert_eq!(data[3], (0, 0, 0.0), "padding entry");
}

// ============================================================================
// LOW: Solver Error Reporting
// ============================================================================

/// ISSUE #22: FaerSolver never returns MatrixNonInvertible.
#[test]
#[ignore = "known issue: singular matrix not reported cleanly by FaerSolver"]
fn test_faer_solver_singular_matrix() {
    let netlist = r#"
V1 0 1 5.0
C1 1 2 0.000001
.tran 0.000001 0.001
"#;

    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::from(sim);
    let result = simulator.run();

    assert!(result.is_err(), "Should error on singular/ill-posed matrix");
}

// ============================================================================
// LOW: DC Sweep Second Source
// ============================================================================

/// ISSUE #13: .dc parses 2nd source but dc.rs ignores it.
#[test]
#[ignore = "known issue: DC sweep with two sources not fully supported"]
fn test_dc_sweep_two_sources() {
    let netlist = r#"
V1 0 1 0
V2 0 2 0
R1 1 2 1000
.dc V1 0 5 1 V2 0 5 1
"#;

    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::from(sim);
    let results = simulator.run().expect("simulate");

    let has_dc = results.results.iter().any(|r| matches!(r, Sim::Dc(_)));
    assert!(has_dc, "DC results should be present");
}

// ============================================================================
// Integration Tests: Working Library Path
// ============================================================================

#[test]
fn test_frontend_simulation_path() {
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

#[test]
fn test_yaml_frontend() {
    use crate::Frontend;
    use crate::frontends::serde::{SerdeFormat, SerdeFrontend};

    let frontend =
        SerdeFrontend::try_new_from_path("test/simple.yaml".to_string(), SerdeFormat::Yaml)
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

fn get_op_voltage(results: &SimulationResults, node_name: &str) -> Option<f64> {
    for result in &results.results {
        if let Sim::Op(vars) = result {
            return vars
                .iter()
                .find(|(v, _)| &v.name()[..] == node_name)
                .map(|(_, v)| *v);
        }
    }
    None
}

fn get_tran_final_voltage(results: &SimulationResults, node_name: &str) -> Option<f64> {
    for result in &results.results {
        if let Sim::Tran(points) = result {
            let (_t, vars) = points.last()?;
            return vars
                .iter()
                .find(|(v, _)| &v.name()[..] == node_name)
                .map(|(_, v)| *v);
        }
    }
    None
}
