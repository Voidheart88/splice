//! KLU-style supernodal sparse LU solver.
//!
//! A fully independent second solver: circuit matrices are permuted to
//! block triangular form ([`btf`]), each block is ordered, and the
//! factorization is supernodal with threshold partial pivoting.
//!
//! The solver is selectable as `splice-klu` once wired through
//! [`Solvers`](super::Solvers); `SpliceSolver` stays the reference and
//! default.
//!
//! Milestone state: the symbolic block triangular form runs in
//! [`Solver::try_init`]; the per-block ordering and the supernodal numeric
//! kernel are the next milestones.

pub mod amd;
pub mod btf;
pub mod symbolic;

use super::{Solver, SolverError};
use crate::spot::{ComplexNumeric, Numeric};

/// A KLU-style supernodal sparse LU solver.
#[derive(Debug, Default)]
pub struct SpliceKluSolver {
    /// Number of unknowns.
    vars: usize,
}

impl Solver for SpliceKluSolver {
    fn new(vars: usize) -> Result<Self, SolverError> {
        Ok(Self { vars })
    }

    /// Symbolic analysis of the pattern.
    ///
    /// Computes the block triangular form of the real pattern. The
    /// per-block ordering and the supernode partition build on it in the
    /// next milestones.
    fn try_init(
        &mut self,
        a_matrix: Vec<(usize, usize)>,
        _: Vec<(usize, usize)>,
    ) -> Result<(), SolverError> {
        let mut columns = vec![Vec::new(); self.vars];
        a_matrix
            .iter()
            .for_each(|&(row, col)| columns[col].push(row));
        let btf = btf::block_triangular_form(self.vars, &columns);
        let orderings = amd::block_orderings(&btf, &columns);
        let symbolic = symbolic::analyze(self.vars, &columns, &btf, &orderings);
        log::debug!(
            "splice-klu: {} block(s), {} supernode(s), {} stored entries",
            btf.block_count(),
            symbolic.supernodes.len(),
            symbolic.nnz()
        );
        Ok(())
    }

    fn insert_a(&mut self, _: &(usize, usize, Numeric)) {}

    fn insert_b(&mut self, _: &(usize, Numeric)) {}

    fn insert_cplx_a(&mut self, _: &(usize, usize, ComplexNumeric)) {}

    fn insert_cplx_b(&mut self, _: &(usize, ComplexNumeric)) {}

    /// The supernodal numeric factorization is the next milestone: until it
    /// lands the solver reports the system as not invertible instead of
    /// returning a wrong solution.
    fn solve(&mut self) -> Result<&[Numeric], SolverError> {
        Err(SolverError::MatrixNonInvertible)
    }

    /// See [`Solver::solve`] - the complex kernel is the same milestone.
    fn solve_cplx(&mut self) -> Result<&[ComplexNumeric], SolverError> {
        Err(SolverError::MatrixNonInvertible)
    }

    fn clear_values(&mut self) {}

    fn reset(&mut self) {}
}
