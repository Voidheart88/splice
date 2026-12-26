//! Supernodal symbolic analysis.
//!
//! After the BTF and the per-block ordering, this performs a structural
//! elimination on the permuted pattern (the exact nonzero pattern of `L` and
//! `U`), computes the elimination tree, and builds the fundamental supernode
//! partition with the exact row pattern of every dense panel - everything the
//! numeric kernel needs to size its workspace.

use super::btf::Btf;

/// BTF blocks up to this size are factored as one dense panel.
const DENSE_BLOCK_THRESHOLD: usize = 4;

/// One fundamental supernode: a dense column panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Supernode {
    /// Column range `[start, end)`.
    pub columns: (usize, usize),
    /// Sorted row indices of the panel (the U rows are above `start`, the L
    /// rows from `start` down).
    pub rows: Vec<usize>,
}

impl Supernode {
    /// Panel width (number of columns).
    #[must_use]
    pub const fn width(&self) -> usize {
        self.columns.1 - self.columns.0
    }

    /// Stored entries of the panel (dense trapezoid).
    #[must_use]
    pub const fn entries(&self) -> usize {
        self.width() * self.rows.len()
    }
}

/// Symbolic factorization of the permuted matrix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbolic {
    /// Final column permutation: `col_perm[new] = old`.
    pub col_perm: Vec<usize>,
    /// Final row permutation: `row_perm[new] = old`.
    pub row_perm: Vec<usize>,
    /// Elimination tree of `A^T A`; roots are `usize::MAX`.
    pub parent: Vec<usize>,
    /// Nonzeros of every column of `L`, including the diagonal.
    pub column_counts: Vec<usize>,
    /// Fundamental supernodes in elimination order.
    pub supernodes: Vec<Supernode>,
}

impl Symbolic {
    /// Number of stored entries in `L` and `U`.
    #[must_use]
    pub fn nnz(&self) -> usize {
        self.supernodes.iter().map(Supernode::entries).sum()
    }
}

/// Symbolic analysis of the pattern after BTF and per-block ordering.
#[must_use]
pub fn analyze(n: usize, columns: &[Vec<usize>], btf: &Btf, orderings: &[Vec<usize>]) -> Symbolic {
    // Final permutation: each block's ordering applied to its slice.
    let mut col_perm = Vec::with_capacity(n);
    let mut row_perm = Vec::with_capacity(n);
    btf.blocks
        .iter()
        .zip(orderings)
        .for_each(|(&(start, _), order)| {
            order.iter().for_each(|&local| {
                col_perm.push(btf.col_perm[start + local]);
                row_perm.push(btf.row_perm[start + local]);
            });
        });

    let mut col_pos = vec![0; n];
    col_perm
        .iter()
        .enumerate()
        .for_each(|(new, &old)| col_pos[old] = new);
    let mut row_pos = vec![0; n];
    row_perm
        .iter()
        .enumerate()
        .for_each(|(new, &old)| row_pos[old] = new);

    // Permuted pattern, sorted per column.
    let mut permuted: Vec<Vec<usize>> = vec![Vec::new(); n];
    columns.iter().enumerate().for_each(|(col, rows)| {
        rows.iter()
            .for_each(|&row| permuted[col_pos[col]].push(row_pos[row]));
    });
    permuted.iter_mut().for_each(|rows| {
        rows.sort_unstable();
        rows.dedup();
    });

    let parent = column_etree(n, &permuted);
    let (lower, upper) = elimination_patterns(n, &permuted);
    let column_counts: Vec<usize> = lower.iter().map(|rows| rows.len() + 1).collect();

    // Fundamental supernodes: merge k and k+1 when the L pattern of k is
    // exactly the one of k+1 plus the first row k+1. Tiny BTF blocks are
    // always one dense panel (their dense LU is cheapest as a block).
    let mut block_end = vec![n; n];
    btf.blocks.iter().for_each(|&(start, end)| {
        block_end[start..end]
            .iter_mut()
            .for_each(|value| *value = end)
    });
    let mut supernodes = Vec::new();
    let mut start = 0;
    while start < n {
        let mut end = start + 1;
        while end < n
            && end < block_end[start]
            && (block_end[start] - start > DENSE_BLOCK_THRESHOLD
                && is_dense_pair(&lower[end - 1], &lower[end], end - 1))
        {
            end += 1;
        }
        if block_end[start] - start <= DENSE_BLOCK_THRESHOLD {
            end = block_end[start];
        }
        // Row pattern of the panel: the exact L and U patterns of its
        // columns plus the panel's own columns.
        let mut rows = Vec::new();
        (start..end).for_each(|col| {
            rows.extend_from_slice(&lower[col]);
            rows.extend_from_slice(&upper[col]);
            rows.push(col);
        });
        rows.sort_unstable();
        rows.dedup();
        supernodes.push(Supernode {
            columns: (start, end),
            rows,
        });
        start = end;
    }

    Symbolic {
        col_perm,
        row_perm,
        parent,
        column_counts,
        supernodes,
    }
}

/// True when column `k+1` continues the dense panel of column `k`: the L
/// pattern of `k` is `k+1` followed by the pattern of `k+1`.
fn is_dense_pair(lower_k: &[usize], lower_next: &[usize], k: usize) -> bool {
    lower_k.first() == Some(&(k + 1))
        && lower_k.len() == lower_next.len() + 1
        && lower_k[1..] == *lower_next
}

/// Exact nonzero patterns of `L` and `U` by structural elimination.
///
/// Column by column: the entries above the diagonal are the U row, the ones
/// below become the L column and their rows are turned into a clique in the
/// trailing submatrix (the fill of Gaussian elimination).
fn elimination_patterns(n: usize, permuted: &[Vec<usize>]) -> (Vec<Vec<usize>>, Vec<Vec<usize>>) {
    let mut active: Vec<Vec<usize>> = permuted.to_vec();
    let mut lower: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut upper: Vec<Vec<usize>> = vec![Vec::new(); n];

    (0..n).for_each(|k| {
        let column = std::mem::take(&mut active[k]);
        let below: Vec<usize> = column.iter().copied().filter(|&row| row > k).collect();
        upper[k] = column.iter().copied().filter(|&row| row < k).collect();

        below.iter().for_each(|&row| {
            let target = &mut active[row];
            below
                .iter()
                .filter(|&&other| other != row)
                .for_each(|&other| insert_sorted(target, other));
        });
        lower[k] = below;
    });

    (lower, upper)
}

/// Inserts `node` into a sorted list unless it is already there.
fn insert_sorted(list: &mut Vec<usize>, node: usize) {
    if let Err(position) = list.binary_search(&node) {
        list.insert(position, node);
    }
}

/// Elimination tree of `A^T A`.
///
/// `parent[k]` is the smallest column above `k` sharing a row with it - the
/// direct definition, computed by walking the rows of `A` once.
fn column_etree(n: usize, columns: &[Vec<usize>]) -> Vec<usize> {
    // Columns of every row (the structure of A^T).
    let mut row_columns = vec![Vec::new(); n];
    columns.iter().enumerate().for_each(|(col, rows)| {
        rows.iter().for_each(|&row| row_columns[row].push(col));
    });

    (0..n)
        .map(|k| {
            row_columns[k]
                .iter()
                .flat_map(|&col| columns[col].iter())
                .copied()
                .filter(|&row| row > k)
                .min()
                .unwrap_or(usize::MAX)
        })
        .collect()
}

#[cfg(test)]
mod tests;
