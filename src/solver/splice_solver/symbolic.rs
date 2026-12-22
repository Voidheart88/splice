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

use crate::spot::Numeric;

/// Symbolic analysis results.
///
/// All fields are computed once in `try_init` and reused across solves.
#[derive(Debug, Clone)]
pub struct SymbolicAnalysis {
    /// Column permutation: `q[k]` = original column index that becomes
    /// column `k` in the permuted matrix. AMD ordering minimizes fill.
    pub q: Vec<usize>,
    /// Elimination tree: `parent[i]` = next node in column `i`'s dependency
    /// chain. `-1` for roots.
    ///
    /// Test-only for now: the numeric kernel does not exploit it yet (see
    /// `docs/notes/sparse-lu-design.md`).
    #[cfg(test)]
    pub parent: Vec<isize>,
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

        // Step 2: Elimination tree of the permuted matrix (test-only: the
        // numeric kernel does not exploit it yet).
        #[cfg(test)]
        let parent = Self::elimination_tree(n, col_ptr, row_idx, &q);

        // Step 3: Column counts (bounds for L/U storage).
        let (lnz, unz) = Self::column_counts(n, col_ptr, row_idx, &q);

        Ok(Self {
            q,
            #[cfg(test)]
            parent,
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
    ///
    /// The minimum-degree node is tracked in a binary heap with lazy
    /// deletion (O(n log n) setup instead of an O(n^2) linear scan, which
    /// dominates the whole simulation beyond ~20k nodes): every degree
    /// update pushes a fresh entry, and stale entries (eliminated node or
    /// outdated degree) are skipped on pop.
    fn amd_ordering(n: usize, col_ptr: &[usize], row_idx: &[usize]) -> Vec<usize> {
        use std::cmp::Reverse;

        let mut adjacency = symmetric_adjacency(n, col_ptr, row_idx);
        let mut degree: Vec<usize> = adjacency.iter().map(Vec::len).collect();
        let mut eliminated = vec![false; n];
        let mut order = Vec::with_capacity(n);

        let mut heap = std::collections::BinaryHeap::with_capacity(n);
        (0..n).for_each(|node| heap.push(Reverse((degree[node], node))));

        while let Some(Reverse((deg, node))) = heap.pop() {
            // Skip stale entries: the node is gone or its degree changed.
            if eliminated[node] || degree[node] != deg {
                continue;
            }
            eliminated[node] = true;
            order.push(node);
            let updated = amd_fill_step(&mut adjacency, &mut degree, &eliminated, node);
            // Re-push the touched neighbors with their current degrees.
            updated.iter().for_each(|&i| {
                heap.push(Reverse((degree[i], i)));
            });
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
    ///
    /// Test-only: the numeric kernel does not use the etree yet.
    #[cfg(test)]
    fn elimination_tree(n: usize, col_ptr: &[usize], row_idx: &[usize], q: &[usize]) -> Vec<isize> {
        let mut parent = vec![-1isize; n];
        let mut ancestor = vec![-1isize; n];
        let qinv = inverse_permutation(q);

        q.iter().enumerate().for_each(|(k, &orig_col)| {
            // Column k of the permuted matrix = column orig_col of A.
            // Only the strictly upper triangular part (permuted row < k)
            // contributes to the tree.
            let rows = &row_idx[col_ptr[orig_col]..col_ptr[orig_col + 1]];
            rows.iter()
                .for_each(|&orig_row| link_entry(&mut parent, &mut ancestor, &qinv, orig_row, k));
        });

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
    ) -> (usize, usize) {
        let qinv = inverse_permutation(q);

        // Count entries per column of L (lower triangular part of A(:,q)).
        let lnz: usize = q
            .iter()
            .enumerate()
            .map(|(k, &orig_col)| lower_column_count(&qinv, row_idx, col_ptr, k, orig_col))
            .sum();

        // U bound: at most nnz(A) + fill (same order as L).
        let unz = lnz.max(col_ptr[n]);

        (lnz, unz)
    }
}

/// Count the lower-triangular entries of permuted column `k` plus a
/// conservative fill allowance (each entry can generate fill in its
/// ancestors; refined with the etree in a later phase).
fn lower_column_count(
    qinv: &[usize],
    row_idx: &[usize],
    col_ptr: &[usize],
    k: usize,
    orig_col: usize,
) -> usize {
    let count = row_idx[col_ptr[orig_col]..col_ptr[orig_col + 1]]
        .iter()
        .filter(|&&orig_row| qinv[orig_row] > k)
        .count();
    count + count.saturating_sub(1)
}

/// Link one upper-triangular entry's ancestor chain into column `k`.
///
/// Entries at or below the diagonal in permuted indices are skipped.
#[cfg(test)]
fn link_entry(
    parent: &mut [isize],
    ancestor: &mut [isize],
    qinv: &[usize],
    orig_row: usize,
    k: usize,
) {
    let perm_row = qinv[orig_row];
    if perm_row < k {
        link_ancestors(parent, ancestor, perm_row, k);
    }
}

/// Link all ancestors of `perm_row` up to (but excluding) `k` to `k`.
///
/// Path compression: every visited node's ancestor pointer is redirected
/// to `k`, so later walks terminate early. Unparented nodes get
/// `parent = k`.
#[cfg(test)]
fn link_ancestors(parent: &mut [isize], ancestor: &mut [isize], start: usize, k: usize) {
    let mut r = start;
    while r != usize::MAX && r < k {
        let next = usize::try_from(ancestor[r]).unwrap_or(usize::MAX);
        if ancestor[r] == -1 {
            parent[r] = k as isize;
        }
        ancestor[r] = k as isize;
        r = next;
    }
}

/// Build the inverse permutation: `qinv[original] = permuted position`.
fn inverse_permutation(q: &[usize]) -> Vec<usize> {
    let mut qinv = vec![0usize; q.len()];
    q.iter().enumerate().for_each(|(k, &orig)| qinv[orig] = k);
    qinv
}

/// One AMD fill step after eliminating `min_node`.
///
/// The active neighbors of the eliminated node become pairwise connected
/// (fill edges) and their degrees are refreshed. Sorted insertion keeps
/// the adjacency lists duplicate-free with O(log d) checks. Returns the
/// neighbors whose degrees changed (the caller re-queues them).
fn amd_fill_step(
    adjacency: &mut [Vec<usize>],
    degree: &mut [usize],
    eliminated: &[bool],
    min_node: usize,
) -> Vec<usize> {
    let neighbors: Vec<usize> = adjacency[min_node]
        .iter()
        .filter(|&&j| !eliminated[j])
        .copied()
        .collect();
    if neighbors.len() <= 1 {
        return neighbors;
    }

    // Create fill edges: neighbors become pairwise adjacent.
    neighbors.iter().enumerate().for_each(|(pos, &i)| {
        neighbors[pos + 1..].iter().for_each(|&j| {
            insert_sorted(&mut adjacency[i], j);
            insert_sorted(&mut adjacency[j], i);
        });
    });

    // Update degrees (count active neighbors only).
    neighbors.iter().for_each(|&i| {
        degree[i] = adjacency[i].iter().filter(|&&j| !eliminated[j]).count();
    });

    neighbors
}

/// Build symmetric adjacency lists from the CSC pattern.
///
/// Edge `(i, j)` appears if `A[i, j]` or `A[j, i]` is in the pattern.
/// Lists are sorted and deduplicated.
fn symmetric_adjacency(n: usize, col_ptr: &[usize], row_idx: &[usize]) -> Vec<Vec<usize>> {
    let mut adjacency: Vec<Vec<usize>> = vec![Vec::new(); n];
    (0..n).for_each(|col| {
        row_idx[col_ptr[col]..col_ptr[col + 1]]
            .iter()
            .for_each(|&row| add_symmetric_edge(&mut adjacency, row, col));
    });
    adjacency.iter_mut().for_each(|list| {
        list.sort_unstable();
        list.dedup();
    });
    adjacency
}

/// Add both directions of an undirected pattern edge, skipping self-loops.
fn add_symmetric_edge(adjacency: &mut [Vec<usize>], row: usize, col: usize) {
    if row != col {
        adjacency[col].push(row);
        adjacency[row].push(col);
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
pub struct FactorData<S> {
    /// Column pointers (n+1 entries).
    pub ptr: Vec<usize>,
    /// Row indices (up to capacity entries).
    pub idx: Vec<usize>,
    /// Numeric values (up to capacity entries).
    pub val: Vec<S>,
}

impl<S> FactorData<S> {
    /// Create empty factor with given capacity.
    pub fn with_capacity(n: usize, nnz: usize) -> Self {
        Self {
            ptr: vec![0; n + 1],
            idx: Vec::with_capacity(nnz),
            val: Vec::with_capacity(nnz),
        }
    }
}

/// Workspace for numeric factorization and solve.
///
/// All buffers are allocated once in `new`; the numeric phase reuses
/// them without allocating.
#[derive(Debug, Clone)]
pub struct NumericWorkspace {
    /// Permuted RHS / back-substitution buffer (n entries).
    pub x: Vec<Numeric>,
    /// Forward-substitution buffer (n entries).
    pub sol: Vec<Numeric>,
}

impl NumericWorkspace {
    /// Create workspace for `n` variables.
    pub fn new(n: usize) -> Self {
        Self {
            x: vec![0.0; n],
            sol: vec![0.0; n],
        }
    }
}

#[cfg(test)]
mod tests;
