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
use crate::sim::simulation_result::SimulationResults;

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
    pub simulation: Simulation,
}

impl SolverInput {
    /// Create a new solver input from a simulation
    pub fn from_simulation(simulation: Simulation) -> Self {
        Self { simulation }
    }

    /// Get the number of variables
    pub fn num_variables(&self) -> usize {
        self.simulation.variables.len()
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
    pub fn from_results(results: SimulationResults) -> Self {
        Self { results }
    }

    /// Create a new solver output from a single simulation result
    /// (deprecated: use from_results with SimulationResults)
    pub fn new(results: SimulationResults) -> Self {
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
        let results = collected
            .into_iter()
            .flat_map(|sim_res| sim_res.results)
            .collect();

        Self { results, variables }
    }
}
