//! Sparse numeric LU factorization with partial pivoting.
//!
//! Gilbert-Peierls left-looking LU (Davis, *Direct Methods for Sparse
//! Linear Systems*, chapter 6): each column is reduced only against the
//! previously computed columns it actually touches.
//!
//! - **Symbolic step** (per column): a depth-first search over the graph of
//!   the already-factored columns finds the nonzero pattern of column `k`.
//! - **Numeric step** (per column): the reduction runs only over that
//!   pattern; partial pivoting permutes rows lazily through `pinv`.
//!
//! # Row numbering
//!
//! The stored `L` keeps **original** row numbers and is re-interpreted
//! through the current permutation at use time; a pivot swap therefore
//! only touches the dense work vector and the two permutation arrays,
//! never the stored factors. `U` rows are final permuted positions
//! (an entry at row `i <= k` never moves again, because later swaps only
//! involve positions `> k`).
//!
//! # Allocation guarantees
//!
//! All buffers are allocated once in `try_init`. The L/U entry vectors
//! grow on the first solve (their entry counts depend on the pivot
//! sequence) and keep their capacity, so warm solves perform no heap
//! allocations.
//!
//! The kernel is generic over the scalar type so the real system
//! (DC/transient) and the complex AC system share one code path.

use num::{Complex, One};

use super::symbolic::{FactorData, SymbolicAnalysis};
use crate::spot::{NUMERIC_ZERO, Numeric, PIVOT_MAGNITUDE_FLOOR};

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

/// Numeric LU factorization (sparse left-looking, Gilbert-Peierls).
#[derive(Debug)]
pub struct NumericFactorization<S: Scalar> {
    /// L factor (unit diagonal, strictly lower).
    ///
    /// Row indices are **original** row numbers; map through [`Self::pinv`]
    /// at use time.
    pub lower: FactorData<S>,
    /// U factor (upper triangular including diagonal).
    ///
    /// Row indices are final permuted positions, ascending within each
    /// column.
    pub upper: FactorData<S>,
    /// Pivot sequence: `piv[k]` = original row index now at position `k`.
    /// `P·A` has row `k` = row `piv[k]` of `A`.
    pub piv: Vec<usize>,
    /// Inverse permutation: `pinv[r]` = current position of original row `r`.
    pub pinv: Vec<usize>,
    /// DFS visited marks, timestamped by `column + 1`.
    mark: Vec<usize>,
    /// Nonzero pattern of the current column (reused buffer).
    pattern: Vec<usize>,
    /// DFS stack (reused buffer).
    dfs_stack: Vec<usize>,
    /// Dense scatter vector for one column (n entries).
    x: Vec<S>,
}

impl<S: Scalar> NumericFactorization<S> {
    /// Create empty factorization with given capacities.
    ///
    /// `lnz`/`unz` are heuristic entry-count hints; the entry vectors grow
    /// on the first solve and keep their capacity afterwards.
    pub fn with_capacity(n: usize, lnz: usize, unz: usize) -> Self {
        Self {
            lower: FactorData::with_capacity(n, lnz),
            upper: FactorData::with_capacity(n, unz),
            piv: vec![0; n],
            pinv: vec![0; n],
            mark: vec![0; n],
            pattern: Vec::with_capacity(n),
            dfs_stack: Vec::with_capacity(n),
            x: vec![S::default(); n],
        }
    }

    /// Perform sparse LU factorization with partial pivoting.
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
        // Reset permutations to the identity.
        self.piv
            .iter_mut()
            .zip(self.pinv.iter_mut())
            .enumerate()
            .for_each(|(i, (p, pi))| {
                *p = i;
                *pi = i;
            });
        // Clear factors (capacity persists across solves).
        self.lower.idx.clear();
        self.lower.val.clear();
        self.lower.ptr.fill(0);
        self.upper.idx.clear();
        self.upper.val.clear();
        self.upper.ptr.fill(0);
        self.mark.fill(0);

        (0..n).try_for_each(|k| self.factorize_column(k, col_ptr, row_idx, values, &symbolic.q))
    }

    /// Factorize one column: symbolic pattern, numeric reduction, pivot.
    ///
    /// # Errors
    /// Returns `k` when the column is structurally empty or numerically
    /// singular below the diagonal.
    fn factorize_column(
        &mut self,
        k: usize,
        col_ptr: &[usize],
        row_idx: &[usize],
        values: &[S],
        q: &[usize],
    ) -> Result<(), usize> {
        let orig_col = q[k];
        // Split field borrows so the loops below can work disjointly.
        let Self {
            pattern,
            dfs_stack,
            mark,
            x,
            lower,
            upper,
            pinv,
            piv,
            ..
        } = self;

        // 1. Symbolic phase: DFS the elimination pattern of column k.
        pattern.clear();
        (col_ptr[orig_col]..col_ptr[orig_col + 1]).for_each(|j| {
            reach(k, pinv[row_idx[j]], pinv, lower, mark, dfs_stack, pattern);
        });
        if pattern.is_empty() {
            return Err(k); // structurally empty column
        }
        // Edges in the L-graph always go from smaller to larger positions,
        // so ascending order is a valid topological order for the reduction.
        pattern.sort_unstable();

        // 2. Record the column starts before pushing entries.
        lower.ptr[k] = lower.idx.len();
        upper.ptr[k] = upper.idx.len();

        // 3. Scatter A(:, q[k]) into the dense work vector.
        (col_ptr[orig_col]..col_ptr[orig_col + 1]).for_each(|j| {
            x[pinv[row_idx[j]]] = values[j];
        });

        // 4. Numeric reduction against pattern columns < k (ascending).
        let limit = pattern.partition_point(|&i| i < k);
        (0..limit).for_each(|t| {
            let i = pattern[t];
            let u_ik = x[i];
            upper.idx.push(i);
            upper.val.push(u_ik);
            // x -= L(:, i) * u_ik - rows map through the current pinv.
            (lower.ptr[i]..lower.ptr[i + 1]).for_each(|t| {
                let p = pinv[lower.idx[t]];
                x[p] = x[p] - lower.val[t] * u_ik;
            });
        });

        // 5. Partial pivot: largest |x[p]| over pattern positions >= k.
        let (pivot_row, pivot_mag) = pattern
            .iter()
            .filter(|&&p| p >= k)
            .map(|&p| (p, x[p].magnitude()))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((k, NUMERIC_ZERO));
        if pivot_mag < PIVOT_MAGNITUDE_FLOOR {
            // The whole reduced column is (numerically) zero: singular.
            return Err(k);
        }

        // 6. Swap rows k and pivot_row in the work vector and the
        //    permutations; the stored factors keep original rows.
        if pivot_row != k {
            x.swap(k, pivot_row);
            let (a, b) = (piv[k], piv[pivot_row]);
            piv[k] = b;
            piv[pivot_row] = a;
            pinv[b] = k;
            pinv[a] = pivot_row;
        }
        let pivot = x[k];

        // 7. Store the U diagonal.
        upper.idx.push(k);
        upper.val.push(pivot);
        upper.ptr[k + 1] = upper.idx.len();

        // 8. Store L column k: pattern positions > k, back at their
        //    original rows, divided by the pivot.
        pattern.iter().filter(|&&p| p > k).for_each(|&p| {
            lower.idx.push(piv[p]);
            lower.val.push(x[p] / pivot);
        });
        lower.ptr[k + 1] = lower.idx.len();

        // 9. Zero the work vector over the pattern and the pivot position
        //    (the swap may have moved a value into position k).
        pattern.iter().for_each(|&p| x[p] = S::default());
        x[k] = S::default();
        Ok(())
    }
}

/// Depth-first search collecting the elimination pattern of column `k`.
///
/// Starts at permuted position `start`. A pattern position `p < k` acts as
/// an elimination column: every row of `L(:, p)` joins the pattern (mapped
/// through `pinv`). Positions `>= k` do not spawn - no column at or below
/// `k` is reduced at this step. The mark array is timestamped with `k + 1`
/// so it never needs clearing between columns.
fn reach<S: Scalar>(
    k: usize,
    start: usize,
    pinv: &[usize],
    lower: &FactorData<S>,
    mark: &mut [usize],
    dfs_stack: &mut Vec<usize>,
    pattern: &mut Vec<usize>,
) {
    dfs_stack.clear();
    dfs_stack.push(start);
    while let Some(p) = dfs_stack.pop() {
        if mark[p] == k + 1 {
            continue;
        }
        mark[p] = k + 1;
        pattern.push(p);
        if p < k {
            (lower.ptr[p]..lower.ptr[p + 1]).for_each(|t| {
                dfs_stack.push(pinv[lower.idx[t]]);
            });
        }
    }
}

/// Solve `L·y = b` (forward substitution, unit diagonal).
///
/// `L` is stored in CSC with **original** row indices; `pinv` (the final
/// row permutation) maps them to permuted positions at use time.
pub fn lsolve<S: Scalar>(lower: &FactorData<S>, pinv: &[usize], b: &[S], x: &mut [S]) {
    let n = b.len();
    x.copy_from_slice(b);
    (0..n).for_each(|col| {
        let xc = x[col];
        if xc == S::default() {
            return;
        }
        (lower.ptr[col]..lower.ptr[col + 1]).for_each(|j| {
            let row = pinv[lower.idx[j]];
            x[row] = x[row] - lower.val[j] * xc;
        });
    });
}

/// Solve `U·x = y` (backward substitution).
///
/// `U` is stored in CSC with entries at row <= col (upper triangular) in
/// final permuted positions.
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
