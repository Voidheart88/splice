// Solver backends - public by default, but documented as internal
// The bench-internals feature doesn't change visibility since benchmarks
// are external binaries (harness = false), but the feature serves as
// documentation and can be used for conditional compilation in the future.
pub mod faer;
pub mod faer_sparse;
pub mod nalgebra;
pub mod pipeline;
pub mod rsparse;
pub mod selector;
pub mod system;

use clap::ValueEnum;
use miette::Diagnostic;
use thiserror::Error;

pub use faer::FaerSolver;
pub use faer_sparse::FaerSparseSolver;
pub use nalgebra::NalgebraSolver;
pub use pipeline::{SolverInput, SolverOutput};
pub use rsparse::RSparseSolver;
pub use selector::{SolverSelectionStrategy, SolverSelector};
pub use system::{LinearSystem, PatternReady, SolverState, Uninitialized};

use crate::spot::{ComplexNumeric, Numeric};

/// Errors that can occur in the Solver.
#[derive(Debug, Error, Diagnostic, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SolverError {
    /// Error indicating that the conductance matrix is not invertible.
    #[error("The conductance matrix is not invertible")]
    #[diagnostic(help(
        "This is the case when the Matrix is singular,\n
        which happens when, for example, two ideal voltage sources short each other."
    ))]
    MatrixNonInvertible,
}

#[derive(Debug, Copy, Clone, ValueEnum, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Solvers {
    Rsparse,
    Nalgebra,
    Faer,
    FaerSparse,
}

/// Trait defining the Solver interface.
pub trait Solver {
    /// Creates a new instance of the Solver with the given number of variables.
    fn new(vars: usize) -> Result<Self, SolverError>
    where
        Self: Sized;

    /// Performs symbolic factorization to initialize the solver's internal structure.
    ///
    /// This method analyzes the sparsity pattern of the conductance matrices and prepares
    /// the solver's internal data structures for numerical factorization. It follows the
    /// functional transformation pipeline style by returning a `Result` to explicitly
    /// handle initialization failures.
    ///
    /// # Arguments
    ///
    /// * `a_matrix` - Sparsity pattern for the real conductance matrix as (row, col) pairs
    /// * `cplx_a_matrix` - Sparsity pattern for the complex conductance matrix as (row, col) pairs
    ///
    /// # Returns
    ///
    /// * `Ok(())` - Symbolic factorization succeeded, solver is ready for numerical operations
    /// * `Err(SolverError)` - Initialization failed due to singular or ill-conditioned matrices
    fn try_init(
        &mut self,
        a_matrix: Vec<(usize, usize)>,
        cplx_a_matrix: Vec<(usize, usize)>,
    ) -> Result<(), SolverError>;

    /// Inserts a Value into the conductance matrix (`a`) of the Solver.
    fn insert_a(&mut self, a_trpl: &(usize, usize, Numeric));

    /// Inserts a Value into the  known values Vector (`a`) of the Solver.
    fn insert_b(&mut self, b_pair: &(usize, Numeric));

    /// Inserts a Value into the conductance matrix (`a`) of the Solver.
    fn insert_cplx_a(&mut self, a_trpl: &(usize, usize, ComplexNumeric));

    /// Inserts a Value into the  known values Vector (`a`) of the Solver.
    fn insert_cplx_b(&mut self, b_pair: &(usize, ComplexNumeric));

    /// Solves the system
    fn solve(&mut self) -> Result<&Vec<Numeric>, SolverError>;

    /// Solves the complex valued system
    fn solve_cplx(&mut self) -> Result<&Vec<ComplexNumeric>, SolverError>;

    /// Computes the L2 norm of the residual `‖A·x − b‖₂` of the currently
    /// assembled system. Used by the Newton line search and convergence check.
    fn residual_norm(&self, x: &[Numeric]) -> Numeric;

    /// Clears the assembled matrix and right-hand side values while keeping
    /// any cached sparsity structure. Used before re-stamping at a new point.
    fn clear_values(&mut self);

    /// Resets the solver to a clean state, clearing all matrices and vectors.
    fn reset(&mut self);

    /// Assemble and solve a pure [`LinearSystem`].
    ///
    /// Default implementation: clear all values, replay the system's stamps
    /// into the backend and solve. Backends may override it with a more
    /// efficient path.
    ///
    /// # Errors
    ///
    /// Returns [`SolverError`] if the matrix is not invertible.
    fn solve_system(&mut self, system: &LinearSystem) -> Result<&Vec<Numeric>, SolverError> {
        self.reset();
        system.a().iter().for_each(|triplet| self.insert_a(triplet));
        system.b().iter().for_each(|pair| self.insert_b(pair));
        self.solve()
    }

    /// Assemble and solve the complex-valued part of a pure [`LinearSystem`].
    ///
    /// # Errors
    ///
    /// Returns [`SolverError`] if the matrix is not invertible.
    fn solve_cplx_system(
        &mut self,
        system: &LinearSystem,
    ) -> Result<&Vec<ComplexNumeric>, SolverError> {
        self.reset();
        system
            .cplx_a()
            .iter()
            .for_each(|triplet| self.insert_cplx_a(triplet));
        system
            .cplx_b()
            .iter()
            .for_each(|pair| self.insert_cplx_b(pair));
        self.solve_cplx()
    }
}

#[cfg(test)]
mod tests;
