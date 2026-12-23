//! Unit tests for the minimum-degree ordering internals.

use super::*;

use crate::solver::splice_klu::btf::Btf;

/// [AMD] A path eliminates in order from one endpoint
///
/// **Given** the path 0-1-2-3-4
/// **When** `minimum_degree_order` is called
/// **Then** the exact order is [0, 1, 2, 3, 4]
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/amd.rs` - `minimum_degree_order`
///   (kills the empty/[0]/[1] return replacements and the `!=` degree checks:
///   stale heap entries must be skipped, not accepted or replayed)
#[test]
fn minimum_degree_path_is_exact() {
    let adjacency = vec![vec![1], vec![0, 2], vec![1, 3], vec![2, 4], vec![3]];
    assert_eq!(minimum_degree_order(5, &adjacency), vec![0, 1, 2, 3, 4]);
}

/// [AMD] A star eliminates every leaf before the center
///
/// **Given** a star with center 3 and leaves 0, 1, 2
/// **When** `minimum_degree_order` is called
/// **Then** the exact order is [0, 1, 2, 3] (all leaves, then the center)
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/amd.rs` - `minimum_degree_order`
///   (kills `while order.len() < n` and the `eliminated || degree != len`
///   guard: the center has stale heap entries of degree 3 and 2 before its
///   final degree-0 entry, so a wrong guard either drops or duplicates it)
#[test]
fn minimum_degree_star_is_exact() {
    let adjacency = vec![vec![3], vec![3], vec![3], vec![0, 1, 2]];
    assert_eq!(minimum_degree_order(4, &adjacency), vec![0, 1, 2, 3]);
}

/// [AMD] Duplicate neighbours do not change the degree
///
/// **Given** a path 0-1-2 whose middle list repeats its neighbours
/// **When** `minimum_degree_order` is called
/// **Then** the order is the plain path order [0, 1, 2]
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/amd.rs` - `minimum_degree_order`
///   (kills `b != a`: the fill step must not insert a node as its own
///   neighbour, which only shows when the pivot has repeated neighbours)
#[test]
fn minimum_degree_ignores_duplicate_neighbours() {
    let adjacency = vec![vec![1, 1], vec![0, 0, 2, 2], vec![1, 1]];
    assert_eq!(minimum_degree_order(3, &adjacency), vec![0, 1, 2]);
}

/// [AMD] Insertion keeps the list sorted and unique
///
/// **Given** the sorted list [1, 3]
/// **When** `insert_sorted` inserts 2, then 3, then 0
/// **Then** the list is [0, 1, 2, 3]
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/amd.rs` - `insert_sorted`
///   (kills the no-op replacement: every insertion must land in order and a
///   duplicate must not be added)
#[test]
fn insert_sorted_keeps_order_and_uniqueness() {
    let mut list = vec![1, 3];
    insert_sorted(&mut list, 2);
    insert_sorted(&mut list, 3);
    insert_sorted(&mut list, 0);
    assert_eq!(list, vec![0, 1, 2, 3]);
}

/// [AMD] Block orderings follow every BTF block
///
/// **Given** a diagonal 3x3 pattern (three one-node blocks)
/// **When** `block_orderings` is called
/// **Then** one ordering per block, each the single local index 0
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/amd.rs` - `block_orderings`
///   (kills the empty/[[]]/[[0]]/[[1]] return replacements: the result must
///   have exactly one entry per block)
#[test]
fn block_orderings_diagonal() {
    let columns: Vec<Vec<usize>> = (0..3).map(|i| vec![i]).collect();
    let btf = crate::solver::splice_klu::btf::block_triangular_form(3, &columns);
    assert_eq!(block_orderings(&btf, &columns), vec![vec![0], vec![0], vec![0]]);
}

/// [AMD] Cross-block entries are ignored, same-block entries become edges
///
/// **Given** two blocks [0,1) and [1,4), a cross-block entry (row 3, col 0)
/// and same-block entries (row 2, col 1) and (row 3, col 1)
/// **When** `block_orderings` is called
/// **Then** only the same-block edges shape block 1: its star center 0
/// (local) orders leaf 1 first, then 0, then 2, and block 0 stays [0]
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/amd.rs` - `block_orderings`
///   (kills `block_of[new_row] != block` -> `==` and both `index - start`
///   terms: a cross-block entry or a wrong local index breaks the block
///   adjacency, and the exact order [1, 0, 2] changes or panics)
#[test]
fn block_orderings_keeps_blocks_separate() {
    // Columns: col0 -> rows 0 (block 0) and 3 (block 1); col1 -> rows 2 and 3;
    // col2 -> row 2; col3 -> row 3.
    let columns = vec![vec![0, 3], vec![2, 3], vec![2], vec![3]];
    let btf = Btf {
        row_perm: vec![0, 1, 2, 3],
        col_perm: vec![0, 1, 2, 3],
        blocks: vec![(0, 1), (1, 4)],
    };
    // Block 1 local edges: 1-2 and 1-3 (from col1 -> rows 2, 3), 2-2 and
    // 3-3 are self entries. Degrees: 1 -> 2, 2 -> 1, 3 -> 1.
    assert_eq!(block_orderings(&btf, &columns), vec![vec![0], vec![1, 0, 2]]);
}

/// [AMD] A stale heap entry is skipped, not eliminated twice
///
/// **Given** the 5-cycle 0-1-3-2-4-0 (adjacency [[1,4],[0,3],[3,4],[1,2],
/// [0,2]])
/// **When** `minimum_degree_order` is called
/// **Then** the exact order is [0, 1, 2, 3, 4] with no repeated node
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/amd.rs` - `minimum_degree_order`
///   (kills `eliminated || degree != len` -> `&&`: node 1 has a second heap
///   entry with its old degree after it was eliminated, and the `&&` guard
///   accepts it and emits 1 twice)
#[test]
fn minimum_degree_skips_stale_entries() {
    let adjacency = vec![
        vec![1, 4],
        vec![0, 3],
        vec![3, 4],
        vec![1, 2],
        vec![0, 2],
    ];
    assert_eq!(minimum_degree_order(5, &adjacency), vec![0, 1, 2, 3, 4]);
}
