//! Minimum-degree ordering tests for the KLU-style solver.

use crate::solver::splice_klu::amd::{block_orderings, minimum_degree_order};
use crate::solver::splice_klu::btf::block_triangular_form;

/// A valid ordering is a permutation.
fn is_permutation(perm: &[usize]) -> bool {
    let mut sorted = perm.to_vec();
    sorted.sort_unstable();
    sorted == (0..perm.len()).collect::<Vec<_>>()
}

/// [AMD] A star eliminates its leaves first and the center last
///
/// **Characterization**
/// - Star: result is a permutation and the center is eliminated last.
///
/// Tags: [invariant,solver]
#[test]
fn test_md_star_center_last() {
    // Given: a star with center 4
    let adjacency = vec![vec![4], vec![4], vec![4], vec![4], vec![0, 1, 2, 3]];

    // When: the minimum-degree order is computed
    let order = minimum_degree_order(5, &adjacency);

    // Then: it is a permutation and the center comes last
    assert!(is_permutation(&order));
    assert_eq!(order[4], 4);
}

/// [AMD] A path eliminates an endpoint first
///
/// **Characterization**
/// - Path: result is a permutation and a degree-1 endpoint comes first.
///
/// Tags: [invariant,solver]
#[test]
fn test_md_path_endpoint_first() {
    // Given: the path 0-1-2-3-4
    let adjacency = vec![vec![1], vec![0, 2], vec![1, 3], vec![2, 4], vec![3]];

    // When: the minimum-degree order is computed
    let order = minimum_degree_order(5, &adjacency);

    // Then: an endpoint (degree 1) goes first
    assert!(is_permutation(&order));
    assert!(order[0] == 0 || order[0] == 4);
}

/// [AMD] A diagonal pattern keeps the natural order
///
/// **Characterization**
/// - No edges: ties keep index order, so the order is exactly [0,1,2,3].
///
/// Tags: [contract,solver,boundary]
#[test]
fn test_md_diagonal() {
    // Given: no edges at all
    let adjacency: Vec<Vec<usize>> = (0..4).map(|_| Vec::new()).collect();

    // When: the minimum-degree order is computed
    let order = minimum_degree_order(4, &adjacency);

    // Then: every node has degree 0 and ties keep the index order
    assert_eq!(order, vec![0, 1, 2, 3]);
}

/// [AMD] Every BTF block gets its own ordering
///
/// **Characterization**
/// - One valid permutation per BTF block; checks count and each permutation.
///
/// Tags: [invariant,solver]
#[test]
fn test_block_orderings_follow_the_blocks() {
    // Given: two disconnected conductor groups (0-1 and 2-3) - two blocks
    let n = 4;
    let mut pattern: Vec<Vec<usize>> = vec![Vec::new(); n];
    [(0, 1), (2, 3)].iter().for_each(|&(a, b)| {
        pattern[a].push(a);
        pattern[a].push(b);
        pattern[b].push(a);
        pattern[b].push(b);
    });
    let btf = block_triangular_form(n, &pattern);

    // When: the block orderings are computed
    let orderings = block_orderings(&btf, &pattern);

    // Then: one permutation per block, each of the block's size
    assert_eq!(orderings.len(), btf.block_count());
    orderings
        .iter()
        .for_each(|order| assert!(is_permutation(order)));
}
