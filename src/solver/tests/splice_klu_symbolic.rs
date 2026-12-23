//! Supernodal symbolic analysis tests for the KLU-style solver.

use crate::solver::splice_klu::amd::block_orderings;
use crate::solver::splice_klu::btf::block_triangular_form;
use crate::solver::splice_klu::symbolic::analyze;

/// Runs the full symbolic pipeline on a pattern.
fn symbolic_of(pattern: &[Vec<usize>]) -> crate::solver::splice_klu::symbolic::Symbolic {
    let n = pattern.len();
    let btf = block_triangular_form(n, pattern);
    let orderings = block_orderings(&btf, pattern);
    analyze(n, pattern, &btf, &orderings)
}

/// [Symbolic] A diagonal matrix keeps one-entry supernodes
///
/// **Characterization**
/// - Diagonal: counts [1,1,1], no etree parents, one supernode per column, nnz 3.
///
/// Tags: [contract,solver,numerical]
#[test]
fn test_symbolic_diagonal() {
    // Given: a 3x3 diagonal pattern
    let pattern: Vec<Vec<usize>> = (0..3).map(|i| vec![i]).collect();

    // When: the symbolic analysis runs
    let symbolic = symbolic_of(&pattern);

    // Then: no fill, no etree parents, one supernode per column
    assert_eq!(symbolic.column_counts, vec![1, 1, 1]);
    assert!(symbolic.parent.iter().all(|&p| p == usize::MAX));
    assert_eq!(symbolic.supernodes.len(), 3);
    assert_eq!(symbolic.nnz(), 3);
}

/// [Symbolic] A dense 2x2 matrix is one supernode with a full panel
///
/// **Characterization**
/// - Dense 2x2: etree parent chain, one panel with both rows, nnz 4 (L 3 + U 1).
///
/// Tags: [contract,solver,numerical]
#[test]
fn test_symbolic_dense_2x2() {
    // Given: a fully dense 2x2 pattern
    let pattern = vec![vec![0, 1], vec![0, 1]];

    // When: the symbolic analysis runs
    let symbolic = symbolic_of(&pattern);

    // Then: the etree links the columns and one panel holds L and U
    assert_eq!(symbolic.parent, vec![1, usize::MAX]);
    assert_eq!(symbolic.column_counts, vec![2, 1]);
    assert_eq!(symbolic.supernodes.len(), 1);
    assert_eq!(symbolic.supernodes[0].columns, (0, 2));
    assert_eq!(symbolic.supernodes[0].rows, vec![0, 1]);
    // L: (0,0), (1,0), (1,1) and U: (0,1).
    assert_eq!(symbolic.nnz(), 4);
}

/// [Symbolic] Two dense blocks stay separate panels after BTF and ordering
///
/// **Characterization**
/// - Two disconnected blocks stay separate width-2 panels, nnz 8.
///
/// Tags: [contract,solver,numerical]
#[test]
fn test_symbolic_two_dense_blocks() {
    // Given: two disconnected dense 2x2 blocks
    let pattern = vec![vec![0, 1], vec![0, 1], vec![2, 3], vec![2, 3]];

    // When: the symbolic analysis runs
    let symbolic = symbolic_of(&pattern);

    // Then: one supernode per block, panel entries only inside the blocks
    assert_eq!(symbolic.supernodes.len(), 2);
    symbolic
        .supernodes
        .iter()
        .for_each(|supernode| assert_eq!(supernode.width(), 2));
    // Two 2x2 dense blocks: each stores L (3) + U (1).
    assert_eq!(symbolic.nnz(), 8);
}
