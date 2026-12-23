//! Block triangular form tests for the KLU-style solver.

use crate::solver::splice_klu::btf::{Btf, block_triangular_form};

/// The permuted pattern has no entry below its diagonal blocks.
fn is_block_upper(n: usize, columns: &[Vec<usize>], btf: &Btf) -> bool {
    let block_of = |index: usize| {
        btf.blocks
            .iter()
            .position(|&(start, end)| start <= index && index < end)
            .unwrap_or_default()
    };
    let mut col_pos = vec![0; n];
    btf.col_perm
        .iter()
        .enumerate()
        .for_each(|(new, &old)| col_pos[old] = new);
    let mut row_pos = vec![0; n];
    btf.row_perm
        .iter()
        .enumerate()
        .for_each(|(new, &old)| row_pos[old] = new);
    columns.iter().enumerate().all(|(col, rows)| {
        rows.iter()
            .all(|&row| block_of(row_pos[row]) <= block_of(col_pos[col]))
    })
}

/// Both permutations are bijections.
fn is_permutation(perm: &[usize]) -> bool {
    let mut sorted = perm.to_vec();
    sorted.sort_unstable();
    sorted == (0..perm.len()).collect::<Vec<_>>()
}

/// [BTF] A diagonal matrix splits into one block per variable
///
/// **Characterization**
/// - Diagonal: one block per variable, block-upper property, both permutations.
///
/// Tags: [invariant,solver]
#[test]
fn test_btf_diagonal_matrix() {
    // Given: a 5x5 diagonal pattern
    let columns: Vec<Vec<usize>> = (0..5).map(|i| vec![i]).collect();

    // When: the BTF is computed
    let btf = block_triangular_form(5, &columns);

    // Then: every variable is its own block
    assert_eq!(btf.block_count(), 5);
    assert!(is_block_upper(5, &columns, &btf));
    assert!(is_permutation(&btf.row_perm) && is_permutation(&btf.col_perm));
}

/// [BTF] A dense matrix stays one block
///
/// **Characterization**
/// - Dense matrix is irreducible: one block spanning all four.
///
/// Tags: [contract,solver]
#[test]
fn test_btf_dense_matrix() {
    // Given: a fully dense 4x4 pattern
    let columns = vec![vec![0, 1, 2, 3]; 4];

    // When: the BTF is computed
    let btf = block_triangular_form(4, &columns);

    // Then: it is irreducible
    assert_eq!(btf.block_count(), 1);
    assert_eq!(btf.blocks, vec![(0, 4)]);
}

/// [BTF] A block upper triangular matrix keeps its blocks
///
/// **Characterization**
/// - Block-upper input stays block upper after permutation; at least two blocks.
///
/// Tags: [invariant,solver]
#[test]
fn test_btf_block_upper_triangular() {
    // Given: [[A, B], [0, C]] - two dense 2x2 diagonal blocks and a
    // coupling entry from the first block into the second.
    let mut pattern: Vec<Vec<usize>> = vec![Vec::new(); 4];
    [(0, 0), (1, 0), (0, 1), (1, 1)]
        .iter()
        .chain([(0, 2), (1, 3)].iter())
        .chain([(2, 2), (3, 2), (2, 3), (3, 3)].iter())
        .for_each(|&(row, col)| pattern[col].push(row));

    // When: the BTF is computed
    let btf = block_triangular_form(4, &pattern);

    // Then: the permuted pattern is block upper triangular
    assert!(is_block_upper(4, &pattern, &btf));
    assert!(is_permutation(&btf.row_perm) && is_permutation(&btf.col_perm));
    assert!(btf.block_count() >= 2);
}

/// [BTF] Disconnected sub-circuits permute to separate blocks
///
/// **Characterization**
/// - Two disconnected groups give exactly two blocks, permuted block-upper.
///
/// Tags: [invariant,solver]
#[test]
fn test_btf_disconnected_groups() {
    // Given: two disconnected conductor groups (0-1-2 and 3-4) in the
    // MNA pattern: a resistor between a and b stamps rows/cols a and b.
    let n = 5;
    let mut pattern: Vec<Vec<usize>> = vec![Vec::new(); n];
    [(0, 1), (1, 2), (3, 4)].iter().for_each(|&(a, b)| {
        pattern[a].push(a);
        pattern[a].push(b);
        pattern[b].push(a);
        pattern[b].push(b);
    });

    // When: the BTF is computed
    let btf = block_triangular_form(n, &pattern);

    // Then: each connected group is one block
    assert!(is_permutation(&btf.row_perm) && is_permutation(&btf.col_perm));
    assert!(is_block_upper(n, &pattern, &btf));
    assert_eq!(btf.block_count(), 2);
}

/// [BTF] A structurally singular pattern falls back to one block
///
/// **Characterization**
/// - Structurally singular pattern falls back to identity permutations and one block.
///
/// Tags: [contract,solver,boundary]
#[test]
fn test_btf_singular_pattern() {
    // Given: a pattern with an empty column
    let columns = vec![vec![0], vec![], vec![1, 2], vec![2]];

    // When: the BTF is computed
    let btf = block_triangular_form(4, &columns);

    // Then: identity permutation, one block (the numeric phase reports it)
    assert_eq!(btf.block_count(), 1);
    assert_eq!(btf.col_perm, vec![0, 1, 2, 3]);
    assert_eq!(btf.row_perm, vec![0, 1, 2, 3]);
}
