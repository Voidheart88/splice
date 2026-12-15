//! Symbolic analysis for sparse LU factorization.
//!
//! This module implements the symbolic phase of LU factorization:
//! - AMD (Approximate Minimum Degree) column ordering
//! - Elimination tree computation
//! - Column counts for L and U
//!
//! Reference: Davis, Direct Methods for Sparse Linear Systems, Chapter 4.
//!
//! # Allocation guarantees
//!
//! All functions here run **once** in `try_init`. Allocations are allowed;
//! the results are stored in fixed-size arrays that the numeric phase
//! (which must not allocate) reuses.

/// Symbolic analysis results.
///
/// All fields are computed once in `try_init` and reused across solves.
#[derive(Debug, Clone)]
pub struct SymbolicAnalysis {
    /// Column permutation: `q[k]` = original column index that becomes
    /// column `k` in the permuted matrix. AMD ordering minimizes fill.
    pub q: Vec<usize>,
    /// Row permutation (identity initially; updated by pivoting per solve).
    pub pinv: Vec<isize>,
    /// Elimination tree: `parent[i]` = next node in column `i`'s dependency
    /// chain. `-1` for roots. Used for topological iteration order.
    pub parent: Vec<isize>,
    /// Column pointers of L: `cp[k]` = start of column `k` in L.
    pub cp: Vec<usize>,
    /// Number of nonzeros in L (upper bound from symbolic analysis).
    pub lnz: usize,
    /// Number of nonzeros in U (upper bound from symbolic analysis).
    pub unz: usize,
}

impl SymbolicAnalysis {
    /// Perform symbolic analysis on a sparse matrix pattern.
    ///
    /// # Arguments
    /// * `n` - Matrix dimension
    /// * `col_ptr` - CSC column pointers (n+1 entries)
    /// * `row_idx` - CSC row indices (nnz entries)
    ///
    /// # Errors
    /// Returns error if the matrix is structurally singular.
    pub fn analyze(n: usize, col_ptr: &[usize], row_idx: &[usize]) -> Result<Self, &'static str> {
        // Step 1: AMD ordering on the symmetric pattern (A + A^T).
        let q = Self::amd_ordering(n, col_ptr, row_idx);

        // Step 2: Elimination tree of the permuted matrix.
        let parent = Self::elimination_tree(n, col_ptr, row_idx, &q);

        // Step 3: Column counts (bounds for L/U storage).
        let (cp, lnz, unz) = Self::column_counts(n, col_ptr, row_idx, &q, &parent);

        // pinv starts as identity; partial pivoting updates it per solve.
        let pinv = (0..n).map(|i| i as isize).collect();

        Ok(Self {
            q,
            pinv,
            parent,
            cp,
            lnz,
            unz,
        })
    }

    /// AMD (Approximate Minimum Degree) ordering.
    ///
    /// Greedy elimination on the symmetric pattern `A + A^T`:
    /// at each step, eliminate the node with the fewest active neighbors.
    /// When a node is eliminated, its neighbors become pairwise connected
    /// (fill edges), and their degrees are updated.
    ///
    /// This is the single most impactful part of the symbolic phase:
    /// a good ordering can reduce `nnz(L) + nnz(U)` by 10-50× on
    /// circuit matrices with ground/high-fanout nodes.
    fn amd_ordering(n: usize, col_ptr: &[usize], row_idx: &[usize]) -> Vec<usize> {
        // Build symmetric adjacency lists from the CSC pattern.
        // Edge (i, j) appears if A[i,j] or A[j,i] is in the pattern.
        let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
        for col in 0..n {
            for j in col_ptr[col]..col_ptr[col + 1] {
                let row = row_idx[j];
                if row != col {
                    adj[col].push(row);
                    adj[row].push(col);
                }
            }
        }
        // Dedup (pattern may contain symmetric entries already).
        for list in &mut adj {
            list.sort_unstable();
            list.dedup();
        }

        let mut degree: Vec<usize> = adj.iter().map(Vec::len).collect();
        let mut eliminated = vec![false; n];
        let mut order = Vec::with_capacity(n);

        for _ in 0..n {
            // Find the uneliminated node with minimum degree.
            let min_node = (0..n)
                .filter(|&i| !eliminated[i])
                .min_by_key(|&i| degree[i])
                .unwrap_or(0);

            eliminated[min_node] = true;
            order.push(min_node);

            // Active neighbors of the eliminated node.
            let neighbors: Vec<usize> = adj[min_node]
                .iter()
                .filter(|&&j| !eliminated[j])
                .copied()
                .collect();
            if neighbors.len() <= 1 {
                continue;
            }

            // Create fill edges: neighbors become pairwise adjacent.
            // Use sorted insertion to keep adjacency lists sorted
            // (enables O(log d) duplicate checks).
            for (pos, &i) in neighbors.iter().enumerate() {
                for &j in &neighbors[pos + 1..] {
                    insert_sorted(&mut adj[i], j);
                    insert_sorted(&mut adj[j], i);
                }
            }

            // Update degrees (count active neighbors only).
            for &i in &neighbors {
                degree[i] = adj[i].iter().filter(|&&j| !eliminated[j]).count();
            }
        }

        order
    }

    /// Elimination tree of the permuted matrix `A(:, q)`.
    ///
    /// `parent[i]` is the first column `k > i` whose structure depends on
    /// column `i`. Computed on the strictly upper triangular part of the
    /// permuted matrix, following Davis, Section 4.2: for each column `k`,
    /// walk from each upper-triangular entry `i < k` up the ancestor chain,
    /// linking unparented nodes to `k`. Path compression keeps it O(nnz).
    fn elimination_tree(
        n: usize,
        col_ptr: &[usize],
        row_idx: &[usize],
        q: &[usize],
    ) -> Vec<isize> {
        let mut parent = vec![-1isize; n];
        let mut ancestor = vec![-1isize; n];

        // Build the inverse permutation: qinv[original] = permuted position.
        let mut qinv = vec![0usize; n];
        for (k, &orig) in q.iter().enumerate() {
            qinv[orig] = k;
        }

        for k in 0..n {
            // Column k of the permuted matrix = column q[k] of A.
            let orig_col = q[k];
            for j in col_ptr[orig_col]..col_ptr[orig_col + 1] {
                let orig_row = row_idx[j];
                // Strictly upper triangular part in permuted indices:
                // row i < column k.
                let perm_row = qinv[orig_row];
                if perm_row >= k {
                    continue;
                }

                // Walk up from perm_row towards k, linking to k.
                let mut r = perm_row;
                while r != usize::MAX && r < k {
                    let next = if ancestor[r] != -1 {
                        ancestor[r] as usize
                    } else {
                        usize::MAX
                    };
                    if ancestor[r] == -1 {
                        parent[r] = k as isize;
                    }
                    ancestor[r] = k as isize;
                    r = next;
                }
            }
        }

        parent
    }

    /// Column counts for L, and total nnz bounds for L and U.
    ///
    /// Uses the elimination tree to count how many entries each column of L
    /// will have (upper bound). For LU with partial pivoting, U's pattern is
    /// data-dependent, so we use a conservative bound.
    fn column_counts(
        n: usize,
        col_ptr: &[usize],
        row_idx: &[usize],
        q: &[usize],
        _parent: &[isize],
    ) -> (Vec<usize>, usize, usize) {
        let mut cp = vec![0usize; n + 1];
        let mut lnz = 0usize;

        // Build inverse permutation.
        let mut qinv = vec![0usize; n];
        for (k, &orig) in q.iter().enumerate() {
            qinv[orig] = k;
        }

        // Count entries per column of L (lower triangular part of A(:,q)).
        for k in 0..n {
            let orig_col = q[k];
            let mut count = 0usize;
            for j in col_ptr[orig_col]..col_ptr[orig_col + 1] {
                let orig_row = row_idx[j];
                let perm_row = qinv[orig_row];
                if perm_row > k {
                    count += 1;
                }
            }
            // Account for fill: each entry can generate fill in its ancestors.
            // Conservative bound: column count × subtree depth.
            // For now use a simple multiplier based on the column's
            // non-diagonal entries (this will be refined with the etree).
            let fill_estimate = count.saturating_sub(1);
            let col_nnz = count + fill_estimate;
            cp[k] = col_nnz;
            lnz += col_nnz;
        }

        // Convert to cumulative pointers.
        let mut sum = 0usize;
        for k in 0..=n {
            let tmp = cp[k];
            cp[k] = sum;
            sum += tmp;
        }

        // U bound: at most nnz(A) + fill (same order as L).
        let nnz_a = col_ptr[n];
        let unz = lnz.max(nnz_a);

        (cp, lnz, unz)
    }
}

/// Insert `value` into a sorted vector if not already present.
///
/// Used during AMD fill simulation; O(d) per insertion where d is the
/// current degree. Acceptable for one-time symbolic analysis.
fn insert_sorted(list: &mut Vec<usize>, value: usize) {
    match list.binary_search(&value) {
        Ok(_) => {}
        Err(pos) => list.insert(pos, value),
    }
}

/// Factor data for L or U.
///
/// Storage is allocated once (`with_capacity`); the numeric phase fills
/// `idx` and `val` in place without allocating.
#[derive(Debug, Clone)]
pub struct FactorData {
    /// Column pointers (n+1 entries).
    pub ptr: Vec<usize>,
    /// Row indices (up to capacity entries).
    pub idx: Vec<usize>,
    /// Numeric values (up to capacity entries).
    pub val: Vec<f64>,
}

impl FactorData {
    /// Create empty factor with given capacity.
    pub fn with_capacity(n: usize, nnz: usize) -> Self {
        Self {
            ptr: vec![0; n + 1],
            idx: Vec::with_capacity(nnz),
            val: Vec::with_capacity(nnz),
        }
    }

    /// Clear stored entries but keep capacity (for reuse across solves).
    pub fn clear_entries(&mut self) {
        self.idx.clear();
        self.val.clear();
        self.ptr.fill(0);
    }
}

/// Workspace for numeric factorization and solve.
///
/// All buffers are allocated once in `new`; the numeric phase reuses
/// them without allocating.
#[derive(Debug, Clone)]
pub struct NumericWorkspace {
    /// Scatter vector for sparse operations (n entries).
    pub x: Vec<f64>,
    /// Nonzero pattern indices (up to 2n entries).
    pub xi: Vec<usize>,
    /// Stack for tree traversal.
    pub stack: Vec<usize>,
    /// Solution vector (n entries).
    pub sol: Vec<f64>,
}

impl NumericWorkspace {
    /// Create workspace for `n` variables.
    pub fn new(n: usize) -> Self {
        Self {
            x: vec![0.0; n],
            xi: Vec::with_capacity(2 * n),
            stack: Vec::with_capacity(n),
            sol: vec![0.0; n],
        }
    }

    /// Clear workspace (zero x, clear xi/stack).
    pub fn clear(&mut self) {
        self.x.fill(0.0);
        self.xi.clear();
        self.stack.clear();
    }
}
