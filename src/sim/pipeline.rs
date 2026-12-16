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

use crate::frontends::Simulation;
use crate::sim::Simulator;
use crate::sim::SimulatorError;
use crate::sim::commands::SimulationCommand;
use crate::sim::options::SimulationOption;
use crate::sim::preparation::PreparedSimulation;
use crate::sim::simulation_result::SimulationResults;
use crate::solver::Solver;
use crate::solver::Solvers;
use crate::solver::pipeline::{SolverInput, SolverOutput};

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
        let prepared = PreparedSimulation::try_from(simulation)?;
        let input = SolverInput::from_prepared(prepared);
        let outputs = match solver_type {
            Solvers::Rsparse => run_sim_pipeline::<crate::solver::RSparseSolver>(input),
            Solvers::Nalgebra => run_sim_pipeline::<crate::solver::NalgebraSolver>(input),
            Solvers::Faer => run_sim_pipeline::<crate::solver::FaerSolver>(input),
            Solvers::FaerSparse => run_sim_pipeline::<crate::solver::FaerSparseSolver>(input),
            Solvers::Splice => run_sim_pipeline::<crate::solver::SpliceSolver>(input),
        }?;

        Ok(outputs.into())
    }
}

/// Remove the solver options from the list, returning the selected backend.
///
/// The last solver option wins; [`Solvers::default`] applies when none was
/// given.
fn extract_solver(options: &mut Vec<SimulationOption>) -> Solvers {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Extract Solver Option Test
    ///
    /// **Given** an option list with two solver options around another option
    /// **When** `extract_solver` is called
    /// **Then** the last solver wins and every solver option is removed
    ///
    /// **Mutation coverage**
    /// - `src/sim/pipeline.rs` - `extract_solver`
    ///   (kills mutants in the reversed search and the retain)
    #[test]
    fn test_extract_solver_last_wins_and_strips() {
        // Given: two solver options and an unrelated option
        let mut options = vec![
            SimulationOption::Solver(Solvers::Nalgebra),
            SimulationOption::GMin(1e-12),
            SimulationOption::Solver(Solvers::Splice),
        ];

        // When: the solver is extracted
        let solver = extract_solver(&mut options);

        // Then: the last solver wins and no solver option remains
        assert_eq!(solver, Solvers::Splice);
        assert_eq!(options, vec![SimulationOption::GMin(1e-12)]);
    }

    /// Extract Solver Option Default Test
    ///
    /// **Given** an option list without a solver option
    /// **When** `extract_solver` is called
    /// **Then** the default solver is returned
    ///
    /// **Mutation coverage**
    /// - `src/sim/pipeline.rs` - `extract_solver`
    ///   (kills mutants that replace the default with another backend)
    #[test]
    fn test_extract_solver_defaults() {
        // Given: an option list without a solver
        let mut options = vec![SimulationOption::MaxIter(10)];

        // When: the solver is extracted
        let solver = extract_solver(&mut options);

        // Then: the default solver is returned
        assert_eq!(solver, Solvers::default());
    }
}
