//! Unit tests for the supernodal numeric factorization internals.

use super::*;

use crate::solver::splice_klu::symbolic::Supernode;
use crate::spot::ComplexNumeric;

/// Symbolic structure with identity permutations and no etree.
fn symbolic_with(n: usize, supernodes: Vec<((usize, usize), Vec<usize>)>) -> Symbolic {
    Symbolic {
        col_perm: (0..n).collect(),
        row_perm: (0..n).collect(),
        parent: vec![usize::MAX; n],
        column_counts: vec![1; n],
        supernodes: supernodes
            .into_iter()
            .map(|(columns, rows)| Supernode { columns, rows })
            .collect(),
    }
}

/// [Numeric] Magnitudes are absolute values (real) and norms (complex)
///
/// **Given** the real panel [-3, 4] and complex entries 3 + 4i and 6 - 8i
/// **When** `magnitude` is called
/// **Then** it returns 3, 4, 5 and 10 exactly
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `<impl Scalar for crate::spot::Numeric>::magnitude`
/// - `src/solver/splice_klu/numeric.rs` - `<impl Scalar for crate::spot::ComplexNumeric>::magnitude`
///   (kills the 0/1/-1 replacements: the magnitude must be the positive value)
#[test]
fn magnitude_is_positive() {
    let panel = [-3.0, 4.0];
    assert_eq!(magnitude(&panel, 1, 0, 0), 3.0);
    assert_eq!(magnitude(&panel, 1, 1, 0), 4.0);
    let complex = [
        ComplexNumeric::new(3.0, 4.0),
        ComplexNumeric::new(6.0, -8.0),
    ];
    assert_eq!(magnitude(&complex, 1, 0, 0), 5.0);
    assert_eq!(magnitude(&complex, 1, 1, 0), 10.0);
}

/// [Numeric] Row swaps exchange the whole row and nothing else
///
/// **Given** the 2x3 panel [1, 2, 3, 4, 5, 6]
/// **When** `swap_rows` swaps rows 0 and 1, then row 1 with itself
/// **Then** the panel is [4, 5, 6, 1, 2, 3] and the self swap changes nothing
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `swap_rows`
///   (kills the no-op replacement and both `a * width + col` terms: row 1
///   with width 3 indexes 3..6, not 4..7 and not row 0)
#[test]
fn swap_rows_exchanges_whole_rows() {
    let mut panel = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
    swap_rows(&mut panel, 3, 0, 1);
    assert_eq!(panel, [4.0, 5.0, 6.0, 1.0, 2.0, 3.0]);
    swap_rows(&mut panel, 3, 1, 1);
    assert_eq!(panel, [4.0, 5.0, 6.0, 1.0, 2.0, 3.0]);
}

/// [Numeric] A row dot product multiplies matching entries
///
/// **Given** the 3x2 panel [1, 2, 3, 4, 5, 6], row 2 and b = [10, 20, 30]
/// **When** `row_dot` is called with start 1
/// **Then** it returns 5*20 + 6*30 = 280
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `row_dot`
///   (kills the default return and every `+`/`*` mutation: both the index
///   `start + k` and the accumulation must be exact)
#[test]
fn row_dot_sums_products() {
    let panel = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
    let b = [10.0, 20.0, 30.0];
    assert_eq!(row_dot(&panel, 2, 2, &b, 1), 280.0);
}

/// [Numeric] Diagonal positions count the panel rows above each column
///
/// **Given** the sorted panel rows [0, 2, 4, 5]
/// **When** `diagonal_positions` is called for columns 2..4
/// **Then** it yields exactly [1, 2]
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `diagonal_positions`
///   (kills the empty/once(0)/once(1) replacements and `<` -> `==`/`>`/`<=`:
///   only rows strictly above the column are counted)
#[test]
fn diagonal_positions_counts_rows_above() {
    let rows = [0, 2, 4, 5];
    let positions: Vec<usize> = diagonal_positions(&rows, 2, 4).collect();
    assert_eq!(positions, vec![1, 2]);
}

/// [Numeric] Only single-column supernodes are chain candidates
///
/// **Given** supernodes (1,2) and (2,4)
/// **When** `is_one_column` is called
/// **Then** the first is true and the second false
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `is_one_column`
///   (kills the true/false replacements and `end - start` -> `end / start`:
///   for (1,2) the ratio is 2 but the width is 1)
#[test]
fn is_one_column_checks_width() {
    let symbolic = symbolic_with(5, vec![((1, 2), vec![1, 2]), ((2, 4), vec![2, 3, 4])]);
    assert!(is_one_column(&symbolic, 0));
    assert!(!is_one_column(&symbolic, 1));
}

/// [Numeric] Update collection visits every panel of a row once per target
///
/// **Given** row 3 belonging to panels [1, 2, 1, 5]
/// **When** `collect_updates` runs twice, for panels 7 and 8
/// **Then** the list is [1, 2, 5] both times (the marker only dedups within
/// one target panel)
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `Workspace<T>::collect_updates`
///   (kills the no-op replacement, `index < len` bounds, `index += 1`,
///   `mark[k] == panel` -> `!=` and the `+=` index mutations)
#[test]
fn collect_updates_dedups_per_panel() {
    let mut workspace: Workspace<f64> = Workspace::new(6);
    workspace.row_panels[3] = vec![1, 2, 1, 5];
    workspace.updates.clear();
    workspace.collect_updates(3, 7);
    assert_eq!(workspace.updates, vec![1, 2, 5]);
    workspace.updates.clear();
    workspace.collect_updates(3, 8);
    assert_eq!(workspace.updates, vec![1, 2, 5]);
}

/// [Numeric] Permuting values applies the permutation exactly
///
/// **Given** values [10, 20, 30] and perm [2, 0, 1]
/// **When** `permute` is called
/// **Then** the values are [30, 10, 20]
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `Workspace<T>::permute`
///   (kills the no-op replacement: the buffer must be written back)
#[test]
fn permute_reorders_values() {
    let mut workspace: Workspace<f64> = Workspace::new(3);
    let mut values = [10.0, 20.0, 30.0];
    workspace.permute(&mut values, &[2, 0, 1]);
    assert_eq!(values, [30.0, 10.0, 20.0]);
}

/// [Numeric] Panel storage is sized from the symbolic analysis
///
/// **Given** a symbolic with two supernodes (0,1) rows [0,1] and (1,3)
/// rows [0,1,2]
/// **When** `NumericLu::with_capacity` is called
/// **Then** it has room for nnz = 2 + 6 entries, three offsets, two pinv
/// entries and one pivot vector per supernode
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `NumericLu<T>::with_capacity`
///   (kills the Default replacement: the pivot table must have one vector
///   per supernode and the buffers must be preallocated)
#[test]
fn with_capacity_preallocates() {
    let symbolic = symbolic_with(3, vec![((0, 1), vec![0, 1]), ((1, 3), vec![0, 1, 2])]);
    let factor: NumericLu<f64> = NumericLu::with_capacity(&symbolic);
    assert!(factor.values.capacity() >= symbolic.nnz());
    assert!(factor.offsets.capacity() > symbolic.supernodes.len());
    assert!(factor.pinv.capacity() >= symbolic.parent.len());
    assert_eq!(factor.pivots.len(), 2);
    assert_eq!(factor.pivots[1].capacity(), 2);
}

/// [Numeric] A single column pivots on the largest magnitude and scales below
///
/// **Given** the panel [2, 4, 8, 16] with the diagonal at position 1
/// **When** `factor_single_column` is called with no cached pivot
/// **Then** it swaps rows 1 and 3, records pivot row 3, divides the rest by
/// 16 and leaves [2, 16, 0.5, 0.25]
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `factor_single_column`
///   (kills the true/false replacements, `best != start` -> `==` and
///   `/` -> `%`/`*`: the pivot row must be moved and every row below divided)
#[test]
fn factor_single_column_pivots_largest() {
    let mut workspace: Workspace<f64> = Workspace::new(4);
    workspace.panel = vec![2.0, 4.0, 8.0, 16.0];
    let mut pinv = vec![0, 1, 2, 3];
    assert!(factor_single_column(
        &mut workspace,
        4,
        1,
        &mut pinv,
        0.5,
        None
    ));
    assert_eq!(workspace.panel, [2.0, 16.0, 0.5, 0.25]);
    assert_eq!(pinv, [0, 3, 2, 1]);
    assert_eq!(workspace.chosen, vec![3]);
}

/// [Numeric] A cached pivot is replayed only when it stays above the threshold
///
/// **Given** panels whose maximum magnitude is 20 at row 2 and the cached
/// row 1 holding (a) 10, (b) 5 and (c) a row above the diagonal block
/// **When** `factor_single_column` is called with tau = 0.5
/// **Then** (a) replays row 1, while (b) and (c) fall back to row 2
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `factor_single_column`
///   (kills `&&` -> `||`, `>=` -> `<` and `tau * max` -> `tau + max`:
///   (b) is below 0.5 * 20 and (c) is not in the diagonal block)
#[test]
fn factor_single_column_replays_stable_pivot() {
    let run = |panel: Vec<f64>, preferred: usize| {
        let mut workspace: Workspace<f64> = Workspace::new(3);
        workspace.panel = panel;
        let mut pinv = vec![0, 1, 2];
        assert!(factor_single_column(
            &mut workspace,
            3,
            1,
            &mut pinv,
            0.5,
            Some(preferred)
        ));
        (workspace.panel, workspace.chosen)
    };
    // (a) 10 >= 0.5 * 20: keep row 1, no swap, pivot 10.
    assert_eq!(
        run(vec![9.0, 10.0, 20.0], 1),
        (vec![9.0, 10.0, 2.0], vec![1])
    );
    // (b) 5 < 0.5 * 20: fall back to row 2 and swap.
    assert_eq!(
        run(vec![9.0, 5.0, 20.0], 1),
        (vec![9.0, 20.0, 0.25], vec![2])
    );
    // (c) row 0 is outside [start, m): fall back to row 2 even though its
    // magnitude is large.
    assert_eq!(
        run(vec![15.0, 10.0, 20.0], 0),
        (vec![15.0, 20.0, 0.5], vec![2])
    );
}

/// [Numeric] A zero pivot is reported, not divided by
///
/// **Given** the panel [1, 0, 0] with the diagonal at position 1
/// **When** `factor_single_column` is called
/// **Then** it returns false after swapping rows 1 and 2
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `factor_single_column`
///   (kills `pivot == default` -> `!=`: a zero pivot must return false)
#[test]
fn factor_single_column_rejects_zero_pivot() {
    let mut workspace: Workspace<f64> = Workspace::new(3);
    workspace.panel = vec![1.0, 0.0, 0.0];
    let mut pinv = vec![0, 1, 2];
    assert!(!factor_single_column(
        &mut workspace,
        3,
        1,
        &mut pinv,
        0.5,
        None
    ));
    assert_eq!(pinv, [0, 2, 1]);
}

/// [Numeric] A wide column pivots and eliminates the whole block
///
/// **Given** the 3x2 panel [2, 3, 4, 5, 16, 9], column 0 and the diagonal at
/// position 0
/// **When** `factor_column` is called
/// **Then** rows 0 and 2 swap and the panel becomes
/// [16, 9, 0.25, 2.75, 0.125, 1.875], returning Some(2)
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `factor_column`
///   (kills the None/Some(0)/Some(1) replacements, both division mutations
///   and every index/product mutation of the elimination loop)
#[test]
fn factor_column_pivots_and_eliminates() {
    let mut panel = [2.0, 3.0, 4.0, 5.0, 16.0, 9.0];
    let mut pinv = vec![0, 1, 2];
    let best = factor_column(&mut panel, 2, 0, 0, &mut pinv, 0.5, None);
    assert_eq!(best, Some(2));
    assert_eq!(panel, [16.0, 9.0, 0.25, 2.75, 0.125, 1.875]);
    assert_eq!(pinv, [2, 1, 0]);
}

/// [Numeric] Column elimination uses the diagonal position, not the row index
///
/// **Given** the 3x2 panel [1, 9, 2, 3, 4, 5] with the diagonal at position 1
/// **When** `factor_column` is called for column 0
/// **Then** rows 1 and 2 swap and the panel becomes
/// [1, 9, 4, 5, 0.5, 0.5], returning Some(2)
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `factor_column` (kills
///   `start * width + k` -> `start + width + k` and -> `start / width + k`:
///   the pivot lives at panel[1 * 2 + 0] = 4, not at panel[3] or panel[0])
#[test]
fn factor_column_start_offset() {
    let mut panel = [1.0, 9.0, 2.0, 3.0, 4.0, 5.0];
    let mut pinv = vec![0, 1, 2];
    let best = factor_column(&mut panel, 2, 1, 0, &mut pinv, 0.5, None);
    assert_eq!(best, Some(2));
    assert_eq!(panel, [1.0, 9.0, 4.0, 5.0, 0.5, 0.5]);
    assert_eq!(pinv, [0, 2, 1]);
}

/// [Numeric] A cached wide pivot is replayed only when it stays above tau
///
/// **Given** 3x2 panels whose column-0 maximum is 4 at row 2 and a cached
/// row 1 holding (a) 2, (b) 1 and (c) a row above the diagonal block
/// **When** `factor_column` is called with tau = 0.5
/// **Then** (a) replays row 1, while (b) and (c) fall back to row 2
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `factor_column`
///   (kills `&&` -> `||`, `>=` -> `<` and `tau * max` -> `tau + max` and
///   -> `tau / max`: (b) is below 0.5 * 4 but above 0.5 / 4)
#[test]
fn factor_column_replays_stable_pivot() {
    let run = |panel: [f64; 6], preferred: usize| {
        let mut panel = panel;
        let mut pinv = vec![0, 1, 2];
        let best = factor_column(&mut panel, 2, 1, 0, &mut pinv, 0.5, Some(preferred));
        (best, panel, pinv)
    };
    // (a) 2 >= 0.5 * 4: keep row 1, pivot 2.
    let (best, panel, pinv) = run([1.0, 9.0, 2.0, 5.0, 4.0, 20.0], 1);
    assert_eq!(best, Some(1));
    assert_eq!(panel, [1.0, 9.0, 2.0, 5.0, 2.0, 10.0]);
    assert_eq!(pinv, [0, 1, 2]);
    // (b) 1 < 0.5 * 4: fall back to row 2 and swap.
    let (best, panel, pinv) = run([1.0, 9.0, 1.0, 5.0, 4.0, 20.0], 1);
    assert_eq!(best, Some(2));
    assert_eq!(panel, [1.0, 9.0, 4.0, 20.0, 0.25, 0.0]);
    assert_eq!(pinv, [0, 2, 1]);
    // (c) row 0 is outside [start, m): fall back to row 2.
    let (best, panel, pinv) = run([10.0, 3.0, 2.0, 7.0, 9.0, 11.0], 0);
    assert_eq!(best, Some(2));
    assert_eq!(
        panel,
        [
            10.0,
            3.0,
            9.0,
            11.0,
            2.0 / 9.0,
            f64::mul_add(2.0 / 9.0, -11.0, 7.0)
        ]
    );
    assert_eq!(pinv, [0, 2, 1]);
}

/// [Numeric] A zero pivot in a wide column yields None
///
/// **Given** the 2x2 panel [1, 2, 0, 0] with the diagonal at position 1
/// **When** `factor_column` is called
/// **Then** it returns None
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `factor_column`
///   (kills `pivot == default` -> `!=`: a zero pivot must not be accepted)
#[test]
fn factor_column_rejects_zero_pivot() {
    let mut panel = [1.0, 2.0, 0.0, 0.0];
    let mut pinv = vec![0, 1];
    assert_eq!(
        factor_column(&mut panel, 2, 1, 0, &mut pinv, 0.5, None),
        None
    );
}

/// [Numeric] Scattering accumulates the matrix block into the panel
///
/// **Given** the 3x2 zero panel, position [0, 1, 2] and columns
/// [[(0, 1)], [(1, 2), (2, 3)], [(0, 4)]]
/// **When** `scatter_block` runs on columns 1..3
/// **Then** the panel is [0, 4, 2, 0, 3, 0]
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `scatter_block`
///   (kills the no-op replacement and every index/accumulation mutation:
///   row 1 column 1 lands at 1*2+0 = 2, not 3, and column 2 at +1)
#[test]
fn scatter_block_accumulates_in_position() {
    let columns = vec![
        vec![(0usize, 1.0f64)],
        vec![(1, 2.0), (2, 3.0)],
        vec![(0, 4.0)],
    ];
    let position = [0usize, 1, 2];
    let mut panel = [0.0; 6];
    scatter_block(&mut panel, 2, &position, &columns, (1, 3));
    assert_eq!(panel, [0.0, 4.0, 2.0, 0.0, 3.0, 0.0]);
}

/// [Numeric] A one-column update subtracts L times the U row
///
/// **Given** panel_k [5, 7, 11, 13, 17] on rows [0, 1, 2, 4, 6], rows_j
/// [0, 1, 3, 4, 6] (position[1] = 1, position[2] = 5) and the 5x2 panel
/// 1..10
/// **When** `update_from_column` runs with k_start 1
/// **Then** rows 4 and 6 become [-32, -44] and [-42, -58]
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `update_from_column`
///   (kills the no-op replacement, the `||`/`>=`/`!=` guards, `row <=
///   k_start` -> `>` and every arithmetic mutation: U is panel[1], L is the
///   stored column entry, and row 2 has a position past rows_j)
#[test]
fn update_from_column_applies_and_skips() {
    let rows_k = [0usize, 1, 2, 4, 6];
    let rows_j = [0usize, 1, 3, 4, 6];
    let mut position = [usize::MAX; 7];
    position[0] = 0;
    position[1] = 1;
    position[3] = 2;
    position[4] = 3;
    position[6] = 4;
    position[2] = 5;
    let mut panel = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
    update_from_column(
        &[5.0, 7.0, 11.0, 13.0, 17.0],
        &rows_k,
        1,
        &rows_j,
        &position,
        &mut panel,
        2,
    );
    assert_eq!(
        panel,
        [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, -32.0, -44.0, -42.0, -58.0]
    );

    // Missing diagonal row: position points past rows_j.
    let mut untouched = [1.0, 2.0, 3.0, 4.0];
    let mut absent = [usize::MAX; 3];
    absent[1] = 0;
    update_from_column(&[5.0], &[1], 0, &[1, 2], &absent, &mut untouched, 2);
    assert_eq!(untouched, [1.0, 2.0, 3.0, 4.0]);
    // Position points at a different row: the identity check must fail.
    let rows_k = [0usize, 1, 2];
    let rows_j = [0usize, 2];
    let mut position = [usize::MAX; 3];
    position[0] = 0;
    position[1] = 0;
    position[2] = 1;
    let mut untouched = [1.0, 2.0, 3.0, 4.0];
    update_from_column(
        &[5.0, 7.0, 11.0],
        &rows_k,
        1,
        &rows_j,
        &position,
        &mut untouched,
        2,
    );
    assert_eq!(untouched, [1.0, 2.0, 3.0, 4.0]);
}

/// [Numeric] The panel update solves the triangular block and subtracts L U
///
/// **Given** supernode k = 1 with columns (1,4) rows [0..8], supernode
/// j = 2 with columns (5,7) rows [0,1,3,4,5,6], a 6x2 panel, a 8x3 stored
/// panel and positions mapping row 2 past rows_j
/// **When** `apply_update` runs with width 2
/// **Then** exactly rows 3, 4, 5 become [-1880, -3790], [-2253, -4525] and
/// [-2624, -5212]
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `apply_update`
///   (kills the no-op replacement, the width and intersection guards and
///   every index/product mutation of the triangular solve and dense product)
#[test]
fn apply_update_dense_products() {
    let symbolic = symbolic_with(
        8,
        vec![
            ((0, 1), vec![0]),
            ((1, 4), vec![0, 1, 2, 3, 4, 5, 6, 7]),
            ((5, 7), vec![0, 1, 3, 4, 5, 6]),
        ],
    );
    let stored: Vec<f64> = vec![
        0.0, // supernode 0
        // supernode 1: 8 rows x 3 columns
        1.0, 2.0, 3.0, //
        4.0, 5.0, 6.0, //
        7.0, 8.0, 9.0, //
        10.0, 11.0, 12.0, //
        13.0, 14.0, 15.0, //
        16.0, 17.0, 18.0, //
        19.0, 20.0, 21.0, //
        22.0, 23.0, 24.0,
    ];
    let offsets = [0usize, 1, 25];
    let mut workspace: Workspace<f64> = Workspace::new(9);
    workspace.panel = vec![
        1.0, 1.0, 2.0, 4.0, 3.0, 9.0, 5.0, 25.0, 7.0, 49.0, 11.0, 121.0,
    ];
    workspace.position = vec![usize::MAX; 9];
    [0usize, 1, 3, 4, 5, 6]
        .iter()
        .enumerate()
        .for_each(|(i, &row)| {
            workspace.position[row] = i;
        });
    workspace.position[2] = 6;
    workspace.position[7] = 6;
    apply_update(&symbolic, &stored, &offsets, 1, 2, &mut workspace, 2);
    assert_eq!(
        workspace.panel,
        vec![
            1.0, 1.0, 2.0, 4.0, 3.0, 9.0, -1880.0, -3790.0, -2253.0, -4525.0, -2624.0, -5212.0
        ]
    );
}

/// [Numeric] A dense supernode panel factors exactly and solves exactly
///
/// **Given** A = [[2,1,0],[4,8,1],[0,3,5]] as two panels (0,1) rows [0,1]
/// and (1,3) rows [0,1,2], b = [3,13,8]
/// **When** `factorize_into` and then `solve` run
/// **Then** the stored values are [2, 2, 1, 0, 6, 1, 0.5, 4.5], pinv and
/// pivots are untouched, and x is [1, 1, 1]
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `factorize_into`
///   (kills the true/false replacements, `width == 1` branch choices,
///   `m * width`, the update scan bounds and the diagonal position)
/// - `src/solver/splice_klu/numeric.rs` - `NumericLu<T>::solve`
///   (kills the no-op replacement: the substitution must run)
#[test]
fn factorize_into_dense_panel() {
    let symbolic = symbolic_with(3, vec![((0, 1), vec![0, 1]), ((1, 3), vec![0, 1, 2])]);
    let columns = vec![
        vec![(0usize, 2.0), (1, 4.0)],
        vec![(0, 1.0), (1, 8.0), (2, 3.0)],
        vec![(1, 1.0), (2, 5.0)],
    ];
    let mut factor: NumericLu<f64> = NumericLu::with_capacity(&symbolic);
    let mut workspace: Workspace<f64> = Workspace::new(3);
    assert!(factorize_into(
        &symbolic,
        &columns,
        1e-3,
        &mut factor,
        &mut workspace
    ));
    assert_eq!(factor.values, vec![2.0, 2.0, 1.0, 0.0, 6.0, 1.0, 0.5, 4.5]);
    assert_eq!(factor.offsets, vec![0, 2, 8]);
    assert_eq!(factor.pinv, vec![0, 1, 2]);
    assert_eq!(factor.pivots, vec![vec![0], vec![1, 2]]);

    let mut b = vec![3.0, 13.0, 8.0];
    factor.solve(&symbolic, &mut b, &mut workspace);
    assert_eq!(b, vec![1.0, 1.0, 1.0]);
}

/// [Numeric] Chain columns factor with the scalar kernel and its updates
///
/// **Given** two one-column supernodes (0,1) rows [0,1] and (1,2) rows
/// [0,1,2], columns [1, 4] and [5, 1, 3], tau = 0.5
/// **When** `factorize_into` runs
/// **Then** the values are [4, 0.25, 5, 3, -1/12], pinv is [1, 2, 0] and
/// the pivots are [1] and [2]
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `factor_chain_column`
///   (kills the true/false replacements, the pivot threshold mutations, the
///   `row > d` filter and every arithmetic mutation of the update)
#[test]
fn factorize_into_chain_columns() {
    let symbolic = symbolic_with(3, vec![((0, 1), vec![0, 1]), ((1, 2), vec![0, 1, 2])]);
    let columns = vec![
        vec![(0usize, 1.0), (1, 4.0)],
        vec![(0, 5.0), (1, 1.0), (2, 3.0)],
    ];
    let mut factor: NumericLu<f64> = NumericLu::with_capacity(&symbolic);
    let mut workspace: Workspace<f64> = Workspace::new(3);
    assert!(factorize_into(
        &symbolic,
        &columns,
        0.5,
        &mut factor,
        &mut workspace
    ));
    assert_eq!(factor.values, vec![4.0, 0.25, 5.0, 3.0, -1.0 / 12.0]);
    assert_eq!(factor.offsets, vec![0, 2, 5]);
    assert_eq!(factor.pinv, vec![1, 2, 0]);
    assert_eq!(factor.pivots, vec![vec![1], vec![2]]);
}

/// [Numeric] The chain pivot threshold picks best only below tau times max
///
/// **Given** one one-column supernode (0,1) rows [0,1] and tau = 0.5
/// **When** the column is (a) [0.2, 3], (b) [1.5, 3], (c) [0, 0] and
/// (d) [2, 3]
/// **Then** (a) swaps to the maximum, (b) and (d) keep the diagonal, (c)
/// reports a singular factorization
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `factor_chain_column`
///   (kills `<` -> `>`/`==`/`<=` and `tau * max` -> `tau + max`/`tau / max`:
///   (a) is below tau*max but above tau/max, (b) is exactly at the boundary,
///   (d) is above tau*max but below tau + max)
#[test]
fn factorize_into_chain_threshold() {
    let symbolic = symbolic_with(2, vec![((0, 1), vec![0, 1])]);
    let run = |entries: Vec<(usize, f64)>| {
        let columns = vec![entries];
        let mut factor: NumericLu<f64> = NumericLu::with_capacity(&symbolic);
        let mut workspace: Workspace<f64> = Workspace::new(2);
        let ok = factorize_into(&symbolic, &columns, 0.5, &mut factor, &mut workspace);
        (ok, factor.values, factor.pinv)
    };
    assert_eq!(
        run(vec![(0, 0.2), (1, 3.0)]),
        (true, vec![3.0, 0.2 / 3.0], vec![1, 0])
    );
    assert_eq!(
        run(vec![(0, 1.5), (1, 3.0)]),
        (true, vec![1.5, 2.0], vec![0, 1])
    );
    assert_eq!(run(vec![(0, 0.0), (1, 0.0)]), (false, vec![], vec![0, 1]));
    assert_eq!(
        run(vec![(0, 2.0), (1, 3.0)]),
        (true, vec![2.0, 1.5], vec![0, 1])
    );
}

/// [Numeric] A one-column panel updated by a wide panel takes the dense path
///
/// **Given** supernodes (0,2) rows [0,1] and (2,3) rows [0,1,2], columns
/// [1, 2], [5, 6] and [7, 8, 9], tau = 0.5
/// **When** `factorize_into` runs
/// **Then** the first panel is [2, 6, 0.5, 2] and the single-column panel
/// is [7, 8, 9] with the diagonal position 2
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `factorize_into`
///   (kills `width == 1 && all(...)` -> `||` and the `<` mutations of
///   `rows.partition_point(|row| row < start)`: the width-1 panel has a
///   multi-column update and its diagonal is at position 2, not 0 or 3)
#[test]
fn factorize_into_one_column_panel_with_wide_update() {
    let symbolic = symbolic_with(3, vec![((0, 2), vec![0, 1]), ((2, 3), vec![0, 1, 2])]);
    let columns = vec![
        vec![(0usize, 1.0), (1, 2.0)],
        vec![(0, 5.0), (1, 6.0)],
        vec![(0, 7.0), (1, 8.0), (2, 9.0)],
    ];
    let mut factor: NumericLu<f64> = NumericLu::with_capacity(&symbolic);
    let mut workspace: Workspace<f64> = Workspace::new(3);
    assert!(factorize_into(
        &symbolic,
        &columns,
        0.5,
        &mut factor,
        &mut workspace
    ));
    assert_eq!(factor.values, vec![2.0, 6.0, 0.5, 2.0, 7.0, 8.0, 9.0]);
    assert_eq!(factor.offsets, vec![0, 4, 7]);
    assert_eq!(factor.pinv, vec![1, 0, 2]);
    assert_eq!(factor.pivots, vec![vec![1, 1], vec![2]]);
}

/// [Numeric] Forward and backward substitution are exact
///
/// **Given** supernodes (0,2) rows [0,1,2,3] and (2,4) rows [1,2,3,4] with
/// panels [1, 0.5, 2, 1, 3, 4, 5, 6] and [1, 0.5, 0.5, 1, 2, 4, 4, 8] and
/// b = [1, 5, 7, 2, 9]
/// **When** `forward_substitution` then `backward_substitution` run
/// **Then** the forward result is [1, 3, -8, -5, 81] and the final result
/// is [-7.5625, 17.125, -13.5, -1.25, 81]
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `forward_substitution`
/// - `src/solver/splice_klu/numeric.rs` - `backward_substitution`
///   (kills the no-op replacements, both `start + k` index terms, the
///   `<` partition bounds and every arithmetic mutation of the sweeps)
#[test]
fn forward_and_backward_substitution() {
    let symbolic = symbolic_with(
        5,
        vec![((0, 2), vec![0, 1, 2, 3]), ((2, 4), vec![1, 2, 3, 4])],
    );
    let values = [
        1.0, 0.5, 2.0, 1.0, 3.0, 4.0, 5.0, 6.0, //
        1.0, 0.5, 0.5, 1.0, 2.0, 4.0, 4.0, 8.0,
    ];
    let offsets = [0usize, 8, 16];
    let mut b = [1.0, 5.0, 7.0, 2.0, 9.0];
    forward_substitution(&symbolic, &values, &offsets, &mut b);
    assert_eq!(b, [1.0, 3.0, -8.0, -5.0, 81.0]);
    backward_substitution(&symbolic, &values, &offsets, &mut b);
    assert_eq!(b, [-7.5625, 17.125, -13.5, -1.25, 81.0]);
}

/// [Numeric] The dense upper block solves in reverse column order
///
/// **Given** the 3x2 panel [2, 4, 8, 2, 16, 4], rows [0, 2, 3], b = [11,
/// 0, 7, 5] and start 2
/// **When** `solve_upper_block` runs
/// **Then** b becomes [11, 0, 0.5625, 1.25]
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `solve_upper_block`
///   (kills the no-op replacement, the `rev`/`<` bounds, both `start + k`
///   terms, the division and every index/product mutation)
#[test]
fn solve_upper_block_triangular_solve() {
    let panel = [2.0, 4.0, 8.0, 2.0, 16.0, 4.0];
    let rows = [0usize, 2, 3];
    let mut b = [11.0, 0.0, 7.0, 5.0];
    solve_upper_block(&panel, 2, &rows, &mut b, 2);
    assert_eq!(b, [11.0, 0.0, 0.5625, 1.25]);
}

/// [Numeric] A singular wide panel reports failure
///
/// **Given** one supernode (0,2) rows [0,1] whose second column is all zero
/// **When** `factorize_into` runs
/// **Then** it returns false: the second diagonal pivot is exactly zero
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/numeric.rs` - `pivot_and_eliminate`
///   (kills the true replacement: the zero pivot of column 1 must fail)
/// - `src/solver/splice_klu/numeric.rs` - `factorize_into`
///   (kills deleting `!` in `if !factored`: a failed panel must abort)
#[test]
fn factorize_into_singular_wide_panel() {
    let symbolic = symbolic_with(2, vec![((0, 2), vec![0, 1])]);
    let columns = vec![vec![(0usize, 1.0)], vec![(0, 0.0), (1, 0.0)]];
    let mut factor: NumericLu<f64> = NumericLu::with_capacity(&symbolic);
    let mut workspace: Workspace<f64> = Workspace::new(2);
    assert!(!factorize_into(
        &symbolic,
        &columns,
        1e-3,
        &mut factor,
        &mut workspace
    ));
}
