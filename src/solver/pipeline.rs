//! Solver Pipeline - Input/Output Data Structures
//!
//! This module defines the explicit input and output types for the solver transformation pipeline.
//! It makes the data flow through the solver clear and testable.
//!
//! # Transformation Pipeline
//!
//! ```text
//! Simulation → PreparedSimulation → SolverInput → [Simulator::run()] → SolverOutput → SimulationResults
//! ```
//!
//! # Example
//!
//! Wrap simulation in solver input and output:
//!
//! ```ignore
//! # use splice::sim::preparation::PreparedSimulation;
//! # use splice::solver::pipeline::{SolverInput, SolverOutput};
//! let prepared: PreparedSimulation = /* PreparedSimulation::try_from(simulation)? */;
//! let input = SolverInput::from_prepared(prepared);
//!
//! // Run through simulator (existing API)
//! // let results = simulator.run()?;
//!
//! // Wrap results in solver output
//! // let output = SolverOutput::from_results(results);
//! ```

use crate::prelude::*;

/// Solver input data structure
///
/// Contains all data needed to run a simulation step.
/// This is the input to the solver transformation.
///
/// # Fields
///
/// * `simulation` - The prepared simulation to execute
#[derive(Debug, Clone)]
pub struct SolverInput {
    pub simulation: PreparedSimulation,
}

impl SolverInput {
    /// Create a new solver input from a prepared simulation
    pub const fn from_prepared(simulation: PreparedSimulation) -> Self {
        Self { simulation }
    }

    /// Get the number of variables
    #[cfg(test)]
    pub const fn num_variables(&self) -> usize {
        self.simulation.num_variables()
    }
}

/// Solver output data structure
///
/// Contains all results from running a simulation step.
/// This is the output of the solver transformation.
///
/// # Fields
///
/// * `results` - The simulation results
#[derive(Debug, Clone)]
pub struct SolverOutput {
    pub results: SimulationResults,
}

impl SolverOutput {
    /// Create a new solver output from simulation results
    pub const fn from_results(results: SimulationResults) -> Self {
        Self { results }
    }

    /// Create a new solver output from a single simulation result
    /// (deprecated: use from_results with SimulationResults)
    pub const fn new(results: SimulationResults) -> Self {
        Self { results }
    }

    /// Convert the solver output back into simulation results
    pub fn into_simulation_result(self) -> SimulationResults {
        self.results
    }
}

impl From<Vec<SolverOutput>> for SimulationResults {
    /// Collects solver outputs back into simulation results.
    fn from(outputs: Vec<SolverOutput>) -> Self {
        let collected: Vec<Self> = outputs.into_iter().map(|o| o.results).collect();

        // Merge all SimulationResults into one, keeping the first non-empty
        // variable table as the shared metadata.
        let variables = collected
            .iter()
            .map(|sim_res| &sim_res.variables)
            .find(|variables| !variables.is_empty())
            .cloned()
            .unwrap_or_default();
        let step_labels = collected
            .iter()
            .flat_map(|sim_res| sim_res.step_labels.clone())
            .collect();
        let results = collected
            .into_iter()
            .flat_map(|sim_res| sim_res.results)
            .collect();

        Self {
            results,
            variables,
            step_labels,
        }
    }
}
