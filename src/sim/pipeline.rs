//! Simulation Pipeline - Stage Types
//!
//! Explicit input/output types of the simulation stage:
//!
//! ```text
//! Simulation → PreparedSimulation → SolverInput → [solver pipeline] → SimulationResults
//! ```
//!
//! [`Simulation`] carries everything the run needs - the solver backend travels
//! as a [`SimulationOption::Solver`] - and transforms itself into
//! [`SimulationResults`] via `TryFrom`.

use crate::prelude::*;
use crate::solver::pipeline::{SolverInput, SolverOutput};
use crate::solver::{
    FaerSolver, FaerSparseSolver, NalgebraSolver, RSparseSolver, SolverSelector, SpliceKluSolver,
    SpliceSolver,
};

impl TryFrom<Simulation> for SimulationResults {
    type Error = SimulatorError;

    /// Prepares and runs the requested simulation.
    ///
    /// The solver backend is read from the simulation's options
    /// ([`SimulationOption::Solver`], default [`Solvers::default`]).
    ///
    /// # Errors
    ///
    /// Returns [`SimulatorError`] if preparation fails, the simulation fails
    /// to converge or the solver reports an error.
    fn try_from(mut simulation: Simulation) -> Result<Self, Self::Error> {
        // A netlist without any analysis command still gets an operating point.
        if simulation.commands.is_empty() {
            simulation.commands.push(SimulationCommand::Op);
        }

        let solver_type = extract_solver(&mut simulation.options);
        let solver_type = match solver_type {
            Solvers::Auto => SolverSelector::for_simulation(&simulation),
            chosen => chosen,
        };
        let prepared = PreparedSimulation::try_from(simulation)?;
        let input = SolverInput::from_prepared(prepared);
        let outputs = match solver_type {
            Solvers::Rsparse => run_sim_pipeline::<RSparseSolver>(input),
            Solvers::Nalgebra => run_sim_pipeline::<NalgebraSolver>(input),
            Solvers::Faer => run_sim_pipeline::<FaerSolver>(input),
            Solvers::FaerSparse => run_sim_pipeline::<FaerSparseSolver>(input),
            Solvers::Splice => run_sim_pipeline::<SpliceSolver>(input),
            Solvers::SpliceKlu => run_sim_pipeline::<SpliceKluSolver>(input),
            // `Auto` was resolved above; the arm keeps the match total.
            Solvers::Auto => run_sim_pipeline::<SpliceSolver>(input),
        }?;

        Ok(outputs.into())
    }
}

/// Remove the solver options from the list, returning the selected backend.
///
/// The last solver option wins; [`Solvers::default`] applies when none was
/// given.
pub(super) fn extract_solver(options: &mut Vec<SimulationOption>) -> Solvers {
    let solver = options
        .iter()
        .rev()
        .find_map(|option| match option {
            SimulationOption::Solver(solver) => Some(*solver),
            _ => None,
        })
        .unwrap_or_default();
    options.retain(|option| !matches!(option, SimulationOption::Solver(_)));
    solver
}

/// Run the solver pipeline for one concrete solver backend.
fn run_sim_pipeline<T: Solver + 'static>(
    input: SolverInput,
) -> Result<Vec<SolverOutput>, SimulatorError> {
    let mut simulator: Simulator<T> = Simulator::try_from(input.simulation)?;
    let results = simulator.run()?;
    let output = SolverOutput::from_results(results);
    Ok(vec![output])
}

