//! Tests for solver pipeline

use std::collections::HashMap;
use std::sync::Arc;

use crate::frontends::Simulation;
use crate::models::{Elements, Unit, Variable};
use crate::sim::PreparedSimulation;
use crate::sim::commands::SimulationCommand;
use crate::sim::simulation_result::{Sim, SimulationResults, VariableTable};
use crate::solver::pipeline::{SolverInput, SolverOutput};

/// Build a minimal simulation with one variable.
fn one_variable_simulation(commands: Vec<SimulationCommand>) -> Simulation {
    Simulation::new(
        commands,
        vec![],
        Elements::default(),
        vec![Variable::new(Arc::from("V1"), Unit::Volt, 0)],
        vec![],
        HashMap::new(),
    )
}

/// SolverInput Creation Test
///
/// **Given** a Simulation with 2 variables
/// **When** SolverInput::from_simulation is called
/// **Then** input has 2 variables
///
/// **Mutation coverage**
/// - `src/solver/pipeline.rs` - `SolverInput::from_simulation`
///   (kills field substitutions; tests solver input parameters)
///
/// **Characterization**
/// - Catches a dropped variable during input construction; asserts the
///   count through both accessors.
///
/// Tags: [contract,pipeline,boundary]
#[test]
fn test_solver_input_creation() {
    // Given: simulation with 2 variables
    let mut simulation = one_variable_simulation(vec![SimulationCommand::Op]);
    simulation
        .variables
        .push(Variable::new(Arc::from("V2"), Unit::Volt, 1));

    // When: SolverInput created
    let input =
        SolverInput::from_prepared(PreparedSimulation::try_from(simulation).expect("prepare"));

    // Then: input has correct properties
    assert_eq!(input.num_variables(), 2);
    assert_eq!(input.simulation.variables().len(), 2);
}

/// SolverOutput Creation Test
///
/// **Given** a SimulationResults with one result
/// **When** SolverOutput::new is called
/// **Then** the output wraps the result and converts back unchanged
///
/// **Characterization**
/// - Weak oracle: `matches!(.., SimulationResults { .. })` matches any
///   value, so only the OP variant check carries information.
///
/// Tags: [contract,pipeline,fragile]
#[test]
fn test_solver_output_creation() {
    // Given: OP result wrapped in SimulationResults
    let results = SimulationResults {
        results: vec![Sim::Op(vec![])],
        step_labels: Vec::new(),
        variables: VariableTable::default(),
    };

    // When: SolverOutput created
    let output = SolverOutput::new(results);

    // Then: output has correct properties
    assert!(matches!(output.results.results[0], Sim::Op(_)));
    assert!(matches!(
        output.into_simulation_result(),
        SimulationResults { .. }
    ));
}

/// SolverOutput to SimulationResults Test
///
/// **Given** two solver outputs
/// **When** converted into SimulationResults via From
/// **Then** both results are preserved
///
/// **Characterization**
/// - Catches dropped results in the Vec conversion; asserts count and
///   each analysis kind.
///
/// Tags: [contract,pipeline,boundary]
#[test]
fn test_solver_outputs_into_simulation_results() {
    // Given: two solver outputs
    let outputs = vec![
        SolverOutput::new(SimulationResults {
            results: vec![Sim::Op(vec![])],
            step_labels: Vec::new(),
            variables: VariableTable::default(),
        }),
        SolverOutput::new(SimulationResults {
            results: vec![Sim::Tran(vec![])],
            step_labels: Vec::new(),
            variables: VariableTable::default(),
        }),
    ];

    // When: converted into simulation results
    let results: SimulationResults = outputs.into();

    // Then: both results are preserved
    assert_eq!(results.results.len(), 2);
    assert!(matches!(results.results[0], Sim::Op(_)));
    assert!(matches!(results.results[1], Sim::Tran(_)));
}

/// SolverInput TRAN Command Test
///
/// **Given** a Simulation with TRAN command (0.01s step, 0.1s total)
/// **When** SolverInput::from_simulation is called
/// **Then** input has 1 variable and the TRAN command is preserved
///
/// **Characterization**
/// - Catches a lost TRAN command; asserts the command kind survives the
///   prepared-simulation round trip.
///
/// Tags: [contract,pipeline,boundary]
#[test]
fn test_solver_input_tran_command() {
    // Given: simulation with TRAN command
    let simulation = one_variable_simulation(vec![SimulationCommand::Tran(0.01, 0.1, false)]);

    // When: SolverInput created
    let input =
        SolverInput::from_prepared(PreparedSimulation::try_from(simulation).expect("prepare"));

    // Then: input has correct properties
    assert_eq!(input.num_variables(), 1);
    assert!(matches!(
        input.simulation.into_inner().commands[0],
        SimulationCommand::Tran(..)
    ));
}

/// Solver output round-trips into simulation results
///
/// **Given** a SolverOutput built from two OP analyses
/// **When** `into_simulation_result` is called
/// **Then** the original results are returned unchanged
///
/// **Mutation coverage**
/// - `src/solver/pipeline.rs` - `SolverOutput::into_simulation_result`
///   (kills the `Default::default()` FnValue replacement)
///
/// **Characterization**
/// - Catches a conversion that drops or defaults results; exact equality
///   with the original structure.
///
/// Tags: [contract,pipeline,boundary]
#[test]
fn test_solver_output_into_simulation_result() {
    let results = SimulationResults {
        results: vec![Sim::Op(vec![(0, 1.5)]), Sim::Op(vec![(0, 2.5)])],
        step_labels: Vec::new(),
        variables: VariableTable::new(&[Variable::new(Arc::from("V1"), Unit::Volt, 0)]),
    };
    let output = SolverOutput::from_results(results.clone());
    assert_eq!(output.into_simulation_result(), results);
}
