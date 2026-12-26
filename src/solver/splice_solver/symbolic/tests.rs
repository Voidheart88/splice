//! Unit tests for the symbolic analysis helpers.

use super::*;

/// [Symbolic] lower column count filters by permuted row and adds fill
///
/// **Given** a 3-entry column with qinv = [3,1,0] and one with
/// qinv = [3,2,1]
/// **When** `lower_column_count` is called with k = 1, then k = 0
/// **Then** it returns 1 (one entry below the diagonal), then 3 + 2 = 5
///
/// **Mutation coverage**
/// - `src/solver/splice_solver/symbolic.rs` - `lower_column_count`
///   (kills `>` -> `==`/`<`/`>=` and `count + ...` -> `count - ...`)
///
/// **Characterization**
/// - Exact count of permuted lower entries, including the fill term 3+2=5.
///
/// Tags: [contract,solver,numerical]
#[test]
fn lower_column_count_counts_below_diagonal() {
    let row_idx = [0, 1, 2];
    let col_ptr = [0, 3];
    assert_eq!(lower_column_count(&[3, 1, 0], &row_idx, &col_ptr, 1, 0), 1);
    assert_eq!(lower_column_count(&[3, 2, 1], &row_idx, &col_ptr, 0, 0), 5);
}

/// [Symbolic] column counts sum the lower-triangular entries
///
/// **Given** a 2x2 pattern [col0: row0; col1: rows 0,1] with q = [1,0]
/// **When** `column_counts` is called
/// **Then** it returns (1, 3): one lower entry, U bounded by nnz
///
/// **Mutation coverage**
/// - `src/solver/splice_solver/symbolic.rs` - `SymbolicAnalysis::column_counts`
///   (kills the `(1, 1)` FnValue replacement)
///
/// **Characterization**
/// - Returns (1, 3): one lower entry and U bounded by nnz.
///
/// Tags: [contract,solver,numerical]
#[test]
fn column_counts_sums_lower_entries() {
    let col_ptr = [0, 1, 3];
    let row_idx = [0, 0, 1];
    let q = [1, 0];
    assert_eq!(
        SymbolicAnalysis::column_counts(2, &col_ptr, &row_idx, &q),
        (1, 3)
    );
}

/// [Symbolic] sorted insertion keeps the list sorted and unique
///
/// **Given** the sorted list [1, 3]
/// **When** 2 is inserted, then the duplicate 3
/// **Then** the list is [1, 2, 3] both times
///
/// **Mutation coverage**
/// - `src/solver/splice_solver/symbolic.rs` - `insert_sorted`
///   (kills the `()` FnValue replacement)
///
/// **Characterization**
/// - Insert keeps the list sorted and ignores a duplicate.
///
/// Tags: [contract,solver]
#[test]
fn insert_sorted_keeps_sorted_unique() {
    let mut list = vec![1, 3];
    insert_sorted(&mut list, 2);
    assert_eq!(list, vec![1, 2, 3]);
    insert_sorted(&mut list, 3);
    assert_eq!(list, vec![1, 2, 3]);
}

/// [Symbolic] AMD fill step links neighbors and recounts degrees
///
/// **Given** adjacency [[1,2,3],[0],[0,3],[2]] with node 3 eliminated and
/// inconsistent degree entries
/// **When** `amd_fill_step` eliminates node 0
/// **Then** it returns [1,2], makes 1 and 2 adjacent (no self-loops) and
/// sets degrees to the active neighbor counts
///
/// **Mutation coverage**
/// - `src/solver/splice_solver/symbolic.rs` - `amd_fill_step`
///   (kills the `vec![]`/`vec![0]`/`vec![1]` FnValue replacements, both
///   `delete !` on the eliminated filters and `+` -> `*` in the slice)
///
/// **Characterization**
/// - Neighbors returned, adjacency linked without self-loops, degrees recomputed from active nodes.
///
/// Tags: [contract,solver,numerical]
#[test]
fn amd_fill_step_links_neighbors() {
    let mut adjacency = vec![vec![1, 2, 3], vec![0], vec![0, 3], vec![2]];
    let mut degree = vec![3, 99, 99, 1];
    let eliminated = vec![false, false, false, true];
    let neighbors = amd_fill_step(&mut adjacency, &mut degree, &eliminated, 0);
    assert_eq!(neighbors, vec![1, 2]);
    assert_eq!(adjacency[1], vec![0, 2]);
    assert_eq!(adjacency[2], vec![0, 1, 3], "no self-loop from a bad slice");
    assert_eq!(degree[1], 2);
    assert_eq!(degree[2], 2, "eliminated node 3 is not an active neighbor");
}
