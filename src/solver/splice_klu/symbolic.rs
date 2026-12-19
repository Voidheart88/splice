//! Supernodal symbolic analysis.
//!
//! After the BTF and the per-block ordering, this computes the elimination
//! tree of `A^T A`, the column counts of `L`, and the fundamental supernode
//! partition with the exact row pattern of every dense panel - everything the
//! numeric kernel needs to size its workspace.

use super::btf::Btf;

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
    permuted.iter_mut().for_each(|rows| rows.sort_unstable());

    let parent = column_etree(n, &permuted);

    // Column counts of L: the reach of each column in the etree.
    let mut mark = vec![usize::MAX; n];
    let column_counts: Vec<usize> = (0..n)
        .map(|k| l_reach(k, &parent, &permuted, &mut mark).len())
        .collect();

    // Fundamental supernodes: merge k and k+1 when the etree links them and
    // the column counts nest exactly.
    let mut supernodes = Vec::new();
    let mut start = 0;
    while start < n {
        let mut end = start + 1;
        while end < n
            && parent[end - 1] == end
            && column_counts[end - 1] == column_counts[end] + 1
        {
            end += 1;
        }
        // Row pattern of the panel: the L reach and the full A pattern of
        // every column (the U rows above the panel included), plus the panel's
        // own columns.
        let mut rows = Vec::new();
        (start..end).for_each(|col| {
            rows.extend(l_reach(col, &parent, &permuted, &mut mark));
            rows.extend_from_slice(&permuted[col]);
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

/// Rows of `L` in column `k`: `k` plus the etree path of every row below the
/// diagonal, sorted.
fn l_reach(k: usize, parent: &[usize], columns: &[Vec<usize>], mark: &mut [usize]) -> Vec<usize> {
    mark[k] = k;
    let mut rows = vec![k];
    columns[k]
        .iter()
        .copied()
        .filter(|&row| row > k)
        .for_each(|row| {
            let mut r = row;
            while r != usize::MAX && mark[r] != k {
                mark[r] = k;
                rows.push(r);
                r = parent[r];
            }
        });
    rows.sort_unstable();
    rows
}
