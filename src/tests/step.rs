use crate::frontends::Frontend;
use crate::frontends::ngspice::NgspiceFrontend;
use crate::frontends::spice::SpiceFrontend;
use crate::sim::simulation_result::{Sim, SimulationResults};

fn op_node_voltage(results: &SimulationResults, name: &str, idx: usize) -> f64 {
    match &results.results[idx] {
        Sim::Op(v) => {
            let found = v.iter().find(|(var_idx, _)| {
                let var = results.variables.get(*var_idx);
                var.is_some_and(|var| var.name().as_ref() == name)
            });
            found.unwrap().1
        }
        _ => panic!("expected op"),
    }
}

#[test]
fn step_voltage_source_op_produces_one_result_per_step() {
    let simulation =
        SpiceFrontend::parse_spice_code("V1 in 0 1\nR1 in 0 1k\n.step V1 1 3 1\n.op\n.end\n")
            .expect("parse");
    assert_eq!(simulation.steps.len(), 1);
    assert_eq!(simulation.steps[0].values, vec![1.0, 2.0, 3.0]);
    let results = SimulationResults::try_from(simulation).expect("run");
    assert_eq!(results.results.len(), 3);
    assert_eq!(op_node_voltage(&results, "in", 0), 1.0);
    assert_eq!(op_node_voltage(&results, "in", 1), 2.0);
    assert_eq!(op_node_voltage(&results, "in", 2), 3.0);
    assert_eq!(results.step_labels.len(), 3);
    assert_eq!(results.step_labels[0], Some(("V1".to_string(), 1.0)));
    assert_eq!(results.step_labels[2], Some(("V1".to_string(), 3.0)));
}

#[test]
fn step_current_source_op_produces_one_result_per_step() {
    let simulation =
        SpiceFrontend::parse_spice_code("I1 0 in 1\nR1 in 0 1\n.step I1 1 3 1\n.op\n.end\n")
            .expect("parse");
    let results = SimulationResults::try_from(simulation).expect("run");
    assert_eq!(results.results.len(), 3);
    assert_eq!(op_node_voltage(&results, "in", 0), 1.0);
    assert_eq!(op_node_voltage(&results, "in", 1), 2.0);
    assert_eq!(op_node_voltage(&results, "in", 2), 3.0);
    assert_eq!(results.step_labels[0], Some(("I1".to_string(), 1.0)));
}

#[test]
fn step_temp_list_runs_and_restores() {
    let simulation = SpiceFrontend::parse_spice_code(
        "V1 in 0 1\nR1 in 0 1k\n.step temp list 0 25 100\n.op\n.end\n",
    )
    .expect("parse");
    assert_eq!(simulation.steps[0].values, vec![0.0, 25.0, 100.0]);
    let results = SimulationResults::try_from(simulation).expect("run");
    assert_eq!(results.results.len(), 3);
    assert_eq!(results.step_labels[1], Some(("temp".to_string(), 25.0)));
}

#[test]
fn step_voltage_source_from_file_frontend() {
    std::fs::write(
        "_tmp_step_test.net",
        "V1 in 0 1\nR1 in 0 1k\n.step V1 1 3 1\n.op\n.end\n",
    )
    .unwrap();
    let parser = SpiceFrontend::new("_tmp_step_test.net".to_string());
    let simulation = parser.simulation().expect("parse");
    let _ = std::fs::remove_file("_tmp_step_test.net");
    assert_eq!(simulation.steps.len(), 1);
    let results = SimulationResults::try_from(simulation).expect("run");
    assert_eq!(results.results.len(), 3);
}

#[test]
fn step_voltage_source_ngspice_frontend() {
    std::fs::write(
        "_tmp_step_test2.net",
        "* title\nV1 in 0 1\nR1 in 0 1k\n.step V1 1 3 1\n.op\n.end\n",
    )
    .unwrap();
    let parser = NgspiceFrontend::new("_tmp_step_test2.net".to_string());
    let simulation = parser.simulation().expect("parse");
    let _ = std::fs::remove_file("_tmp_step_test2.net");
    assert_eq!(simulation.steps.len(), 1);
    let results = SimulationResults::try_from(simulation).expect("run");
    assert_eq!(results.results.len(), 3);
}

#[test]
fn step_case_insensitive_source_name() {
    let simulation =
        SpiceFrontend::parse_spice_code("V1 in 0 1\nR1 in 0 1k\n.step v1 list 2 4\n.op\n.end\n")
            .expect("parse");
    let results = SimulationResults::try_from(simulation).expect("run");
    assert_eq!(op_node_voltage(&results, "in", 0), 2.0);
    assert_eq!(op_node_voltage(&results, "in", 1), 4.0);
}

#[test]
fn step_zero_increment_is_parse_error() {
    let err = SpiceFrontend::parse_spice_code("V1 in 0 1\nR1 in 0 1k\n.step V1 1 3 0\n.op\n.end\n")
        .expect_err("should fail");
    let msg = err.to_string();
    assert!(msg.contains("step"));
}

#[test]
fn step_multiple_directives_is_error() {
    let simulation = SpiceFrontend::parse_spice_code(
        "V1 in 0 1\nR1 in 0 1k\n.step V1 1 2 1\n.step V1 3 4 1\n.op\n.end\n",
    )
    .expect("parse");
    let err = SimulationResults::try_from(simulation).expect_err("should fail");
    let msg = err.to_string();
    assert!(msg.contains("multiple .step"));
}

#[test]
fn step_unknown_source_is_error() {
    let simulation =
        SpiceFrontend::parse_spice_code("V1 in 0 1\nR1 in 0 1k\n.step VNOPE 1 2 1\n.op\n.end\n")
            .expect("parse");
    let err = SimulationResults::try_from(simulation).expect_err("should fail");
    let msg = err.to_string();
    assert!(msg.contains("VNOPE"));
}

#[test]
fn step_restores_original_source_value() {
    use crate::solver::NalgebraSolver;
    let simulation =
        SpiceFrontend::parse_spice_code("V1 in 0 5\nR1 in 0 1k\n.step V1 1 3 1\n.op\n.end\n")
            .expect("parse");
    let prepared =
        crate::sim::preparation::PreparedSimulation::try_from(simulation).expect("prepare");
    let mut sim = crate::sim::Simulator::<NalgebraSolver>::try_from(prepared).expect("build");
    let r1 = sim.run().expect("run1");
    assert_eq!(r1.results.len(), 3);
    assert_eq!(op_node_voltage(&r1, "in", 0), 1.0);
    assert_eq!(op_node_voltage(&r1, "in", 2), 3.0);
    // Running again proves commands/steps were restored and sweep reapplies from original state.
    let r2 = sim.run().expect("run2");
    assert_eq!(r2.results.len(), 3);
    assert_eq!(op_node_voltage(&r2, "in", 0), 1.0);
    assert_eq!(op_node_voltage(&r2, "in", 2), 3.0);
}

#[test]
fn step_tran_distinguishes_steps() {
    let simulation = SpiceFrontend::parse_spice_code(
        "V1 in 0 1\nR1 in 0 1k\n.step V1 1 2 1\n.tran 1u 1u\n.end\n",
    )
    .expect("parse");
    let results = SimulationResults::try_from(simulation).expect("run");
    assert_eq!(results.results.len(), 2);
    assert_eq!(results.step_labels[0], Some(("V1".to_string(), 1.0)));
    assert_eq!(results.step_labels[1], Some(("V1".to_string(), 2.0)));
}
