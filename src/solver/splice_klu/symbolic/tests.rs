//! Unit tests for the symbolic analysis internals.

use super::*;

use crate::solver::splice_klu::amd::block_orderings;
use crate::solver::splice_klu::btf::Btf;
use crate::solver::splice_klu::btf::block_triangular_form;

/// Full symbolic pipeline of a pattern.
fn symbolic_of(pattern: &[Vec<usize>]) -> Symbolic {
    let n = pattern.len();
    let btf = block_triangular_form(n, pattern);
    let orderings = block_orderings(&btf, pattern);
    analyze(n, pattern, &btf, &orderings)
}

/// [Symbolic] A dense pair has one extra leading row
///
/// **Given** lower lists [3, 1, 2] and [1, 2] at k = 2, plus three broken
/// variants: wrong leading row, wrong length, wrong tail
/// **When** `is_dense_pair` is called
/// **Then** only the exact continuation is true
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/symbolic.rs` - `is_dense_pair`
///   (kills the true/false replacements and every `==`/`&&`/`+` mutation:
///   each clause must hold for the pair to continue)
#[test]
fn is_dense_pair_requires_exact_continuation() {
    assert!(is_dense_pair(&[3, 1, 2], &[1, 2], 2));
    assert!(!is_dense_pair(&[4, 1, 2], &[1, 2], 2));
    assert!(!is_dense_pair(&[3, 1, 2], &[2], 2));
    assert!(!is_dense_pair(&[3, 1, 4], &[1, 2], 2));
}

/// [Symbolic] Insertion keeps the list sorted and unique
///
/// **Given** the sorted list [1, 3]
/// **When** `insert_sorted` inserts 2, then 3, then 0
/// **Then** the list is [0, 1, 2, 3]
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/symbolic.rs` - `insert_sorted`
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

/// [Symbolic] Structural elimination produces the exact L/U patterns
///
/// **Given** the permuted pattern [[0,1,2],[0,1,2,3],[0,2],[0,3]]
/// **When** `elimination_patterns` is called
/// **Then** lower is [[1,2],[2,3],[3],[]] and upper is
/// [[],[0],[0,1],[0,2]] (the fill 0->1 at k = 1 turns into upper[2])
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/symbolic.rs` - `elimination_patterns`
///   (kills the tuple replacements, `row > k`/`row < k` comparisons and the
///   clique insertion: the fill row must be added exactly once)
#[test]
fn elimination_patterns_exact_fill() {
    let permuted = vec![
        vec![0, 1, 2],
        vec![0, 1, 2, 3],
        vec![0, 2],
        vec![0, 3],
    ];
    assert_eq!(
        elimination_patterns(4, &permuted),
        (
            vec![vec![1, 2], vec![2, 3], vec![3], vec![]],
            vec![vec![], vec![0], vec![0, 1], vec![0, 2]],
        )
    );
}

/// [Symbolic] The etree parent is the next shared row
///
/// **Given** columns [[0,1],[1,2],[2]]
/// **When** `column_etree` is called
/// **Then** parent is exactly [1, 2, MAX]: column 0 shares row 1 with 1,
/// column 1 shares row 2 with 2, column 2 has no later column
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/symbolic.rs` - `column_etree`
///   (kills the empty/[0]/[1] replacements and `row > k` comparisons:
///   only strictly later columns are parents)
#[test]
fn column_etree_exact_parents() {
    let columns = vec![vec![0, 1], vec![1, 2], vec![2]];
    assert_eq!(column_etree(3, &columns), vec![1, 2, usize::MAX]);
}

/// [Symbolic] A tiny BTF block is always one dense supernode
///
/// **Given** the tridiagonal 3x3 pattern
/// **When** `analyze` runs
/// **Then** there is exactly one supernode (0,3) with rows [0,1,2],
/// parent [1,2,MAX], counts [2,2,1] and nnz 9
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/symbolic.rs` - `analyze`
///   (kills `block_end - start <= DENSE_BLOCK_THRESHOLD` -> `>`: a small
///   block must be forced into one panel even when the pair test fails)
#[test]
fn analyze_forces_tiny_blocks_dense() {
    let pattern = vec![vec![0, 1], vec![0, 1, 2], vec![1, 2]];
    let symbolic = symbolic_of(&pattern);
    assert_eq!(symbolic.parent, vec![1, 2, usize::MAX]);
    assert_eq!(symbolic.column_counts, vec![2, 2, 1]);
    assert_eq!(symbolic.supernodes.len(), 1);
    assert_eq!(symbolic.supernodes[0].columns, (0, 3));
    assert_eq!(symbolic.supernodes[0].rows, vec![0, 1, 2]);
    assert_eq!(symbolic.nnz(), 9);
}

/// [Symbolic] A banded block only merges where the threshold forces it
///
/// **Given** the tridiagonal 5x5 pattern (one BTF block of size 5)
/// **When** `analyze` runs
/// **Then** the first column is its own panel (0,1) rows [0,1] and the
/// remaining four columns are forced into (1,5) rows [0,1,2,3,4]; counts
/// are [2,2,2,2,1] and nnz 22
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/symbolic.rs` - `analyze`
///   (kills the `&&` -> `||` conditions and `end < n`/`end < block_end`
///   comparisons: a non-dense pair must stop the merge, the panel must not
///   run past its block, and the size threshold decides the forced tail)
#[test]
fn analyze_banded_block_stays_fundamental() {
    let n = 5;
    let pattern: Vec<Vec<usize>> = (0..n)
        .map(|k| {
            let mut rows = vec![k];
            if k + 1 < n {
                rows.push(k + 1);
            }
            if k > 0 {
                rows.push(k - 1);
            }
            rows.sort_unstable();
            rows
        })
        .collect();
    let symbolic = symbolic_of(&pattern);
    assert_eq!(symbolic.parent, vec![1, 2, 3, 4, usize::MAX]);
    assert_eq!(symbolic.column_counts, vec![2, 2, 2, 2, 1]);
    assert_eq!(
        symbolic.supernodes,
        vec![
            Supernode {
                columns: (0, 1),
                rows: vec![0, 1],
            },
            Supernode {
                columns: (1, 5),
                rows: vec![0, 1, 2, 3, 4],
            },
        ]
    );
    assert_eq!(symbolic.nnz(), 22);
}

/// [Symbolic] A dense chain merges into one supernode
///
/// **Given** a lower-triangular front with a closing entry (0,5) making the
/// matching graph strongly connected: column k holds rows k..5, column 5
/// holds rows 0 and 5
/// **When** `analyze` runs
/// **Then** one supernode (0,6) spans the block with rows [0..6] and nnz 36
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/symbolic.rs` - `analyze`
///   (kills `end += 1` -> `-=` and `end = start + 1` -> `*`/`-`: the panel
///   must grow by exactly one column per dense pair)
#[test]
fn analyze_dense_chain_merges() {
    let n = 6;
    let pattern: Vec<Vec<usize>> = (0..n)
        .map(|k| if k + 1 < n { (k..n).collect() } else { vec![0, k] })
        .collect();
    let symbolic = symbolic_of(&pattern);
    assert_eq!(symbolic.supernodes.len(), 1);
    assert_eq!(symbolic.supernodes[0].columns, (0, n));
    assert_eq!(symbolic.supernodes[0].rows, (0..n).collect::<Vec<_>>());
    assert_eq!(symbolic.nnz(), n * n);
}

/// [Symbolic] Start offsets index each block's slice of the permutations
///
/// **Given** a lone row 0 entry plus a dense 3x3 block on rows 1..4
/// **When** `analyze` runs
/// **Then** the permutations are the identity, parent is
/// [MAX,2,3,MAX], counts [1,3,2,1], two supernodes
/// [(0,1) rows [0], (1,4) rows [1,2,3]] and nnz 10
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/symbolic.rs` - `analyze`
///   (kills `start + local` -> `*`/`-`: the second block starts at 1, so
///   local index 1 must map to global 2)
#[test]
fn analyze_offsets_second_block() {
    let pattern = vec![
        vec![0],
        vec![1, 2, 3],
        vec![1, 2, 3],
        vec![1, 2, 3],
    ];
    let symbolic = symbolic_of(&pattern);
    assert_eq!(symbolic.col_perm, vec![0, 1, 2, 3]);
    assert_eq!(symbolic.row_perm, vec![0, 1, 2, 3]);
    assert_eq!(symbolic.parent, vec![usize::MAX, 2, 3, usize::MAX]);
    assert_eq!(symbolic.column_counts, vec![1, 3, 2, 1]);
    assert_eq!(symbolic.supernodes.len(), 2);
    assert_eq!(symbolic.supernodes[0].columns, (0, 1));
    assert_eq!(symbolic.supernodes[0].rows, vec![0]);
    assert_eq!(symbolic.supernodes[1].columns, (1, 4));
    assert_eq!(symbolic.supernodes[1].rows, vec![1, 2, 3]);
    assert_eq!(symbolic.nnz(), 10);
}

/// [Symbolic] Width and stored-entry helpers
///
/// **Given** a supernode with columns (2,5) and rows [0,1,2,3]
/// **When** `width` and `entries` are called
/// **Then** width is 3 and entries is 12
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/symbolic.rs` - `Supernode::width`
/// - `src/solver/splice_klu/symbolic.rs` - `Supernode::entries`
///   (kills the 0/1 replacements and the `-`/`*` mutations: width is the
///   column span and entries is width times row count)
#[test]
fn supernode_width_and_entries() {
    let sn = Supernode {
        columns: (2, 5),
        rows: vec![0, 1, 2, 3],
    };
    assert_eq!(sn.width(), 3);
    assert_eq!(sn.entries(), 12);
}

/// [Symbolic] The forced-dense tail test uses the block size, not the offset
///
/// **Given** a pattern with singleton blocks at 0 and 1 and a tridiagonal
/// block on 2..5 (block start 2, size 3)
/// **When** `analyze` runs
/// **Then** the third block is one panel (2,5) rows [2,3,4]: start + size = 5
/// would wrongly exceed the threshold
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/symbolic.rs` - `analyze`
///   (kills `block_end[start] - start <= DENSE_BLOCK_THRESHOLD` -> `+`:
///   the test is on the block size 3, not on end + start = 5)
#[test]
fn analyze_forced_dense_uses_block_size() {
    let pattern = vec![
        vec![0],
        vec![1],
        vec![2, 3],
        vec![2, 3, 4],
        vec![3, 4],
    ];
    let symbolic = symbolic_of(&pattern);
    assert_eq!(symbolic.supernodes.len(), 3);
    assert_eq!(symbolic.supernodes[2].columns, (2, 5));
    assert_eq!(symbolic.supernodes[2].rows, vec![2, 3, 4]);
}

/// [Symbolic] Panel merging stops at the end of its BTF block
///
/// **Given** a strictly lower-triangular 8x8 pattern (column k holds rows
/// k+1..8) and a hand-built BTF with blocks (0,6), (6,7), (7,8)
/// **When** `analyze` runs
/// **Then** the supernodes are exactly (0,6), (6,7), (7,8): the dense pair
/// (column 5 vs column 6) sits exactly at the block boundary
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/symbolic.rs` - `analyze`
///   (kills `end < block_end[start]` -> `<=`: column 6 belongs to the next
///   block and must not be merged into the first panel)
#[test]
fn analyze_stops_at_the_block_boundary() {
    let n = 8;
    let pattern: Vec<Vec<usize>> = (0..n).map(|k| (k + 1..n).collect()).collect();
    let btf = Btf {
        row_perm: (0..n).collect(),
        col_perm: (0..n).collect(),
        blocks: vec![(0, 6), (6, 7), (7, 8)],
    };
    let orderings = vec![vec![0, 1, 2, 3, 4, 5], vec![0], vec![0]];
    let symbolic = analyze(n, &pattern, &btf, &orderings);
    assert_eq!(symbolic.supernodes.len(), 3);
    assert_eq!(symbolic.supernodes[0].columns, (0, 6));
    assert_eq!(symbolic.supernodes[1].columns, (6, 7));
    assert_eq!(symbolic.supernodes[2].columns, (7, 8));
}
