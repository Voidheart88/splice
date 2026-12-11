//! Solver Pipeline - Input/Output Data Structures
//!
//! This module defines the explicit input and output types for the solver transformation pipeline.
//! It makes the data flow through the solver clear and testable.
//!
//! # Transformation Pipeline
//!
//! ```text
//! Simulation → SolverInput → [Simulator::run()] → SolverOutput → SimulationResults
//! ```
//!
//! # Example
//!
//! Wrap simulation in solver input and output:
//!
//! ```ignore
//! # use splice::frontends::Simulation;
//! # use splice::solver::pipeline::{SolverInput, SolverOutput};
//! let simulation: Simulation = /* ... */;
//! let input = SolverInput::from_simulation(simulation);
//!
//! // Run through simulator (existing API)
//! // let results = simulator.run()?;
//!
//! // Wrap results in solver output
//! // let output = SolverOutput::from_results(results);
//! ```

use crate::frontends::Simulation;
use crate::sim::simulation_result::{Sim, SimulationResults};

/// Solver input data structure
///
/// Contains all data needed to run a simulation step.
/// This is the input to the solver transformation.
///
/// # Fields
///
/// * `simulation` - The simulation to execute
#[derive(Debug, Clone)]
pub struct SolverInput {
    /// The simulation containing elements, variables, commands and options
    pub simulation: Simulation,
}

impl SolverInput {
    /// Create solver input from a simulation
    pub const fn from_simulation(simulation: Simulation) -> Self {
        Self { simulation }
    }

    /// Get the number of variables
    pub const fn num_variables(&self) -> usize {
        self.simulation.variables.len()
    }
}

/// Solver output data structure
///
/// Contains the results from running a solver.
/// This is the output from the solver transformation.
///
/// # Fields
///
/// * `result` - Simulation result for one command
#[derive(Debug, Clone)]
pub struct SolverOutput {
    /// Simulation result
    pub result: Sim,
}

impl SolverOutput {
    /// Create solver outputs from simulation results
    pub fn from_results(results: SimulationResults) -> Vec<Self> {
        results
            .results
            .into_iter()
            .map(|result| Self { result })
            .collect()
    }

    /// Create a new solver output
    pub const fn new(result: Sim) -> Self {
        Self { result }
    }

    /// Convert solver output into simulation result
    pub fn into_simulation_result(self) -> Sim {
        self.result
    }
}

impl From<Vec<SolverOutput>> for SimulationResults {
    /// Collects solver outputs back into simulation results.
    fn from(outputs: Vec<SolverOutput>) -> Self {
        Self {
            results: outputs
                .into_iter()
                .map(SolverOutput::into_simulation_result)
                .collect(),
        }
    }
}
