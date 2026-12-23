//! Pipeline stage tests: solver option extraction.

use crate::sim::options::SimulationOption;
use crate::sim::pipeline::extract_solver;
use crate::solver::Solvers;

/// Extract Solver Option Test
///
/// **Given** an option list with two solver options around another option
/// **When** `extract_solver` is called
/// **Then** the last solver wins and every solver option is removed
///
/// **Mutation coverage**
/// - `src/sim/pipeline.rs` - `extract_solver`
///   (kills mutants in the reversed search and the retain)
///
/// **Characterization**
/// - Asserts last-solver-wins and that every solver option is stripped, leaving
///   the unrelated option; catches a forward search or an incomplete retain.
///
/// Tags: [contract,pipeline]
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
///
/// **Characterization**
/// - Asserts the documented default solver when no solver option is present;
///   catches a hardcoded wrong backend. Uses the same default constant as production.
///
/// Tags: [contract,pipeline]
#[test]
fn test_extract_solver_defaults() {
    // Given: an option list without a solver
    let mut options = vec![SimulationOption::MaxIter(10)];

    // When: the solver is extracted
    let solver = extract_solver(&mut options);

    // Then: the default solver is returned
    assert_eq!(solver, Solvers::default());
}
