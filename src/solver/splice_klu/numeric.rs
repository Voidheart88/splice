//! Supernodal numeric factorization.
//!
//! Left-looking panels: the matrix column block is scattered into a dense
//! panel, the updates of every earlier panel are subtracted, then the
//! diagonal block is LU-factored with threshold partial pivoting and the
//! panel is stored.
//!
//! The panel update is a unit-lower-triangular solve (BLAS-2) followed by a
//! dense matrix product (BLAS-3); both are scalar loops here. All buffers are
//! reused across supernodes. The scalar is generic ([`Scalar`]), so the same
//! kernel factors the real system and the complex (AC) one.

use super::symbolic::Symbolic;

/// Scalar of the numeric kernel: a field with a magnitude for pivoting.
pub trait Scalar:
    Copy
    + Default
    + PartialEq
    + std::ops::Add<Output = Self>
    + std::ops::Sub<Output = Self>
    + std::ops::Mul<Output = Self>
    + std::ops::Div<Output = Self>
{
    /// Magnitude used by the pivot search.
    fn magnitude(self) -> f64;
}

impl Scalar for crate::spot::Numeric {
    fn magnitude(self) -> f64 {
        self.abs()
    }
}

impl Scalar for crate::spot::ComplexNumeric {
    fn magnitude(self) -> f64 {
        self.norm()
    }
}

/// Numeric LU factorization in supernodal form.
#[derive(Debug, Clone)]
pub struct NumericLu<T> {
    /// Dense panel values, row-major (`width * rows` each), aligned with the
    /// symbolic supernodes.
    pub panels: Vec<Vec<T>>,
    /// Row permutation of the pivoting: row `i` of the factored matrix is
    /// row `pinv[i]` of the permuted matrix.
    pub pinv: Vec<usize>,
    /// Pivot row (panel-local) of every column, for refactorization replay.
    pub pivots: Vec<Vec<usize>>,
}

/// Reusable buffers of the numeric factorization.
#[derive(Debug, Default)]
struct Workspace<T> {
    /// Dense panel being processed (`rows * width`, row-major).
    panel: Vec<T>,
    /// Row -> local position in the current panel (guarded by the row value).
    position: Vec<usize>,
    /// Row -> local position in the updating panel.
    position_k: Vec<usize>,
    /// Solved U block of an updating panel (`columns_k * width`).
    u_block: Vec<T>,
}

/// Numeric factorization of the permuted matrix.
///
/// `columns[c]` holds `(row, value)` entries of permuted column `c`, sorted by
/// row. Returns `None` when a pivot is exactly zero (structurally or
/// numerically singular).
#[must_use]
pub fn factorize<T: Scalar>(
    symbolic: &Symbolic,
    columns: &[Vec<(usize, T)>],
    tau: f64,
) -> Option<NumericLu<T>> {
    factor_with_pivots(symbolic, columns, tau, None)
}

/// Refactorization with a cached pivot sequence.
///
/// Replays the pivot choices of `previous` and falls back to the threshold
/// pivot search whenever a replayed pivot is smaller than
/// `tau * max|column|`.
#[must_use]
pub fn refactorize<T: Scalar>(
    symbolic: &Symbolic,
    columns: &[Vec<(usize, T)>],
    previous: &NumericLu<T>,
    tau: f64,
) -> Option<NumericLu<T>> {
    factor_with_pivots(symbolic, columns, tau, Some(&previous.pivots))
}

/// Shared factorization with an optional pivot replay.
fn factor_with_pivots<T: Scalar>(
    symbolic: &Symbolic,
    columns: &[Vec<(usize, T)>],
    tau: f64,
    replay: Option<&[Vec<usize>]>,
) -> Option<NumericLu<T>> {
    let n = symbolic.parent.len();
    let mut workspace: Workspace<T> = Workspace {
        position: vec![usize::MAX; n],
        position_k: vec![usize::MAX; n],
        ..Workspace::default()
    };
    let mut panels: Vec<Vec<T>> = Vec::with_capacity(symbolic.supernodes.len());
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
            workspace.panel.resize(m * width, T::default());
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
            let preferred = replay.and_then(|pivots| pivots.get(j)).map(Vec::as_slice);
            let panel_pivots = pivot_and_eliminate(
                &mut workspace.panel,
                width,
                &diagonal,
                &mut pinv,
                tau,
                preferred,
            );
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
fn scatter_block<T: Scalar>(
    panel: &mut [T],
    width: usize,
    position: &[usize],
    columns: &[Vec<(usize, T)>],
    range: (usize, usize),
) {
    (range.0..range.1).for_each(|col| {
        columns[col].iter().for_each(|&(row, value)| {
            panel[position[row] * width + (col - range.0)] =
                panel[position[row] * width + (col - range.0)] + value;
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
fn apply_update<T: Scalar>(
    symbolic: &Symbolic,
    panels: &[Vec<T>],
    k: usize,
    j: usize,
    workspace: &mut Workspace<T>,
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

    // The rows of k strictly below its factored block that also belong to j
    // (local positions in both). The diagonal block is already factored, so
    // it takes no trailing update.
    let intersection: Vec<(usize, usize)> = rows_k
        .iter()
        .enumerate()
        .filter_map(|(i_k, &row)| {
            if row < k_end {
                return None;
            }
            let i_j = workspace.position[row];
            (i_j < rows_j.len() && rows_j[i_j] == row).then_some((i_k, i_j))
        })
        .collect();
    if intersection.is_empty() {
        return;
    }

    // Unit-lower solve: U = L_kk^-1 * X_k.
    workspace.u_block.clear();
    workspace.u_block.resize(width_k * width, T::default());
    (0..width_k).for_each(|column| {
        (0..width).for_each(|jj| {
            let row = k_start + column;
            let i_j = workspace.position[row];
            let mut value = if i_j < rows_j.len() && rows_j[i_j] == row {
                workspace.panel[i_j * width + jj]
            } else {
                T::default()
            };
            (0..column).for_each(|d| {
                let l_entry = panel_k[workspace.position_k[row] * width_k + d];
                value = value - l_entry * workspace.u_block[d * width + jj];
            });
            workspace.u_block[column * width + jj] = value;
        });
    });

    // Dense product: X -= L_k * U over the shared rows.
    intersection.iter().for_each(|&(i_k, i_j)| {
        (0..width).for_each(|jj| {
            let update = (0..width_k).fold(T::default(), |sum, kk| {
                sum + panel_k[i_k * width_k + kk] * workspace.u_block[kk * width + jj]
            });
            workspace.panel[i_j * width + jj] = workspace.panel[i_j * width + jj] - update;
        });
    });
}

/// LU-factors the diagonal block of the panel with threshold partial
/// pivoting, recording the chosen pivot row per column.
fn pivot_and_eliminate<T: Scalar>(
    panel: &mut [T],
    width: usize,
    diagonal: &[usize],
    pinv: &mut [usize],
    tau: f64,
    preferred: Option<&[usize]>,
) -> Vec<usize> {
    let mut chosen = Vec::with_capacity(width);
    let mut k = 0;
    while k < width {
        let replayed = preferred.and_then(|pivots| pivots.get(k)).copied();
        match factor_column(panel, width, diagonal[k], k, pinv, tau, replayed) {
            Some(best) => chosen.push(best),
            None => return Vec::new(),
        }
        k += 1;
    }
    chosen
}

/// Pivots and eliminates one column of the panel; `false` on a zero pivot.
fn factor_column<T: Scalar>(
    panel: &mut [T],
    width: usize,
    start: usize,
    k: usize,
    pinv: &mut [usize],
    tau: f64,
    preferred: Option<usize>,
) -> Option<usize> {
    let m = panel.len() / width.max(1);
    let max_row = (start..m)
        .max_by(|&a, &b| {
            magnitude(panel, width, a, k).total_cmp(&magnitude(panel, width, b, k))
        })
        .unwrap_or(start);
    let max = magnitude(panel, width, max_row, k);
    // Replay a cached pivot when it is still stable, else take the maximum.
    let best = preferred.map_or(max_row, |row| {
        if row >= start && magnitude(panel, width, row, k) >= tau * max {
            row
        } else {
            max_row
        }
    });
    if best != start {
        swap_rows(panel, width, start, best);
        pinv.swap(start, best);
    }

    let pivot = panel[start * width + k];
    if pivot == T::default() {
        return None;
    }
    (start + 1..m).for_each(|row| {
        let factor = panel[row * width + k] / pivot;
        panel[row * width + k] = factor;
        (k + 1..width).for_each(|col| {
            panel[row * width + col] =
                panel[row * width + col] - factor * panel[start * width + col];
        });
    });
    Some(best)
}

/// Magnitude of one panel entry.
fn magnitude<T: Scalar>(panel: &[T], width: usize, row: usize, col: usize) -> f64 {
    panel[row * width + col].magnitude()
}

/// Swaps two rows of the dense panel.
fn swap_rows<T: Scalar>(panel: &mut [T], width: usize, a: usize, b: usize) {
    if a == b {
        return;
    }
    (0..width).for_each(|col| panel.swap(a * width + col, b * width + col));
}

impl<T: Scalar> NumericLu<T> {
    /// Solves `A x = b` in place: `b` becomes the solution.
    ///
    /// Applies the row permutation, the supernodal forward substitution
    /// (unit `L`) and the backward substitution (`U`).
    pub fn solve(&self, symbolic: &Symbolic, b: &mut [T]) {
        // Row permutation: b[i] = b[pinv[i]].
        let permuted: Vec<T> = self.pinv.iter().map(|&row| b[row]).collect();
        b.copy_from_slice(&permuted);
        forward_substitution(symbolic, &self.panels, b);
        backward_substitution(symbolic, &self.panels, b);
    }
}

/// Forward substitution with the unit lower factor.
fn forward_substitution<T: Scalar>(symbolic: &Symbolic, panels: &[Vec<T>], b: &mut [T]) {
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
fn apply_l_column<T: Scalar>(
    panel: &[T],
    b: &mut [T],
    width: usize,
    rows: &[usize],
    pivot: usize,
    k: usize,
    value: T,
) {
    (pivot + 1..rows.len()).for_each(|i| {
        b[rows[i]] = b[rows[i]] - panel[i * width + k] * value;
    });
}

/// Solves the dense upper-triangular diagonal block in place.
fn solve_upper_block<T: Scalar>(
    panel: &[T],
    width: usize,
    diagonal: &[usize],
    b: &mut [T],
    start: usize,
) {
    (0..width).rev().for_each(|k| {
        let value = b[start + k] / panel[diagonal[k] * width + k];
        b[start + k] = value;
        (0..k).for_each(|d| {
            b[start + d] = b[start + d] - panel[diagonal[d] * width + k] * value;
        });
    });
}

/// Dot product of one panel row with the solved columns.
fn row_dot<T: Scalar>(panel: &[T], width: usize, row: usize, b: &[T], start: usize) -> T {
    (0..width).fold(T::default(), |sum, k| {
        sum + panel[row * width + k] * b[start + k]
    })
}

/// Backward substitution with the upper factor.
fn backward_substitution<T: Scalar>(symbolic: &Symbolic, panels: &[Vec<T>], b: &mut [T]) {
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
                b[rows[i]] = b[rows[i]] - row_dot(panel, width, i, b, start);
            });
        });
}
