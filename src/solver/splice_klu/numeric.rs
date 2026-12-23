//! Supernodal numeric factorization.
//!
//! Left-looking panels: the matrix column block is scattered into a dense
//! panel, the updates of every earlier panel are subtracted, then the
//! diagonal block is LU-factored with threshold partial pivoting and the
//! panel is stored.
//!
//! The panel update is a unit-lower-triangular solve (BLAS-2) followed by a
//! dense matrix product (BLAS-3); both are scalar loops here. Every buffer is
//! owned by the caller and reused, so a warm solve performs no allocation.
//! The scalar is generic ([`Scalar`]), so the same kernel factors the real
//! system and the complex (AC) one.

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
    /// Dense panel values in one array, row-major per supernode.
    pub values: Vec<T>,
    /// Start offset of every supernode in `values` (plus the end).
    pub offsets: Vec<usize>,
    /// Row permutation of the pivoting: row `i` of the factored matrix is
    /// row `pinv[i]` of the permuted matrix.
    pub pinv: Vec<usize>,
    /// Pivot row (panel-local) of every column, for refactorization replay.
    pub pivots: Vec<Vec<usize>>,
}

impl<T: Scalar> NumericLu<T> {
    /// Panel storage preallocated for a symbolic analysis.
    #[must_use]
    pub fn with_capacity(symbolic: &Symbolic) -> Self {
        Self {
            values: Vec::with_capacity(symbolic.nnz()),
            offsets: Vec::with_capacity(symbolic.supernodes.len() + 1),
            pinv: Vec::with_capacity(symbolic.parent.len()),
            pivots: symbolic
                .supernodes
                .iter()
                .map(|sn| Vec::with_capacity(sn.width()))
                .collect(),
        }
    }

    /// Solves `A x = b` in place: `b` becomes the solution.
    ///
    /// Applies the row permutation, the supernodal forward substitution
    /// (unit `L`) and the backward substitution (`U`).
    pub fn solve(&self, symbolic: &Symbolic, b: &mut [T], workspace: &mut Workspace<T>) {
        // Row permutation: b[i] = b[pinv[i]] through the reusable buffer.
        workspace.permuted.clear();
        workspace
            .permuted
            .extend(self.pinv.iter().map(|&row| b[row]));
        b.copy_from_slice(&workspace.permuted);
        forward_substitution(symbolic, &self.values, &self.offsets, b);
        backward_substitution(symbolic, &self.values, &self.offsets, b);
    }
}

/// Reusable buffers of the numeric factorization and solve.
#[derive(Debug, Default)]
pub struct Workspace<T> {
    /// Dense panel being processed (`rows * width`, row-major).
    panel: Vec<T>,
    /// Row -> local position in the current panel (guarded by the row value).
    position: Vec<usize>,
    /// Row -> local position in the updating panel.
    position_k: Vec<usize>,
    /// Solved U block of an updating panel (`columns_k * width`).
    u_block: Vec<T>,
    /// Shared rows of the updating and current panel.
    intersection: Vec<(usize, usize)>,
    /// Row-permuted right-hand side during a solve.
    permuted: Vec<T>,
    /// Diagonal positions of the panel being factored.
    diagonal: Vec<usize>,
    /// Pivot rows chosen for the panel being factored.
    chosen: Vec<usize>,
    /// Panels containing each row, in processing order.
    row_panels: Vec<Vec<usize>>,
    /// Panel marker for the update de-duplication.
    mark: Vec<usize>,
    /// Panels updating the current one.
    updates: Vec<usize>,
    /// Global-row work array of the chain kernel.
    chain: Vec<T>,
}

impl<T> Workspace<T> {
    /// Buffers for `n` unknowns.
    #[must_use]
    pub fn new(n: usize) -> Self
    where
        T: Default,
    {
        Self {
            panel: Vec::new(),
            position: vec![usize::MAX; n],
            position_k: vec![usize::MAX; n],
            u_block: Vec::new(),
            intersection: Vec::new(),
            permuted: Vec::new(),
            diagonal: Vec::new(),
            chosen: Vec::new(),
            row_panels: vec![Vec::new(); n],
            mark: vec![usize::MAX; n],
            updates: Vec::new(),
            chain: std::iter::repeat_with(T::default).take(n).collect(),
        }
    }

    /// Reorders `values` by `perm` in place through the internal buffer.
    pub fn permute(&mut self, values: &mut [T], perm: &[usize])
    where
        T: Copy,
    {
        self.permuted.clear();
        self.permuted.extend(perm.iter().map(|&index| values[index]));
        values.copy_from_slice(&self.permuted);
    }

    /// Appends the panels containing `row` to the update list (each once).
    fn collect_updates(&mut self, row: usize, panel: usize) {
        let mut index = 0;
        while index < self.row_panels[row].len() {
            let k = self.row_panels[row][index];
            index += 1;
            if self.mark[k] == panel {
                continue;
            }
            self.mark[k] = panel;
            self.updates.push(k);
        }
    }
}

/// Numeric factorization of the permuted matrix into `out`.
///
/// `columns[c]` holds `(row, value)` entries of permuted column `c`, sorted by
/// row. The cached pivot sequence of `out` is replayed when present. Every
/// buffer of `out` and `workspace` is reused. Returns `false` when a pivot is
/// exactly zero (structurally or numerically singular).
pub fn factorize_into<T: Scalar>(
    symbolic: &Symbolic,
    columns: &[Vec<(usize, T)>],
    tau: f64,
    out: &mut NumericLu<T>,
    workspace: &mut Workspace<T>,
) -> bool {
    let n = symbolic.parent.len();
    out.pinv.clear();
    out.pinv.extend(0..n);
    out.values.clear();
    out.offsets.clear();
    out.offsets.push(0);
    workspace.row_panels.iter_mut().for_each(Vec::clear);
    workspace.mark.fill(usize::MAX);

    symbolic
        .supernodes
        .iter()
        .enumerate()
        .all(|(j, sn)| {
            let (start, end) = sn.columns;
            let width = end - start;
            let rows = &sn.rows;
            let m = rows.len();

            // Updates of the earlier panels sharing a row (collected once).
            workspace.updates.clear();
            rows.iter()
                .for_each(|&row| workspace.collect_updates(row, j));
            workspace.updates.sort_unstable();

            // Chain-like columns (one column, updated only by one-column
            // panels) take the scalar kernel.
            if width == 1 && workspace.updates.iter().all(|&k| is_one_column(symbolic, k)) {
                return factor_chain_column(j, symbolic, columns, out, workspace, tau);
            }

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

            // Updates of the earlier panels sharing a row with this one, in
            // increasing order (the order guarantees the triangular solve
            // sees finished columns).
            let mut index = 0;
            while index < workspace.updates.len() {
                let k = workspace.updates[index];
                apply_update(symbolic, &out.values, &out.offsets, k, j, workspace, width);
                index += 1;
            }

            // Diagonal block LU with threshold partial pivoting.
            let preferred = out
                .pivots
                .get(j)
                .map(Vec::as_slice)
                .filter(|pivots| !pivots.is_empty());
            workspace.chosen.clear();
            let factored = if width == 1 {
                // One-column fast path: no diagonal table, scalar pivot.
                let diag = rows.partition_point(|&row| row < start);
                let replayed = preferred.and_then(<[usize]>::first).copied();
                factor_single_column(workspace, m, diag, &mut out.pinv, tau, replayed)
            } else {
                workspace.diagonal.clear();
                workspace.diagonal.extend(diagonal_positions(rows, start, end));
                pivot_and_eliminate(workspace, width, &mut out.pinv, tau, preferred)
            };
            if !factored {
                return false;
            }

            out.values.extend_from_slice(&workspace.panel);
            out.offsets.push(out.values.len());
            let pivots = &mut out.pivots[j];
            pivots.clear();
            pivots.extend_from_slice(&workspace.chosen);
            // Register the panel for the updates of later supernodes.
            rows.iter()
                .for_each(|&row| workspace.row_panels[row].push(j));
            true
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
/// Subtracts the update of panel `k` from the current panel `j`.
///
/// Unit-lower solve of `k`'s diagonal block against the panel rows, then the
/// dense product `L_k * U` over the rows below `k`'s factored block.
fn apply_update<T: Scalar>(
    symbolic: &Symbolic,
    values: &[T],
    offsets: &[usize],
    k: usize,
    j: usize,
    workspace: &mut Workspace<T>,
    width: usize,
) {
    let sn_k = &symbolic.supernodes[k];
    let (k_start, k_end) = sn_k.columns;
    let rows_k = &sn_k.rows;
    let width_k = k_end - k_start;
    let panel_k = &values[offsets[k]..offsets[k + 1]];
    let rows_j = &symbolic.supernodes[j].rows;

    // Fast path: a one-column `k` has a unit 1x1 diagonal block, so no
    // workspace is needed - U is the panel value at `k_start` and L is the
    // single stored column.
    if width_k == 1 {
        update_from_column(
            panel_k,
            rows_k,
            k_start,
            rows_j,
            &workspace.position,
            &mut workspace.panel,
            width,
        );
        return;
    }

    rows_k
        .iter()
        .enumerate()
        .for_each(|(i, &row)| workspace.position_k[row] = i);

    // The rows of k below its factored block that also belong to j (local
    // positions in both). The diagonal block is already factored.
    workspace.intersection.clear();
    rows_k
        .iter()
        .enumerate()
        .filter(|&(_, &row)| row >= k_end)
        .for_each(|(i_k, &row)| {
            let i_j = workspace.position[row];
            if i_j < rows_j.len() && rows_j[i_j] == row {
                workspace.intersection.push((i_k, i_j));
            }
        });
    if workspace.intersection.is_empty() {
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
    workspace.intersection.iter().for_each(|&(i_k, i_j)| {
        (0..width).for_each(|jj| {
            let update = (0..width_k).fold(T::default(), |sum, kk| {
                sum + panel_k[i_k * width_k + kk] * workspace.u_block[kk * width + jj]
            });
            workspace.panel[i_j * width + jj] = workspace.panel[i_j * width + jj] - update;
        });
    });
}

/// Fast update from a one-column panel: `U` is the panel value at `k_start`
/// (unit diagonal), spread over the shared rows below it.
fn update_from_column<T: Scalar>(
    panel_k: &[T],
    rows_k: &[usize],
    k_start: usize,
    rows_j: &[usize],
    position: &[usize],
    panel: &mut [T],
    width: usize,
) {
    // U(k_start, :) exists only when the diagonal row belongs to j.
    let i_u = position[k_start];
    if i_u >= rows_j.len() || rows_j[i_u] != k_start {
        return;
    }
    rows_k.iter().enumerate().for_each(|(i_k, &row)| {
        if row <= k_start {
            return;
        }
        let i_j = position[row];
        if i_j >= rows_j.len() || rows_j[i_j] != row {
            return;
        }
        let l = panel_k[i_k];
        (0..width).for_each(|jj| {
            panel[i_j * width + jj] = panel[i_j * width + jj] - l * panel[i_u * width + jj];
        });
    });
}

/// Positions of the diagonal columns `[start, end)` within the sorted rows.
fn diagonal_positions(rows: &[usize], start: usize, end: usize) -> impl Iterator<Item = usize> + '_ {
    (start..end).map(move |col| rows.partition_point(|&row| row < col))
}

/// Pivots and eliminates a one-column panel; records the pivot row.
///
/// `false` on a zero pivot.
fn factor_single_column<T: Scalar>(
    workspace: &mut Workspace<T>,
    m: usize,
    start: usize,
    pinv: &mut [usize],
    tau: f64,
    preferred: Option<usize>,
) -> bool {
    let panel = &mut workspace.panel;
    let max_row = (start..m)
        .max_by(|&a, &b| {
            magnitude(panel, 1, a, 0).total_cmp(&magnitude(panel, 1, b, 0))
        })
        .unwrap_or(start);
    let max = magnitude(panel, 1, max_row, 0);
    // Replay a cached pivot when it is still stable, else take the maximum.
    let best = preferred.map_or(max_row, |row| {
        if row >= start && magnitude(panel, 1, row, 0) >= tau * max {
            row
        } else {
            max_row
        }
    });
    if best != start {
        panel.swap(start, best);
        pinv.swap(start, best);
    }
    workspace.chosen.push(best);
    let pivot = panel[start];
    if pivot == T::default() {
        return false;
    }
    (start + 1..m).for_each(|row| panel[row] = panel[row] / pivot);
    true
}

/// LU-factors the diagonal block of the panel with threshold partial
/// pivoting, recording the chosen pivot row per column.
fn pivot_and_eliminate<T: Scalar>(
    workspace: &mut Workspace<T>,
    width: usize,
    pinv: &mut [usize],
    tau: f64,
    preferred: Option<&[usize]>,
) -> bool {
    workspace.chosen.clear();
    let mut k = 0;
    while k < width {
        let start = workspace.diagonal[k];
        let replayed = preferred.and_then(|pivots| pivots.get(k)).copied();
        match factor_column(&mut workspace.panel, width, start, k, pinv, tau, replayed) {
            Some(best) => workspace.chosen.push(best),
            None => return false,
        }
        k += 1;
    }
    true
}

/// Pivots and eliminates one column of the panel; `None` on a zero pivot.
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

/// Forward substitution with the unit lower factor.
fn forward_substitution<T: Scalar>(
    symbolic: &Symbolic,
    values: &[T],
    offsets: &[usize],
    b: &mut [T],
) {
    symbolic
        .supernodes
        .iter()
        .enumerate()
        .for_each(|(j, sn)| {
            let panel = &values[offsets[j]..offsets[j + 1]];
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
    rows: &[usize],
    b: &mut [T],
    start: usize,
) {
    (0..width).rev().for_each(|k| {
        let pivot = rows.partition_point(|&row| row < start + k);
        let value = b[start + k] / panel[pivot * width + k];
        b[start + k] = value;
        (0..k).for_each(|d| {
            let position = rows.partition_point(|&row| row < start + d);
            b[start + d] = b[start + d] - panel[position * width + k] * value;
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
fn backward_substitution<T: Scalar>(
    symbolic: &Symbolic,
    values: &[T],
    offsets: &[usize],
    b: &mut [T],
) {
    symbolic
        .supernodes
        .iter()
        .enumerate()
        .rev()
        .for_each(|(j, sn)| {
            let panel = &values[offsets[j]..offsets[j + 1]];
            let (start, end) = sn.columns;
            let rows = &sn.rows;
            let width = end - start;
            if width == 0 {
                return;
            }
            solve_upper_block(panel, width, rows, b, start);

            // Propagate to the U rows above the block - they belong to
            // earlier panels, solved later, so the update is deferred.
            let above = rows.partition_point(|&row| row < start);
            (0..above).for_each(|i| {
                b[rows[i]] = b[rows[i]] - row_dot(panel, width, i, b, start);
            });
        });
}

/// True when supernode `k` has a single column.
fn is_one_column(symbolic: &Symbolic, k: usize) -> bool {
    let (start, end) = symbolic.supernodes[k].columns;
    end - start == 1
}

/// Factors a one-column panel with the scalar chain kernel.
///
/// A dedicated work array indexed by global row: the pattern is zeroed and
/// read directly, updates need no membership test on their target rows (rows
/// outside the pattern are never read before their next clear), and the
/// pivoted column is written straight into the flat storage.
fn factor_chain_column<T: Scalar>(
    j: usize,
    symbolic: &Symbolic,
    columns: &[Vec<(usize, T)>],
    out: &mut NumericLu<T>,
    workspace: &mut Workspace<T>,
    tau: f64,
) -> bool {
    let sn = &symbolic.supernodes[j];
    let (start, _) = sn.columns;
    let rows = &sn.rows;
    let m = rows.len();
    let chain = &mut workspace.chain;

    // Zero the pattern and scatter the column.
    rows.iter().for_each(|&row| chain[row] = T::default());
    columns[start].iter().for_each(|&(row, value)| {
        chain[row] = chain[row] + value;
    });

    // Updates: U(d, k) is the work value at d once d is reached (increasing
    // order); d's L column is then spread over its rows.
    workspace.updates.iter().for_each(|&d| {
        if rows.binary_search(&d).is_err() {
            return;
        }
        let u = chain[d];
        let offset = out.offsets[d];
        symbolic.supernodes[d]
            .rows
            .iter()
            .enumerate()
            .filter(|&(_, &row)| row > d)
            .for_each(|(i, &row)| {
                chain[row] = chain[row] - out.values[offset + i] * u;
            });
    });

    // Pivot among the rows from the diagonal down.
    let diag = rows.partition_point(|&row| row < start);
    let best = (diag..m)
        .max_by(|&a, &b| chain[rows[a]].magnitude().total_cmp(&chain[rows[b]].magnitude()))
        .unwrap_or(diag);
    let max = chain[rows[best]].magnitude();
    let pivot_row = if chain[rows[diag]].magnitude() < tau * max {
        best
    } else {
        diag
    };
    if pivot_row != diag {
        // `pinv` is indexed by global row, so the swap exchanges the rows.
        let (pivot, old) = (rows[pivot_row], rows[diag]);
        chain.swap(pivot, old);
        out.pinv.swap(pivot, old);
    }
    let pivot = chain[rows[diag]];
    if pivot == T::default() {
        return false;
    }
    rows[diag + 1..]
        .iter()
        .for_each(|&row| chain[row] = chain[row] / pivot);

    // Store the column.
    rows.iter().for_each(|&row| out.values.push(chain[row]));
    out.offsets.push(out.values.len());
    let pivots = &mut out.pivots[j];
    pivots.clear();
    pivots.push(pivot_row);
    rows.iter()
        .for_each(|&row| workspace.row_panels[row].push(j));
    true
}

#[cfg(test)]
mod tests;
