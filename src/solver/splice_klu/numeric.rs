//! Supernodal numeric factorization.
//!
//! Left-looking panels: the matrix column block is scattered into a dense
//! panel, the updates of every earlier panel are subtracted, then the
//! diagonal block is LU-factored with threshold partial pivoting and the
//! panel is stored.
//!
//! The update of one panel by another is a unit-lower-triangular solve
//! (BLAS-2) followed by a dense matrix product (BLAS-3); both are scalar
//! loops here. All buffers are reused across supernodes.

use super::symbolic::Symbolic;
use crate::spot::Numeric;

/// Numeric LU factorization in supernodal form.
#[derive(Debug, Clone, PartialEq)]
pub struct NumericLu {
    /// Dense panel values, row-major (`width * rows` each), aligned with the
    /// symbolic supernodes.
    pub panels: Vec<Vec<Numeric>>,
    /// Row permutation of the pivoting: row `i` of the factored matrix is
    /// row `pinv[i]` of the permuted matrix.
    pub pinv: Vec<usize>,
    /// Pivot row (panel-local) of every column, for refactorization replay.
    pub pivots: Vec<Vec<usize>>,
}

/// Reusable buffers of the numeric factorization.
#[derive(Debug, Default)]
struct Workspace {
    /// Dense panel being processed (`rows * width`, row-major).
    panel: Vec<Numeric>,
    /// Row -> local position in the current panel (guarded by the row value).
    position: Vec<usize>,
    /// Row -> local position in the updating panel.
    position_k: Vec<usize>,
    /// Solved U block of an updating panel (`columns_k * width`).
    u_block: Vec<Numeric>,
}

/// Numeric factorization of the permuted matrix.
///
/// `columns[c]` holds `(row, value)` entries of permuted column `c`, sorted by
/// row. Returns `None` when a pivot is exactly zero (structurally or
/// numerically singular).
#[must_use]
pub fn factorize(
    symbolic: &Symbolic,
    columns: &[Vec<(usize, Numeric)>],
    tau: Numeric,
) -> Option<NumericLu> {
    let n = symbolic.parent.len();
    let mut workspace = Workspace {
        position: vec![usize::MAX; n],
        position_k: vec![usize::MAX; n],
        ..Workspace::default()
    };
    let mut panels: Vec<Vec<Numeric>> = Vec::with_capacity(symbolic.supernodes.len());
    let mut pinv: Vec<usize> = (0..n).collect();
    let mut pivots: Vec<Vec<usize>> = Vec::with_capacity(symbolic.supernodes.len());

    let mut singular = false;
    symbolic
        .supernodes
        .iter()
        .enumerate()
        .for_each(|(j, sn)| {
            let (start, end) = sn.columns;
            let width = end - start;
            let rows = &sn.rows;
            let m = rows.len();
            rows.iter()
                .enumerate()
                .for_each(|(i, &row)| workspace.position[row] = i);

            // Scatter the matrix column block.
            workspace.panel.clear();
            workspace.panel.resize(m * width, Numeric::default());
            scatter_block(
                &mut workspace.panel,
                width,
                &workspace.position,
                columns,
                (start, end),
            );

            // Updates of every earlier panel, in increasing order (the
            // order guarantees the triangular solve sees finished columns).
            (0..j).for_each(|k| {
                apply_update(symbolic, &panels, k, j, &mut workspace, width);
            });

            // Diagonal block LU with threshold partial pivoting.
            let diagonal = diagonal_positions(rows, start, end);
            let panel_pivots =
                pivot_and_eliminate(&mut workspace.panel, width, &diagonal, &mut pinv, tau);
            if panel_pivots.is_empty() && width > 0 {
                singular = true;
            }
            pivots.push(panel_pivots);
            panels.push(workspace.panel.clone());
        });

    if singular {
        return None;
    }
    Some(NumericLu {
        panels,
        pinv,
        pivots,
    })
}

/// Adds the matrix column block `[start, end)` into the dense panel.
fn scatter_block(
    panel: &mut [Numeric],
    width: usize,
    position: &[usize],
    columns: &[Vec<(usize, Numeric)>],
    range: (usize, usize),
) {
    (range.0..range.1).for_each(|col| {
        columns[col].iter().for_each(|&(row, value)| {
            panel[position[row] * width + (col - range.0)] += value;
        });
    });
}

/// Positions of the diagonal columns `[start, end)` within the sorted rows.
fn diagonal_positions(rows: &[usize], start: usize, end: usize) -> Vec<usize> {
    (start..end)
        .map(|col| rows.partition_point(|&row| row < col))
        .collect()
}

/// Subtracts the update of panel `k` from the current panel `j`.
///
/// Unit-lower solve of `k`'s diagonal block against the panel rows, then the
/// dense product `L_k * U` spread over the intersection of the row patterns.
fn apply_update(
    symbolic: &Symbolic,
    panels: &[Vec<Numeric>],
    k: usize,
    j: usize,
    workspace: &mut Workspace,
    width: usize,
) {
    let sn_k = &symbolic.supernodes[k];
    let (k_start, k_end) = sn_k.columns;
    let rows_k = &sn_k.rows;
    let width_k = k_end - k_start;
    let panel_k = &panels[k];
    let rows_j = &symbolic.supernodes[j].rows;

    rows_k
        .iter()
        .enumerate()
        .for_each(|(i, &row)| workspace.position_k[row] = i);

    // The rows of k that also belong to j (local positions in both).
    let intersection: Vec<(usize, usize)> = rows_k
        .iter()
        .enumerate()
        .filter_map(|(i_k, &row)| {
            let i_j = workspace.position[row];
            (i_j < rows_j.len() && rows_j[i_j] == row).then_some((i_k, i_j))
        })
        .collect();
    if intersection.is_empty() {
        return;
    }

    // Unit-lower solve: U = L_kk^-1 * X_k.
    workspace.u_block.clear();
    workspace.u_block.resize(width_k * width, Numeric::default());
    (0..width_k).for_each(|column| {
        (0..width).for_each(|jj| {
            let row = k_start + column;
            let i_j = workspace.position[row];
            let mut value = if i_j < rows_j.len() && rows_j[i_j] == row {
                workspace.panel[i_j * width + jj]
            } else {
                Numeric::default()
            };
            (0..column).for_each(|d| {
                let l_entry = panel_k[workspace.position_k[row] * width_k + d];
                value = l_entry.mul_add(-workspace.u_block[d * width + jj], value);
            });
            workspace.u_block[column * width + jj] = value;
        });
    });

    // Dense product: X -= L_k * U over the shared rows.
    intersection.iter().for_each(|&(i_k, i_j)| {
        (0..width).for_each(|jj| {
            let update = (0..width_k).fold(Numeric::default(), |sum, kk| {
                panel_k[i_k * width_k + kk].mul_add(workspace.u_block[kk * width + jj], sum)
            });
            workspace.panel[i_j * width + jj] -= update;
        });
    });
}

/// Magnitude of one panel entry.
const fn magnitude(panel: &[Numeric], width: usize, row: usize, col: usize) -> Numeric {
    panel[row * width + col].abs()
}

/// LU-factors the diagonal block of the panel with threshold partial
/// pivoting, recording the chosen pivot row per column.
fn pivot_and_eliminate(
    panel: &mut [Numeric],
    width: usize,
    diagonal: &[usize],
    pinv: &mut [usize],
    tau: Numeric,
) -> Vec<usize> {
    let mut chosen = Vec::with_capacity(width);
    let mut k = 0;
    while k < width {
        if !factor_column(panel, width, diagonal[k], k, pinv, tau, &mut chosen) {
            return Vec::new();
        }
        k += 1;
    }
    chosen
}

/// Pivots and eliminates one column of the panel; `false` on a zero pivot.
fn factor_column(
    panel: &mut [Numeric],
    width: usize,
    start: usize,
    k: usize,
    pinv: &mut [usize],
    tau: Numeric,
    chosen: &mut Vec<usize>,
) -> bool {
    let m = panel.len() / width.max(1);
    let best = (start..m)
        .max_by(|&a, &b| {
            magnitude(panel, width, a, k).total_cmp(&magnitude(panel, width, b, k))
        })
        .unwrap_or(start);
    // Threshold pivoting: keep the diagonal when it is large enough.
    if magnitude(panel, width, start, k) < tau * magnitude(panel, width, best, k) {
        swap_rows(panel, width, start, best);
        pinv.swap(start, best);
    }
    chosen.push(best);

    let pivot = panel[start * width + k];
    if pivot == Numeric::default() {
        return false;
    }
    (start + 1..m).for_each(|row| {
        let factor = panel[row * width + k] / pivot;
        panel[row * width + k] = factor;
        (k + 1..width).for_each(|col| {
            panel[row * width + col] =
                factor.mul_add(-panel[start * width + col], panel[row * width + col]);
        });
    });
    true
}

/// Swaps two rows of the dense panel.
fn swap_rows(panel: &mut [Numeric], width: usize, a: usize, b: usize) {
    if a == b {
        return;
    }
    (0..width).for_each(|col| panel.swap(a * width + col, b * width + col));
}

impl NumericLu {
    /// Solves `A x = b` in place: `b` becomes the solution.
    ///
    /// Applies the row permutation, the supernodal forward substitution
    /// (unit `L`) and the backward substitution (`U`).
    pub fn solve(&self, symbolic: &Symbolic, b: &mut [Numeric]) {
        // Row permutation: b[i] = b[pinv[i]].
        let permuted: Vec<Numeric> = self.pinv.iter().map(|&row| b[row]).collect();
        b.copy_from_slice(&permuted);
        forward_substitution(symbolic, &self.panels, b);
        backward_substitution(symbolic, &self.panels, b);
    }
}

/// Forward substitution with the unit lower factor.
fn forward_substitution(symbolic: &Symbolic, panels: &[Vec<Numeric>], b: &mut [Numeric]) {
    symbolic
        .supernodes
        .iter()
        .zip(panels)
        .for_each(|(sn, panel)| {
            let (start, end) = sn.columns;
            let rows = &sn.rows;
            let width = end - start;
            (0..width).for_each(|k| {
                let value = b[start + k];
                let pivot = rows.partition_point(|&row| row < start + k);
                apply_l_column(panel, b, width, rows, pivot, k, value);
            });
        });
}

/// Applies one column of `L` below its pivot to the right-hand side.
fn apply_l_column(
    panel: &[Numeric],
    b: &mut [Numeric],
    width: usize,
    rows: &[usize],
    pivot: usize,
    k: usize,
    value: Numeric,
) {
    (pivot + 1..rows.len()).for_each(|i| {
        b[rows[i]] = panel[i * width + k].mul_add(-value, b[rows[i]]);
    });
}

/// Solves the dense upper-triangular diagonal block in place.
fn solve_upper_block(
    panel: &[Numeric],
    width: usize,
    diagonal: &[usize],
    b: &mut [Numeric],
    start: usize,
) {
    (0..width).rev().for_each(|k| {
        let value = b[start + k] / panel[diagonal[k] * width + k];
        b[start + k] = value;
        (0..k).for_each(|d| {
            b[start + d] = panel[diagonal[d] * width + k].mul_add(-value, b[start + d]);
        });
    });
}

/// Dot product of one panel row with the solved columns.
fn row_dot(panel: &[Numeric], width: usize, row: usize, b: &[Numeric], start: usize) -> Numeric {
    (0..width).fold(Numeric::default(), |sum, k| {
        panel[row * width + k].mul_add(b[start + k], sum)
    })
}

/// Backward substitution with the upper factor.
fn backward_substitution(symbolic: &Symbolic, panels: &[Vec<Numeric>], b: &mut [Numeric]) {
    symbolic
        .supernodes
        .iter()
        .zip(panels)
        .rev()
        .for_each(|(sn, panel)| {
            let (start, end) = sn.columns;
            let rows = &sn.rows;
            let width = end - start;
            if width == 0 {
                return;
            }
            let diagonal = diagonal_positions(rows, start, end);

            solve_upper_block(panel, width, &diagonal, b, start);

            // Propagate to the U rows above the block - they belong to
            // earlier panels, solved later, so the update is deferred.
            (0..diagonal[0]).for_each(|i| {
                b[rows[i]] -= row_dot(panel, width, i, b, start);
            });
        });
}
