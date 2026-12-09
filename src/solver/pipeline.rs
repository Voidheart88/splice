//! Solver Pipeline - Input/Output Data Structures
//!
//! This module defines the explicit input and output types for the solver transformation pipeline.
//! It makes the data flow through the solver clear and testable.
//!
//! # Transformation Pipeline
//!
//! ```text
//! Simulation → SolverInput → [Simulator::run()] → SolverOutput → Results
//! ```
//!
//! # Example
//!
//! Wrap simulation in solver input and output:
//!
//! ```ignore
//! # use splice::frontends::Simulation;
//! # use splice::sim::commands::SimulationCommand;
//! # use splice::solver::pipeline::{SolverInput, SolverOutput};
//! let simulation: Simulation = /* ... */;
//! let command = SimulationCommand::Op;
//! let input = SolverInput::from_simulation(simulation, command, None);
//!
//! // Run through simulator (existing API)
//! // let results = simulator.run()?;
//!
//! // Wrap results in solver output
//! // let output = SolverOutput::from_results(results);
//! ```

use crate::frontends::Simulation;
use crate::sim::commands::SimulationCommand;
use crate::sim::simulation_result::{DcResult, Sim, SimulationResults};
use crate::spot::Numeric;
use nalgebra::DVector;

/// Solver input data structure
///
/// Contains all data needed to run a simulation step.
/// This is the input to the solver transformation.
///
/// # Fields
///
/// * `simulation` - The simulation to execute
/// * `command` - Current simulation command being executed
/// * `previous_solution` - Solution from previous timestep (for transient)
#[derive(Debug, Clone)]
pub struct SolverInput {
    /// The simulation containing elements, variables, and options
    pub simulation: Simulation,
    /// Current simulation command
    pub command: SimulationCommand,
    /// Previous solution (for transient analysis)
    pub previous_solution: Option<DVector<Numeric>>,
}

impl SolverInput {
    /// Create solver input from simulation and command
    pub const fn from_simulation(
        simulation: Simulation,
        command: SimulationCommand,
        previous_solution: Option<DVector<Numeric>>,
    ) -> Self {
        Self {
            simulation,
            command,
            previous_solution,
        }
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
/// * `iterations` - Number of Newton iterations performed (placeholder)
/// * `converged` - Whether the solver converged (placeholder)
#[derive(Debug, Clone)]
pub struct SolverOutput {
    /// Simulation result
    pub result: Sim,
    /// Number of Newton iterations (currently placeholder)
    pub iterations: usize,
    /// Whether solver converged (currently placeholder)
    pub converged: bool,
}

impl SolverOutput {
    /// Create solver output from simulation results
    pub fn from_results(results: SimulationResults) -> Vec<Self> {
        results
            .results
            .into_iter()
            .map(|result| Self {
                result,
                iterations: 0,   // Placeholder - would need to track in Simulator
                converged: true, // Placeholder - would need to track in Simulator
            })
            .collect()
    }

    /// Create a new solver output
    pub const fn new(result: Sim, iterations: usize, converged: bool) -> Self {
        Self {
            result,
            iterations,
            converged,
        }
    }

    /// Create a failed solver output
    pub fn failed(command: SimulationCommand, iterations: usize) -> Self {
        let result = match command {
            SimulationCommand::Op => Sim::Op(vec![]),
            SimulationCommand::Dc(..) => Sim::Dc(DcResult::default()),
            SimulationCommand::Ac(..) => Sim::Ac(vec![]),
            SimulationCommand::Tran(..) => Sim::Tran(vec![]),
        };
        Self {
            result,
            iterations,
            converged: false,
        }
    }

    /// Convert solver output into simulation result
    pub fn into_simulation_result(self) -> Sim {
        self.result
    }
}
