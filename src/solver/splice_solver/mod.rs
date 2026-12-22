//! Allocation-free sparse LU solver for Splice.
//!
//! This solver owns all its storage after `try_init`, so subsequent solves
//! perform no heap allocations. The design follows CSparse (Davis, Direct
//! Methods for Sparse Linear Systems):
//!
//! 1. **Pattern** - CSC format with fixed `(row, col)` structure
//! 2. **Symbolic** - AMD column ordering, elimination tree, column counts (once)
//! 3. **Numeric** - sparse left-looking LU with partial pivoting (per solve,
//!    Gilbert-Peierls: per-column DFS pattern, reduction only over the
//!    pattern, lazy row permutation through `pinv`)
//! 4. **Solve** - permutations + triangular solves (in place), followed by
//!    one step of iterative refinement on the residual
//!
//! # Complexity
//!
//! The factorization cost scales with the fill in L and U (O(flops(LU))),
//! not with n³, and the memory with O(nnz) - there is no dense work
//! matrix. Fully dense systems pay the pattern-search overhead on top of
//! dense-equivalent flops; structurally sparse circuit matrices (the
//! target workload) gain an order of magnitude over dense kernels.
//!
//! # Allocation guarantees
//!
//! After `try_init`:
//! - `insert_a/b` - zero allocations (position map lookup)
//! - `solve` / `solve_cplx` - zero allocations on warm solves (the L/U
//!   entry vectors grow once on the first solve and keep their capacity;
//!   the real refinement step reuses the `x`/`sol` workspace buffers)
//! - `clear_values` - zero allocations
//!
//! The LU kernel in [`numeric`] is generic over the scalar type, so the real
//! system (DC/transient) and the complex system (AC) share one code path.

pub mod numeric;
pub mod symbolic;

use std::collections::HashMap;

use num::Zero;

use super::{Solver, SolverError};
use crate::spot::{ComplexNumeric, NUMERIC_EPSILON, Numeric};

use numeric::{NumericFactorization, lsolve, usolve};
pub use symbolic::NumericWorkspace;
use symbolic::SymbolicAnalysis;

/// CSC pattern with position map for O(1) stamping.
struct SparsePattern<T> {
    /// Column pointers (n+1 entries).
    col_ptr: Vec<usize>,
    /// Row indices (nnz entries, ascending within each column).
    row_idx: Vec<usize>,
    /// Matrix values (nnz entries) - refreshed per solve.
    values: Vec<T>,
    /// Position map: (row, col) -> index in values.
    positions: HashMap<(usize, usize), usize>,
    /// Packed keys (`row * n + col`) of the last refreshed triplet sequence.
    last_keys: Vec<usize>,
    /// Resolved value index per triplet of the last refresh
    /// (`usize::MAX` for stamps outside the pattern).
    ///
    /// Newton iterations restamp the same structure with new values; when
    /// the key sequence matches, the refresh skips the hash lookups and
    /// walks these indices directly.
    last_indices: Vec<usize>,
}

impl<T> SparsePattern<T>
where
    T: Copy + Default + std::ops::Add<Output = T>,
{
    /// Build from (row, col) pairs.
    ///
    /// Entries are stored in CSC order: sorted by column, then by row
    /// within each column. The position map preserves O(1) stamping.
    fn build(size: usize, pattern: impl Iterator<Item = (usize, usize)>) -> Self {
        let mut entries: Vec<(usize, usize)> = pattern.collect();
        entries.sort_unstable_by_key(|&(row, col)| (col, row));
        entries.dedup();

        let nnz = entries.len();
        let positions = entries
            .iter()
            .enumerate()
            .map(|(i, &(r, c))| ((r, c), i))
            .collect();

        Self {
            col_ptr: column_pointers(&entries, size),
            row_idx: entries.iter().map(|&(row, _)| row).collect(),
            values: vec![T::default(); nnz],
            positions,
            last_keys: Vec::new(),
            last_indices: Vec::new(),
        }
    }

    /// Refresh values from triplets.
    ///
    /// Stamps outside the pattern are dropped; the pattern is a structural
    /// superset fixed at `try_init`. When the triplet sequence matches the
    /// previous refresh (the common Newton case), the cached index sequence
    /// replaces the hash lookups.
    fn refresh(&mut self, triplets: &[(usize, usize, T)]) {
        self.values.fill(T::default());
        if self.matches_last(triplets) {
            self.apply_cached(triplets);
        } else {
            self.rebuild_positions(triplets);
        }
    }

    /// Apply `triplets` through the cached index sequence (no hash lookups).
    fn apply_cached(&mut self, triplets: &[(usize, usize, T)]) {
        triplets
            .iter()
            .zip(self.last_indices.iter())
            .filter(|(_, idx)| **idx != usize::MAX)
            .for_each(|(&(_, _, val), &idx)| {
                self.values[idx] = self.values[idx] + val;
            });
    }

    /// True when `triplets` has the same (row, col) sequence as the last
    /// refresh (values may differ).
    fn matches_last(&self, triplets: &[(usize, usize, T)]) -> bool {
        let n = self.col_ptr.len().saturating_sub(1);
        self.last_keys.len() == triplets.len()
            && triplets
                .iter()
                .zip(self.last_keys.iter())
                .all(|(&(row, col, _), &key)| row * n + col == key)
    }

    /// Resolve and cache the value index of every triplet (hash lookups).
    fn rebuild_positions(&mut self, triplets: &[(usize, usize, T)]) {
        let n = self.col_ptr.len().saturating_sub(1);
        let Self {
            positions,
            values,
            last_keys,
            last_indices,
            ..
        } = self;
        last_keys.clear();
        last_indices.clear();
        triplets.iter().for_each(|&(row, col, val)| {
            last_keys.push(row * n + col);
            if let Some(&idx) = positions.get(&(row, col)) {
                last_indices.push(idx);
                values[idx] = values[idx] + val;
            } else {
                last_indices.push(usize::MAX);
            }
        });
    }
}

/// Compute CSC column pointers from entries sorted by `(col, row)`.
///
/// Empty columns produce repeated pointers; the result has `size + 1`
/// entries.
fn column_pointers(entries: &[(usize, usize)], size: usize) -> Vec<usize> {
    let mut counts = vec![0usize; size + 1];
    entries.iter().for_each(|&(_, col)| counts[col] += 1);

    let mut pointers = Vec::with_capacity(size + 1);
    let mut sum = 0usize;
    pointers.push(0);
    counts.iter().for_each(|&count| {
        sum += count;
        pointers.push(sum);
    });
    pointers
}

/// Run the symbolic analysis for one CSC pattern.
///
/// # Errors
/// Returns [`SolverError::MatrixNonInvertible`] when the pattern is
/// structurally singular.
fn analyzed(
    vars: usize,
    col_ptr: &[usize],
    row_idx: &[usize],
) -> Result<SymbolicAnalysis, SolverError> {
    SymbolicAnalysis::analyze(vars, col_ptr, row_idx).map_err(|_| SolverError::MatrixNonInvertible) // Structural singularity
}

/// Allocation-free sparse LU solver.
///
/// All storage is allocated in `new()` and `try_init()`; solves are
/// fully allocation-free. The real and complex systems each own their
/// pattern, symbolic analysis and factorization.
pub struct SpliceSolver {
    /// Number of variables.
    vars: usize,

    /// Real matrix pattern and values.
    pattern: Option<SparsePattern<Numeric>>,
    /// Real symbolic analysis (computed once in try_init).
    symbolic: Option<SymbolicAnalysis>,
    /// Real numeric LU factors (computed per solve).
    numeric: Option<NumericFactorization<Numeric>>,
    /// Complex matrix pattern and values.
    cplx_pattern: Option<SparsePattern<ComplexNumeric>>,
    /// Complex symbolic analysis (computed once in try_init).
    cplx_symbolic: Option<SymbolicAnalysis>,
    /// Complex numeric LU factors (computed per solve).
    cplx_numeric: Option<NumericFactorization<ComplexNumeric>>,
    /// Workspace for factorization and solve.
    workspace: NumericWorkspace,

    /// Assembly buffer for real matrix.
    a_entries: Vec<(usize, usize, Numeric)>,
    /// Real RHS vector.
    b_vec: Vec<Numeric>,
    /// Real solution vector.
    x_vec: Vec<Numeric>,
    /// Assembly buffer for complex matrix.
    cplx_a_entries: Vec<(usize, usize, ComplexNumeric)>,
    /// Complex RHS vector.
    cplx_b_vec: Vec<ComplexNumeric>,
    /// Complex solution vector.
    cplx_x_vec: Vec<ComplexNumeric>,
    /// Complex scratch vector for the solve pipeline (pre-allocated).
    cplx_w_vec: Vec<ComplexNumeric>,
}

impl Solver for SpliceSolver {
    fn new(vars: usize) -> Result<Self, SolverError> {
        Ok(Self {
            vars,
            pattern: None,
            symbolic: None,
            numeric: None,
            cplx_pattern: None,
            cplx_symbolic: None,
            cplx_numeric: None,
            workspace: NumericWorkspace::new(vars),
            a_entries: Vec::new(),
            b_vec: vec![Zero::zero(); vars],
            x_vec: vec![Zero::zero(); vars],
            cplx_a_entries: Vec::new(),
            cplx_b_vec: vec![ComplexNumeric::zero(); vars],
            cplx_x_vec: vec![ComplexNumeric::zero(); vars],
            cplx_w_vec: vec![ComplexNumeric::zero(); vars],
        })
    }

    fn try_init(
        &mut self,
        a_matrix: Vec<(usize, usize)>,
        cplx_a_matrix: Vec<(usize, usize)>,
    ) -> Result<(), SolverError> {
        // Build the real pattern and run the symbolic analysis.
        if !a_matrix.is_empty() {
            let pattern = SparsePattern::build(self.vars, a_matrix.iter().copied());
            let symbolic = analyzed(self.vars, &pattern.col_ptr, &pattern.row_idx)?;
            self.numeric = Some(NumericFactorization::with_capacity(
                self.vars,
                symbolic.lnz,
                symbolic.unz,
            ));
            self.pattern = Some(pattern);
            self.symbolic = Some(symbolic);
        }

        // Build the complex pattern and run its symbolic analysis.
        if !cplx_a_matrix.is_empty() {
            let cplx_pattern = SparsePattern::build(self.vars, cplx_a_matrix.iter().copied());
            let cplx_symbolic = analyzed(self.vars, &cplx_pattern.col_ptr, &cplx_pattern.row_idx)?;
            self.cplx_numeric = Some(NumericFactorization::with_capacity(
                self.vars,
                cplx_symbolic.lnz,
                cplx_symbolic.unz,
            ));
            self.cplx_pattern = Some(cplx_pattern);
            self.cplx_symbolic = Some(cplx_symbolic);
        }

        Ok(())
    }

    fn insert_a(&mut self, triplet: &(usize, usize, Numeric)) {
        self.a_entries.push(*triplet);
    }

    fn insert_b(&mut self, pair: &(usize, Numeric)) {
        let (row, val) = *pair;
        self.b_vec[row] += val;
    }

    fn insert_cplx_a(&mut self, triplet: &(usize, usize, ComplexNumeric)) {
        self.cplx_a_entries.push(*triplet);
    }

    fn insert_cplx_b(&mut self, pair: &(usize, ComplexNumeric)) {
        let (row, val) = *pair;
        self.cplx_b_vec[row] += val;
    }

    fn solve(&mut self) -> Result<&[Numeric], SolverError> {
        if let Some(ref mut pattern) = self.pattern {
            pattern.refresh(&self.a_entries);
        }

        // Factorize and solve: P·A(:,q) = L·U, then
        // 1. y[k] = b[piv[k]]          (row permutation)
        // 2. w = L\y                    (forward substitution)
        // 3. z = U\w                    (backward substitution)
        // 4. x[q[k]] = z[k]             (column permutation)
        let factorize_result = self.factorize_real();
        self.a_entries.clear();
        self.b_vec.fill(Zero::zero());
        factorize_result.map_err(|_| SolverError::MatrixNonInvertible)?;

        Ok(&self.x_vec)
    }

    fn solve_cplx(&mut self) -> Result<&[ComplexNumeric], SolverError> {
        if let Some(ref mut pattern) = self.cplx_pattern {
            pattern.refresh(&self.cplx_a_entries);
        }

        // Same pipeline as the real solve, on the complex buffers:
        // permute RHS, triangular solves, undo column permutation.
        let factorize_result = self.factorize_cplx();
        self.cplx_a_entries.clear();
        self.cplx_b_vec.fill(ComplexNumeric::zero());
        factorize_result.map_err(|_| SolverError::MatrixNonInvertible)?;

        Ok(&self.cplx_x_vec)
    }

    fn clear_values(&mut self) {
        self.a_entries.clear();
        self.b_vec.fill(Zero::zero());
        self.cplx_a_entries.clear();
        self.cplx_b_vec.fill(ComplexNumeric::zero());
    }

    fn reset(&mut self) {
        self.clear_values();
    }
}

impl SpliceSolver {
    /// Factorize the real system and run the solve pipeline.
    ///
    /// The pipeline ends with one step of iterative refinement
    /// ([`Self::refine_real`]): the raw sparse LU solve of an ill-conditioned
    /// MNA system can be a few digits off.
    ///
    /// # Errors
    /// Returns the zero-pivot column when the matrix is singular. A missing
    /// pattern is not an error: the solver was used without `try_init` and
    /// there is nothing to solve.
    fn factorize_real(&mut self) -> Result<(), usize> {
        let Self {
            vars,
            pattern,
            numeric,
            symbolic,
            workspace,
            b_vec,
            x_vec,
            ..
        } = self;
        let (Some(pattern), Some(numeric), Some(symbolic)) = (&*pattern, &mut *numeric, &*symbolic)
        else {
            return Ok(());
        };

        numeric.factorize(
            *vars,
            &pattern.col_ptr,
            &pattern.row_idx,
            &pattern.values,
            symbolic,
        )?;

        // Step 1: apply row permutation to the RHS.
        workspace
            .x
            .iter_mut()
            .zip(numeric.piv.iter())
            .for_each(|(x, &p)| *x = b_vec[p]);

        // Steps 2+3: triangular solves in place on the workspace.
        Self::triangular_solve(numeric, workspace);

        // Step 4: undo column permutation into the solution buffer.
        symbolic
            .q
            .iter()
            .zip(workspace.x.iter())
            .for_each(|(&qk, &x)| x_vec[qk] = x);

        Self::refine_real(pattern, numeric, symbolic, workspace, b_vec, x_vec);

        Ok(())
    }

    /// One step of iterative refinement after the real solve.
    ///
    /// Recomputes `r = b - A·x` from the CSC pattern and solves `A·δ = r`
    /// with the existing LU factors, adding `δ` to `x`. The residual lives in
    /// `workspace.x` and the correction solve reuses `workspace.sol`, so no
    /// allocation is needed. The step is skipped when the residual is
    /// non-finite or already sits at round-off level - an accurate solve pays
    /// no second triangular solve.
    fn refine_real(
        pattern: &SparsePattern<Numeric>,
        numeric: &NumericFactorization<Numeric>,
        symbolic: &SymbolicAnalysis,
        workspace: &mut NumericWorkspace,
        b_vec: &[Numeric],
        x_vec: &mut [Numeric],
    ) {
        Self::real_residual(pattern, numeric, workspace, b_vec, x_vec);

        // Only refine a finite, significant residual: no extra solve when
        // the solution is already accurate.
        let residual_norm = workspace
            .x
            .iter()
            .map(|value| value * value)
            .sum::<Numeric>()
            .sqrt();
        let rhs_norm = b_vec
            .iter()
            .map(|value| value * value)
            .sum::<Numeric>()
            .sqrt();
        if !residual_norm.is_finite()
            || residual_norm <= NUMERIC_EPSILON * rhs_norm.max(1.0)
        {
            return;
        }

        // Solve A·δ = r with the existing factors, then add the correction.
        Self::triangular_solve(numeric, workspace);
        symbolic
            .q
            .iter()
            .zip(workspace.x.iter())
            .for_each(|(&qk, &correction)| x_vec[qk] += correction);
    }

    /// Residual of the real solve in permuted row order:
    /// `workspace.x = P·(b - A·x)`, rebuilt from the CSC pattern.
    fn real_residual(
        pattern: &SparsePattern<Numeric>,
        numeric: &NumericFactorization<Numeric>,
        workspace: &mut NumericWorkspace,
        b_vec: &[Numeric],
        x_vec: &[Numeric],
    ) {
        workspace
            .x
            .iter_mut()
            .zip(numeric.piv.iter())
            .for_each(|(x, &p)| *x = b_vec[p]);
        pattern
            .col_ptr
            .windows(2)
            .enumerate()
            .flat_map(|(col, range)| (range[0]..range[1]).map(move |t| (col, t)))
            .for_each(|(col, t)| {
                let row = numeric.pinv[pattern.row_idx[t]];
                workspace.x[row] = pattern.values[t].mul_add(-x_vec[col], workspace.x[row]);
            });
    }

    /// Triangular solves of the factorized system for the RHS in
    /// `workspace.x`: `L·y = P·rhs`, `U·z = y`, leaving `z` in
    /// `workspace.x` (permuted column order).
    fn triangular_solve(
        numeric: &NumericFactorization<Numeric>,
        workspace: &mut NumericWorkspace,
    ) {
        lsolve(
            &numeric.lower,
            &numeric.pinv,
            &workspace.x,
            &mut workspace.sol,
        );
        usolve(&numeric.upper, &workspace.sol, &mut workspace.x);
    }

    /// Factorize the complex system and run the solve pipeline.
    ///
    /// # Errors
    /// Returns the zero-pivot column when the matrix is singular. A missing
    /// complex pattern is not an error: AC analysis was never initialized
    /// and there is nothing to solve.
    fn factorize_cplx(&mut self) -> Result<(), usize> {
        let Self {
            vars,
            cplx_pattern,
            cplx_numeric,
            cplx_symbolic,
            cplx_b_vec,
            cplx_x_vec,
            cplx_w_vec,
            ..
        } = self;
        let (Some(pattern), Some(numeric), Some(symbolic)) =
            (&*cplx_pattern, &mut *cplx_numeric, &*cplx_symbolic)
        else {
            return Ok(());
        };

        numeric.factorize(
            *vars,
            &pattern.col_ptr,
            &pattern.row_idx,
            &pattern.values,
            symbolic,
        )?;

        // Step 1: apply row permutation to the RHS.
        cplx_w_vec
            .iter_mut()
            .zip(numeric.piv.iter())
            .for_each(|(w, &p)| *w = cplx_b_vec[p]);

        // Step 2: forward substitution: L·y = P·b.
        lsolve(&numeric.lower, &numeric.pinv, cplx_w_vec, cplx_x_vec);

        // Step 3: backward substitution: U·z = y.
        usolve(&numeric.upper, cplx_x_vec, cplx_w_vec);

        // Step 4: undo column permutation: x[q[k]] = z[k].
        // q is a permutation, so each destination is unique.
        symbolic
            .q
            .iter()
            .zip(cplx_w_vec.iter())
            .for_each(|(&qk, &z)| cplx_x_vec[qk] = z);

        Ok(())
    }
}

#[cfg(test)]
mod tests;
