//! KLU-style supernodal sparse LU solver.
//!
//! A fully independent second solver: circuit matrices are permuted to
//! block triangular form ([`btf`]), each block is ordered ([`amd`]), the
//! supernodal structure is analyzed ([`symbolic`]) and factored
//! ([`numeric`]) with threshold partial pivoting.
//!
//! The solver is selectable as `splice-klu` through [`Solvers`](super::Solvers);
//! `SpliceSolver` stays the reference and default.
//!
//! Milestone state: real and complex factorizations/solves are in place;
//! pivot-replay refactorization, the zero-allocation path and the tau sweep
//! are the next milestones of this branch.

pub mod amd;
pub mod btf;
pub mod numeric;
pub mod symbolic;

use super::{Solver, SolverError};
use crate::spot::{ComplexNumeric, Numeric};
use numeric::NumericLu;
use symbolic::Symbolic;

/// Threshold of the partial pivoting (relative to the column maximum).
const PIVOT_THRESHOLD: Numeric = 1e-3;

/// A KLU-style supernodal sparse LU solver.
#[derive(Debug, Default)]
pub struct SpliceKluSolver {
    /// Number of unknowns.
    vars: usize,
    /// Supernodal symbolic analysis of the pattern.
    symbolic: Option<Symbolic>,
    /// Assembled real matrix entries (row, column, value).
    real_a: Vec<(usize, usize, Numeric)>,
    /// Assembled real right-hand side.
    real_b: Vec<(usize, Numeric)>,
    /// Assembled complex matrix entries.
    cplx_a: Vec<(usize, usize, ComplexNumeric)>,
    /// Assembled complex right-hand side.
    cplx_b: Vec<(usize, ComplexNumeric)>,
    /// Last real factorization.
    factorization: Option<NumericLu<Numeric>>,
    /// Last complex factorization.
    cplx_factorization: Option<NumericLu<ComplexNumeric>>,
    /// Solution of the last real solve.
    x: Vec<Numeric>,
    /// Solution of the last complex solve.
    cplx_x: Vec<ComplexNumeric>,
}

impl SpliceKluSolver {
    /// Inverse permutations `(column position, row position)` of the
    /// symbolic ordering.
    fn positions(&self, symbolic: &Symbolic) -> (Vec<usize>, Vec<usize>) {
        let mut col_pos = vec![0; self.vars];
        symbolic
            .col_perm
            .iter()
            .enumerate()
            .for_each(|(new, &old)| col_pos[old] = new);
        let mut row_pos = vec![0; self.vars];
        symbolic
            .row_perm
            .iter()
            .enumerate()
            .for_each(|(new, &old)| row_pos[old] = new);
        (col_pos, row_pos)
    }
}

impl Solver for SpliceKluSolver {
    fn new(vars: usize) -> Result<Self, SolverError> {
        Ok(Self {
            vars,
            x: vec![Numeric::default(); vars],
            cplx_x: vec![ComplexNumeric::default(); vars],
            ..Self::default()
        })
    }

    /// Symbolic analysis of the pattern: BTF, per-block ordering, supernodes.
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
        self.symbolic = Some(symbolic);
        Ok(())
    }

    fn insert_a(&mut self, entry: &(usize, usize, Numeric)) {
        self.real_a.push(*entry);
    }

    fn insert_b(&mut self, entry: &(usize, Numeric)) {
        self.real_b.push(*entry);
    }

    fn insert_cplx_a(&mut self, entry: &(usize, usize, ComplexNumeric)) {
        self.cplx_a.push(*entry);
    }

    fn insert_cplx_b(&mut self, entry: &(usize, ComplexNumeric)) {
        self.cplx_b.push(*entry);
    }

    fn solve(&mut self) -> Result<&[Numeric], SolverError> {
        let Some(symbolic) = &self.symbolic else {
            return Err(SolverError::MatrixNonInvertible);
        };
        let (col_pos, row_pos) = self.positions(symbolic);

        // Permute the pattern into the solver's ordering.
        let mut columns: Vec<Vec<(usize, Numeric)>> = vec![Vec::new(); self.vars];
        self.real_a.iter().for_each(|&(row, col, value)| {
            columns[col_pos[col]].push((row_pos[row], value));
        });
        columns
            .iter_mut()
            .for_each(|entries| entries.sort_unstable_by_key(|&(row, _)| row));

        let factorization = self.factorization.as_ref().map_or_else(
            || numeric::factorize(symbolic, &columns, PIVOT_THRESHOLD),
            |previous| numeric::refactorize(symbolic, &columns, previous, PIVOT_THRESHOLD),
        );
        // A failed factorization leaves its entries to the caller, which
        // resets before the next assembly (`Solver::solve_system`).
        let factorization = factorization.ok_or(SolverError::MatrixNonInvertible)?;

        // Right-hand side in the permuted row order, then solve.
        let mut rhs = vec![Numeric::default(); self.vars];
        self.real_b
            .iter()
            .for_each(|&(row, value)| rhs[row] += value);
        let mut z: Vec<Numeric> = symbolic.row_perm.iter().map(|&row| rhs[row]).collect();
        factorization.solve(symbolic, &mut z);

        // Back to the original column order.
        symbolic
            .col_perm
            .iter()
            .enumerate()
            .for_each(|(new, &old)| self.x[old] = z[new]);

        self.factorization = Some(factorization);
        self.clear_values();
        Ok(&self.x)
    }

    fn solve_cplx(&mut self) -> Result<&[ComplexNumeric], SolverError> {
        let Some(symbolic) = &self.symbolic else {
            return Err(SolverError::MatrixNonInvertible);
        };
        let (col_pos, row_pos) = self.positions(symbolic);

        let mut columns: Vec<Vec<(usize, ComplexNumeric)>> = vec![Vec::new(); self.vars];
        self.cplx_a.iter().for_each(|&(row, col, value)| {
            columns[col_pos[col]].push((row_pos[row], value));
        });
        columns
            .iter_mut()
            .for_each(|entries| entries.sort_unstable_by_key(|&(row, _)| row));

        let factorization = self.cplx_factorization.as_ref().map_or_else(
            || numeric::factorize(symbolic, &columns, PIVOT_THRESHOLD),
            |previous| numeric::refactorize(symbolic, &columns, previous, PIVOT_THRESHOLD),
        );
        // A failed factorization leaves its entries to the caller, which
        // resets before the next assembly (`Solver::solve_system`).
        let factorization = factorization.ok_or(SolverError::MatrixNonInvertible)?;

        let mut rhs = vec![ComplexNumeric::default(); self.vars];
        self.cplx_b
            .iter()
            .for_each(|&(row, value)| rhs[row] += value);
        let mut z: Vec<ComplexNumeric> = symbolic.row_perm.iter().map(|&row| rhs[row]).collect();
        factorization.solve(symbolic, &mut z);

        symbolic
            .col_perm
            .iter()
            .enumerate()
            .for_each(|(new, &old)| self.cplx_x[old] = z[new]);

        self.cplx_factorization = Some(factorization);
        self.clear_values();
        Ok(&self.cplx_x)
    }

    fn clear_values(&mut self) {
        self.real_a.clear();
        self.real_b.clear();
        self.cplx_a.clear();
        self.cplx_b.clear();
    }

    fn reset(&mut self) {
        self.clear_values();
        self.factorization = None;
        self.cplx_factorization = None;
    }
}
