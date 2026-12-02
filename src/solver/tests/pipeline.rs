//! Tests for solver pipeline

use crate::frontends::Simulation;
use crate::models::{Element, ResistorBundle, Unit, Variable};
use crate::sim::commands::SimulationCommand;
use crate::sim::simulation_result::Sim;
use crate::solver::pipeline::{SolverInput, SolverOutput};
use std::sync::Arc;

#[test]
fn test_solver_input_creation() {
    let variables = vec![
        Variable::new(Arc::from("V1"), Unit::Volt, 0),
        Variable::new(Arc::from("V2"), Unit::Volt, 1),
    ];
    let elements = vec![];
    let commands = vec![SimulationCommand::Op];
    let options = vec![];

    let simulation = Simulation {
        elements,
        variables: variables.clone(),
        commands,
        options,
    };

    let input = SolverInput::from_simulation(simulation, SimulationCommand::Op, None);

    assert_eq!(input.num_variables(), 2);
    assert_eq!(input.simulation.variables.len(), 2);
    assert!(input.previous_solution.is_none());
}

#[test]
fn test_solver_output_creation() {
    let result = Sim::Op(vec![]);
    let output = SolverOutput::new(result.clone(), 5, true);

    assert_eq!(output.iterations, 5);
    assert!(output.converged);
    assert!(matches!(output.result, Sim::Op(_)));
}

#[test]
fn test_solver_output_failed() {
    let output = SolverOutput::failed(SimulationCommand::Op, 10);

    assert!(!output.converged);
    assert_eq!(output.iterations, 10);
    assert!(matches!(output.result, Sim::Op(_)));
}

#[test]
fn test_solver_input_with_previous_solution() {
    let variables = vec![Variable::new(Arc::from("V1"), Unit::Volt, 0)];
    let simulation = Simulation {
        elements: vec![],
        variables,
        commands: vec![SimulationCommand::Tran(0.1, 1.0)],
        options: vec![],
    };

    let previous = Some(nalgebra::DVector::from_vec(vec![5.0]));
    let input = SolverInput::from_simulation(simulation, SimulationCommand::Op, previous.clone());

    assert!(input.previous_solution.is_some());
    assert_eq!(input.previous_solution.unwrap().len(), 1);
}

#[test]
fn test_solver_input_tran_command() {
    let variables = vec![Variable::new(Arc::from("V1"), Unit::Volt, 0)];
    let simulation = Simulation {
        elements: vec![],
        variables,
        commands: vec![SimulationCommand::Tran(0.01, 0.1)],
        options: vec![],
    };

    let input = SolverInput::from_simulation(simulation, SimulationCommand::Tran(0.01, 0.1), None);

    assert_eq!(input.num_variables(), 1);
    assert!(matches!(input.command, SimulationCommand::Tran(..)));
}
