//! Simulation Pipeline - Stage Types
//!
//! Explicit input/output types of the simulation stage:
//!
//! ```text
//! Simulation → SimulationRequest → [solver pipeline] → SimulationResults
//! ```
//!
//! [`SimulationRequest`] carries the prepared simulation together with the
//! selected solver backend and transforms itself into
//! [`SimulationResults`] via `TryFrom`.

use crate::frontends::Simulation;
use crate::sim::Simulator;
use crate::sim::SimulatorError;
use crate::sim::commands::SimulationCommand;
use crate::sim::simulation_result::SimulationResults;
use crate::solver::Solver;
use crate::solver::Solvers;
use crate::solver::pipeline::{SolverInput, SolverOutput};

/// A simulation request: the prepared simulation plus the selected solver.
#[derive(Debug, Clone)]
pub struct SimulationRequest(pub Simulation, pub Solvers);

impl TryFrom<SimulationRequest> for SimulationResults {
    type Error = SimulatorError;

    /// Runs the requested simulation on the selected solver backend.
    ///
    /// # Errors
    ///
    /// Returns [`SimulatorError`] if the simulation fails to converge or the
    /// solver reports an error.
    fn try_from(
        SimulationRequest(simulation, solver_type): SimulationRequest,
    ) -> Result<Self, Self::Error> {
        let command = simulation
            .commands
            .first()
            .cloned()
            .unwrap_or(SimulationCommand::Op);
        let input = SolverInput::from_simulation(simulation.clone(), command, None);
        let output = match solver_type {
            Solvers::Rsparse => run_sim_pipeline::<crate::solver::RSparseSolver>(input),
            Solvers::Nalgebra => run_sim_pipeline::<crate::solver::NalgebraSolver>(input),
            Solvers::Faer => run_sim_pipeline::<crate::solver::FaerSolver>(input),
            Solvers::FaerSparse => run_sim_pipeline::<crate::solver::FaerSparseSolver>(input),
        }?;
        let sim_result = output.into_simulation_result();

        Ok(Self {
            results: vec![sim_result],
            options: simulation.options,
        })
    }
}

/// Run the solver pipeline for one concrete solver backend.
fn run_sim_pipeline<T: Solver + 'static>(
    input: SolverInput,
) -> Result<SolverOutput, SimulatorError> {
    let mut simulator: Simulator<T> = Simulator::from(input.simulation);
    let results = simulator.run()?;
    let command = input.command;
    Ok(SolverOutput::from_results(results)
        .into_iter()
        .next()
        .unwrap_or_else(|| SolverOutput::failed(command, 0)))
}
