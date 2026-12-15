//! Numeric LU factorization with partial pivoting.
//!
//! Phase 1 (current): dense right-looking LU on a pre-allocated work matrix.
//! Correct for any size; O(n³) time, O(n²) space in the work matrix, both
//! allocated once in `try_init`.
//!
//! Phase 2 (future): replace with CSparse-style sparse left-looking LU
//! (Gilbert-Peierls) using the etree reach for the nonzero pattern. The
//! `Solver` trait and solve pipeline stay unchanged.
//!
//! The kernel is generic over the scalar type so the same code path serves
//! both the real and the complex system (AC analysis).

use num::{Complex, One};

use super::symbolic::{FactorData, SymbolicAnalysis};
use crate::spot::{Numeric, PIVOT_MAGNITUDE_FLOOR, NUMERIC_ZERO};

/// Scalar abstraction for the LU kernel.
///
/// Provides the pivot magnitude comparison and the unit value; arithmetic
/// operators come from the `num` bounds on the generic parameter.
pub trait Scalar:
    Copy
    + Default
    + PartialEq
    + One
    + std::ops::Add<Output = Self>
    + std::ops::Sub<Output = Self>
    + std::ops::Mul<Output = Self>
    + std::ops::Div<Output = Self>
{
    /// Magnitude used for partial-pivot comparison.
    fn magnitude(&self) -> Numeric;
}

impl Scalar for Numeric {
    fn magnitude(&self) -> Numeric {
        self.abs()
    }
}

impl Scalar for Complex<Numeric> {
    fn magnitude(&self) -> Numeric {
        self.norm()
    }
}

/// Numeric LU factorization.
#[derive(Debug)]
pub struct NumericFactorization<S: Scalar> {
    /// L factor (unit diagonal, strictly lower).
    pub lower: FactorData<S>,
    /// U factor (upper triangular including diagonal).
    pub upper: FactorData<S>,
    /// Pivot sequence: `piv[k]` = original row index now at position `k`.
    /// `P·A` has row `k` = row `piv[k]` of `A`.
    pub piv: Vec<usize>,
    /// Dense work matrix (n×n, column-major) for the factorization.
    /// Allocated once in `try_init`; zero allocation per solve.
    work: Vec<S>,
}

impl<S: Scalar> NumericFactorization<S> {
    /// Create empty factorization with given capacities.
    ///
    /// `work` is the dense n×n elimination matrix, allocated here (once).
    pub fn with_capacity(n: usize, lnz: usize, unz: usize) -> Self {
        Self {
            lower: FactorData::with_capacity(n, lnz),
            upper: FactorData::with_capacity(n, unz),
            piv: vec![0; n],
            work: vec![S::default(); n * n],
        }
    }

    /// Perform numeric LU factorization with partial pivoting.
    ///
    /// Computes `P·A(:,q) = L·U` where `q` is the column permutation from
    /// the symbolic analysis and `P` is chosen by partial pivoting.
    ///
    /// # Arguments
    /// * `col_ptr`, `row_idx`, `values` - CSC matrix (original ordering)
    /// * `symbolic` - Symbolic analysis (contains `q`)
    ///
    /// # Errors
    /// Returns the column index where a zero pivot was found.
    pub fn factorize(
        &mut self,
        n: usize,
        col_ptr: &[usize],
        row_idx: &[usize],
        values: &[S],
        symbolic: &SymbolicAnalysis,
    ) -> Result<(), usize> {
        self.scatter_matrix(n, col_ptr, row_idx, values, symbolic);
        self.reset_pivots();
        (0..n).try_for_each(|k| self.eliminate_column(n, k))?;
        self.extract_factors(n);
        Ok(())
    }

    /// Scatter the CSC matrix into the dense work matrix, applying the
    /// column permutation `q`: work column `k` holds `A(:, q[k])`.
    fn scatter_matrix(
        &mut self,
        n: usize,
        col_ptr: &[usize],
        row_idx: &[usize],
        values: &[S],
        symbolic: &SymbolicAnalysis,
    ) {
        self.work.fill(S::default());
        (0..n).for_each(|k| {
            let orig_col = symbolic.q[k];
            let range = col_ptr[orig_col]..col_ptr[orig_col + 1];
            range.for_each(|j| self.work[k * n + row_idx[j]] = values[j]);
        });
    }

    /// Reset the pivot sequence to the identity permutation.
    fn reset_pivots(&mut self) {
        self.piv.iter_mut().enumerate().for_each(|(i, p)| *p = i);
    }

    /// One right-looking elimination step for column `k`.
    ///
    /// Finds the partial pivot, swaps rows, computes the multipliers and
    /// updates the trailing submatrix.
    ///
    /// # Errors
    /// Returns `k` when the remaining column is numerically zero.
    fn eliminate_column(&mut self, n: usize, k: usize) -> Result<(), usize> {
        let (pivot_row, pivot_mag) = self.find_pivot(n, k);
        if pivot_mag < PIVOT_MAGNITUDE_FLOOR {
            return Err(k);
        }
        if pivot_row != k {
            self.swap_rows(n, k, pivot_row);
        }
        self.apply_elimination(n, k);
        Ok(())
    }

    /// Find the partial pivot: largest `|work(i, k)|` for rows `i >= k`.
    ///
    /// The work matrix is column-major: entry `(row, col)` sits at
    /// `work[col * n + row]`. Returns `(row, magnitude)`.
    fn find_pivot(&self, n: usize, k: usize) -> (usize, Numeric) {
        (k..n)
            .map(|i| (i, self.work[k * n + i].magnitude()))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((k, NUMERIC_ZERO))
    }

    /// Swap rows `row_a` and `row_b` across all columns of the work matrix.
    fn swap_rows(&mut self, n: usize, row_a: usize, row_b: usize) {
        (0..n).for_each(|col| self.work.swap(col * n + row_a, col * n + row_b));
        self.piv.swap(row_a, row_b);
    }

    /// Compute the multipliers `L(i, k)` and update the trailing submatrix.
    fn apply_elimination(&mut self, n: usize, k: usize) {
        let pivot = self.work[k * n + k];
        (k + 1..n).for_each(|i| self.work[k * n + i] = self.work[k * n + i] / pivot);

        (k + 1..n).for_each(|col| self.update_column(n, k, col));
    }

    /// Update trailing column `col` after eliminating column `k`:
    /// `A(i, col) -= L(i, k) * U(k, col)` for all rows `i > k`.
    fn update_column(&mut self, n: usize, k: usize, col: usize) {
        let u_kj = self.work[col * n + k];
        if u_kj == S::default() {
            return;
        }
        (k + 1..n).for_each(|i| {
            let update = self.work[k * n + i] * u_kj;
            self.work[col * n + i] = self.work[col * n + i] - update;
        });
    }

    /// Extract L and U into sparse (CSC) format from the reduced matrix.
    ///
    /// Entries below the diagonal belong to `lower`, entries on and above
    /// the diagonal belong to `upper`.
    fn extract_factors(&mut self, n: usize) {
        self.lower.idx.clear();
        self.lower.val.clear();
        self.upper.idx.clear();
        self.upper.val.clear();

        (0..n).for_each(|k| {
            self.extract_column(n, k);
            self.lower.ptr[k + 1] = self.lower.idx.len();
            self.upper.ptr[k + 1] = self.upper.idx.len();
        });
    }

    /// Extract one column `k` of `lower` and `upper` from the work matrix.
    fn extract_column(&mut self, n: usize, k: usize) {
        (k + 1..n).for_each(|i| {
            let v = self.work[k * n + i];
            if v != S::default() {
                self.lower.idx.push(i);
                self.lower.val.push(v);
            }
        });
        (0..=k).for_each(|i| {
            let v = self.work[k * n + i];
            if v != S::default() {
                self.upper.idx.push(i);
                self.upper.val.push(v);
            }
        });
    }
}

/// Solve `L·y = b` (forward substitution, unit diagonal).
///
/// `L` is stored in CSC with strictly lower entries; the diagonal is
/// implicitly 1 and is not stored.
pub fn lsolve<S: Scalar>(lower: &FactorData<S>, b: &[S], x: &mut [S]) {
    let n = b.len();
    x.copy_from_slice(b);
    (0..n).for_each(|col| {
        let xj = x[col];
        if xj != S::default() {
            (lower.ptr[col]..lower.ptr[col + 1]).for_each(|j| {
                let row = lower.idx[j];
                x[row] = x[row] - lower.val[j] * xj;
            });
        }
    });
}

/// Solve `U·x = y` (backward substitution).
///
/// `U` is stored in CSC with entries at row <= col (upper triangular).
pub fn usolve<S: Scalar>(upper: &FactorData<S>, b: &[S], x: &mut [S]) {
    let n = b.len();
    x.copy_from_slice(b);
    (0..n).rev().for_each(|col| {
        usolve_column(upper, col, x);
    });
}

/// Back-substitute one column: divide by the diagonal and update rows above.
fn usolve_column<S: Scalar>(upper: &FactorData<S>, col: usize, x: &mut [S]) {
    let diag = upper.val[upper.ptr[col]..upper.ptr[col + 1]]
        .iter()
        .zip(&upper.idx[upper.ptr[col]..upper.ptr[col + 1]])
        .find_map(|(&v, &row)| (row == col).then_some(v))
        .unwrap_or_else(S::one);
    x[col] = x[col] / diag;
    let xc = x[col];
    upper.idx[upper.ptr[col]..upper.ptr[col + 1]]
        .iter()
        .zip(&upper.val[upper.ptr[col]..upper.ptr[col + 1]])
        .for_each(|(&row, &v)| {
            if row < col {
                x[row] = x[row] - v * xc;
            }
        });
}

/// Apply row permutation: `y[i] = b[piv[i]]`.
///
/// `piv` is the pivot sequence from factorization: row `piv[i]` of the
/// original matrix becomes row `i` of `P·A`.
pub fn apply_row_permutation(piv: &[usize], b: &[Numeric], y: &mut [Numeric]) {
    piv.iter()
        .zip(y.iter_mut())
        .for_each(|(&p, y_i)| *y_i = b[p]);
}
