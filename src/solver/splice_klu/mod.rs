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
//! Every per-solve buffer (columns, permutations, panels, workspace,
//! right-hand sides) is owned by the solver and reused, so a warm solve
//! performs no heap allocation.

pub mod amd;
pub mod btf;
pub mod numeric;
pub mod symbolic;

use super::{Solver, SolverError};
use crate::spot::{ComplexNumeric, Numeric};
use numeric::{NumericLu, Workspace};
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
    /// Original -> permuted column position.
    col_pos: Vec<usize>,
    /// Original -> permuted row position.
    row_pos: Vec<usize>,
    /// Assembled real matrix entries (row, column, value).
    real_a: Vec<(usize, usize, Numeric)>,
    /// Assembled real right-hand side.
    real_b: Vec<(usize, Numeric)>,
    /// Assembled complex matrix entries.
    cplx_a: Vec<(usize, usize, ComplexNumeric)>,
    /// Assembled complex right-hand side.
    cplx_b: Vec<(usize, ComplexNumeric)>,
    /// Real matrix in the permuted ordering, column by column.
    real_columns: Vec<Vec<(usize, Numeric)>>,
    /// Complex matrix in the permuted ordering.
    cplx_columns: Vec<Vec<(usize, ComplexNumeric)>>,
    /// Real LU factors (kept across solves for pivot replay).
    real_factor: Option<NumericLu<Numeric>>,
    /// Complex LU factors.
    cplx_factor: Option<NumericLu<ComplexNumeric>>,
    /// Real factorization buffers.
    real_workspace: Workspace<Numeric>,
    /// Complex factorization buffers.
    cplx_workspace: Workspace<ComplexNumeric>,
    /// Real right-hand side in the permuted row order.
    real_rhs: Vec<Numeric>,
    /// Complex right-hand side in the permuted row order.
    cplx_rhs: Vec<ComplexNumeric>,
    /// Solution of the last real solve.
    x: Vec<Numeric>,
    /// Solution of the last complex solve.
    cplx_x: Vec<ComplexNumeric>,
}

impl SpliceKluSolver {
    /// Moves the assembled real entries into the permuted column structure.
    fn assemble_real(&mut self) {
        let (col_pos, row_pos) = (&self.col_pos, &self.row_pos);
        self.real_columns.iter_mut().for_each(Vec::clear);
        self.real_a.iter().for_each(|&(row, col, value)| {
            self.real_columns[col_pos[col]].push((row_pos[row], value));
        });
        self.real_columns
            .iter_mut()
            .for_each(|entries| entries.sort_unstable_by_key(|&(row, _)| row));
    }

    /// Moves the assembled complex entries into the permuted column structure.
    fn assemble_cplx(&mut self) {
        let (col_pos, row_pos) = (&self.col_pos, &self.row_pos);
        self.cplx_columns.iter_mut().for_each(Vec::clear);
        self.cplx_a.iter().for_each(|&(row, col, value)| {
            self.cplx_columns[col_pos[col]].push((row_pos[row], value));
        });
        self.cplx_columns
            .iter_mut()
            .for_each(|entries| entries.sort_unstable_by_key(|&(row, _)| row));
    }
}

impl Solver for SpliceKluSolver {
    fn new(vars: usize) -> Result<Self, SolverError> {
        Ok(Self {
            vars,
            col_pos: vec![0; vars],
            row_pos: vec![0; vars],
            real_workspace: Workspace::new(vars),
            cplx_workspace: Workspace::new(vars),
            real_rhs: vec![Numeric::default(); vars],
            cplx_rhs: vec![ComplexNumeric::default(); vars],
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

        symbolic
            .col_perm
            .iter()
            .enumerate()
            .for_each(|(new, &old)| self.col_pos[old] = new);
        symbolic
            .row_perm
            .iter()
            .enumerate()
            .for_each(|(new, &old)| self.row_pos[old] = new);
        self.real_columns = vec![Vec::new(); self.vars];
        self.cplx_columns = vec![Vec::new(); self.vars];
        self.real_factor = Some(NumericLu::with_capacity(&symbolic));
        self.cplx_factor = Some(NumericLu::with_capacity(&symbolic));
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
        if self.symbolic.is_none() {
            return Err(SolverError::MatrixNonInvertible);
        }
        self.assemble_real();
        let symbolic = self
            .symbolic
            .as_ref()
            .ok_or(SolverError::MatrixNonInvertible)?;
        let factor = self
            .real_factor
            .as_mut()
            .ok_or(SolverError::MatrixNonInvertible)?;
        let factored = numeric::factorize_into(
            symbolic,
            &self.real_columns,
            PIVOT_THRESHOLD,
            factor,
            &mut self.real_workspace,
        );
        if !factored {
            return Err(SolverError::MatrixNonInvertible);
        }

        // Right-hand side in the permuted row order, then solve.
        self.real_rhs
            .iter_mut()
            .for_each(|value| *value = Numeric::default());
        self.real_b
            .iter()
            .for_each(|&(row, value)| self.real_rhs[row] += value);
        self.real_workspace
            .permute(&mut self.real_rhs, &symbolic.row_perm);
        factor.solve(symbolic, &mut self.real_rhs, &mut self.real_workspace);

        // Back to the original column order.
        symbolic
            .col_perm
            .iter()
            .enumerate()
            .for_each(|(new, &old)| self.x[old] = self.real_rhs[new]);

        // One step of iterative refinement: circuit MNA systems are
        // ill-conditioned enough that the raw solve can be a few digits off.
        self.real_rhs
            .iter_mut()
            .for_each(|value| *value = Numeric::default());
        self.real_b
            .iter()
            .for_each(|&(row, value)| self.real_rhs[row] += value);
        self.real_a.iter().for_each(|&(row, col, value)| {
            self.real_rhs[row] = value.mul_add(-self.x[col], self.real_rhs[row]);
        });
        self.real_workspace
            .permute(&mut self.real_rhs, &symbolic.row_perm);
        factor.solve(symbolic, &mut self.real_rhs, &mut self.real_workspace);
        symbolic
            .col_perm
            .iter()
            .enumerate()
            .for_each(|(new, &old)| self.x[old] += self.real_rhs[new]);

        self.clear_values();
        Ok(&self.x)
    }

    fn solve_cplx(&mut self) -> Result<&[ComplexNumeric], SolverError> {
        if self.symbolic.is_none() {
            return Err(SolverError::MatrixNonInvertible);
        }
        self.assemble_cplx();
        let symbolic = self
            .symbolic
            .as_ref()
            .ok_or(SolverError::MatrixNonInvertible)?;
        let factor = self
            .cplx_factor
            .as_mut()
            .ok_or(SolverError::MatrixNonInvertible)?;
        let factored = numeric::factorize_into(
            symbolic,
            &self.cplx_columns,
            PIVOT_THRESHOLD,
            factor,
            &mut self.cplx_workspace,
        );
        if !factored {
            return Err(SolverError::MatrixNonInvertible);
        }

        self.cplx_rhs
            .iter_mut()
            .for_each(|value| *value = ComplexNumeric::default());
        self.cplx_b
            .iter()
            .for_each(|&(row, value)| self.cplx_rhs[row] += value);
        self.cplx_workspace
            .permute(&mut self.cplx_rhs, &symbolic.row_perm);
        factor.solve(symbolic, &mut self.cplx_rhs, &mut self.cplx_workspace);

        symbolic
            .col_perm
            .iter()
            .enumerate()
            .for_each(|(new, &old)| self.cplx_x[old] = self.cplx_rhs[new]);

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
        // The factorization stays: its pivot sequence is replayed.
        self.clear_values();
    }
}

#[cfg(test)]
mod tests;
