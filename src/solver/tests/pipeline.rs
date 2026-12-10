//! Tests for solver pipeline

use std::collections::HashMap;
use std::sync::Arc;

use crate::frontends::Simulation;
use crate::models::{Unit, Variable};
use crate::sim::commands::SimulationCommand;
use crate::sim::simulation_result::Sim;
use crate::solver::pipeline::{SolverInput, SolverOutput};

/// SolverInput Creation Test
///
/// **Given** a Simulation with 2 variables and OP command
/// **When** SolverInput::from_simulation is called
/// **Then** input has 2 variables and no previous solution
#[test]

/// **Given** solver input parameters
/// **When** solver input is created
/// **Then** solver input has correct parameters
///
/// **Mutation coverage**
/// - `src/solver/pipeline.rs` — `test_solver_input_creation`
///   (kills MatchArm substitutions; tests solver input parameters)
fn test_solver_input_creation() {
    // Given: simulation with 2 variables and OP command
    let variables = vec![
        Variable::new(Arc::from("V1"), Unit::Volt, 0),
        Variable::new(Arc::from("V2"), Unit::Volt, 1),
    ];
    let elements = vec![];
    let commands = vec![SimulationCommand::Op];
    let options = vec![];

    let simulation = Simulation {
        subcircuits: vec![],
        elements,
        variables,
        commands,
        options,
        models: HashMap::new(),
    };

    // When: SolverInput created
    let input = SolverInput::from_simulation(simulation, SimulationCommand::Op, None);

    // Then: input has correct properties
    assert_eq!(input.num_variables(), 2);
    assert_eq!(input.simulation.variables.len(), 2);
    assert!(input.previous_solution.is_none());
}

/// SolverOutput Creation Test
///
/// **Given** a Sim::Op result, 5 iterations, and converged=true
/// **When** SolverOutput::new is called
/// **Then** output has iterations=5, converged=true, and matches result type
#[test]
fn test_solver_output_creation() {
    // Given: OP result with convergence info
    let result = Sim::Op(vec![]);

    // When: SolverOutput created
    let output = SolverOutput::new(result, 5, true);

    // Then: output has correct properties
    assert_eq!(output.iterations, 5);
    assert!(output.converged);
    assert!(matches!(output.result, Sim::Op(_)));
}

/// SolverOutput Failed Creation Test
///
/// **Given** OP command type and 10 iterations
/// **When** SolverOutput::failed is called
/// **Then** output has converged=false and iterations=10
#[test]
fn test_solver_output_failed() {
    // Given: failed solve info
    let output = SolverOutput::failed(SimulationCommand::Op, 10);

    // When: output created
    // Then: properties indicate failure
    assert!(!output.converged);
    assert_eq!(output.iterations, 10);
    assert!(matches!(output.result, Sim::Op(_)));
}

/// SolverInput With Previous Solution Test
///
/// **Given** a Simulation with 1 variable and a previous solution vector [5.0]
/// **When** SolverInput::from_simulation is called with the previous solution
/// **Then** input has previous_solution with length 1
#[test]
fn test_solver_input_with_previous_solution() {
    // Given: simulation with previous solution
    let variables = vec![Variable::new(Arc::from("V1"), Unit::Volt, 0)];
    let simulation = Simulation {
        subcircuits: vec![],
        elements: vec![],
        variables,
        commands: vec![SimulationCommand::Tran(0.1, 1.0)],
        options: vec![],
        models: HashMap::new(),
    };

    let previous = Some(nalgebra::DVector::from_vec(vec![5.0]));

    // When: SolverInput created with previous solution
    let input = SolverInput::from_simulation(simulation, SimulationCommand::Op, previous);

    // Then: previous solution is present
    assert!(input.previous_solution.is_some());
    assert_eq!(input.previous_solution.unwrap().len(), 1);
}

/// SolverInput TRAN Command Test
///
/// **Given** a Simulation with TRAN command (0.01s step, 0.1s total)
/// **When** SolverInput::from_simulation is called
/// **Then** input has 1 variable and command matches TRAN type
#[test]
fn test_solver_input_tran_command() {
    // Given: simulation with TRAN command
    let variables = vec![Variable::new(Arc::from("V1"), Unit::Volt, 0)];
    let simulation = Simulation {
        subcircuits: vec![],
        elements: vec![],
        variables,
        commands: vec![SimulationCommand::Tran(0.01, 0.1)],
        options: vec![],
        models: HashMap::new(),
    };

    // When: SolverInput created
    let input = SolverInput::from_simulation(simulation, SimulationCommand::Tran(0.01, 0.1), None);

    // Then: input has correct properties
    assert_eq!(input.num_variables(), 1);
    assert!(matches!(input.command, SimulationCommand::Tran(..)));
}
