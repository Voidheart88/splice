//! Unit tests for the FaerSparse solver cache.

use super::*;

/// [FaerSparse] the index cache maps every pattern entry to its value slot
///
/// **Given** a 2x2 dense pattern
/// **When** `index_positions` builds the position map
/// **Then** each (row, col) maps to its column-major value index
///
/// **Mutation coverage**
/// - `src/solver/faer_sparse.rs` - `SparseCache::index_positions`
///   (kills the `HashMap::new()`/constant FnValue replacements and
///   `col + 1` -> `col * 1`)
///
/// **Characterization**
/// - Every pattern entry maps to its column-major value slot, checked exactly.
///
/// Tags: [contract,solver]
#[test]
fn index_positions_map_the_pattern() {
    let pattern = [(0usize, 0usize), (0, 1), (1, 0), (1, 1)];
    let cache = SparseCache::<f64>::build(2, pattern.into_iter()).expect("cache");
    assert_eq!(
        SparseCache::<f64>::index_positions(&cache.matrix),
        HashMap::from([((0, 0), 0), ((1, 0), 1), ((0, 1), 2), ((1, 1), 3)])
    );
}

/// [FaerSparse] refresh reports whether every triplet fit the pattern
///
/// **Given** a 2x2 cache
/// **When** `refresh` is called with in-pattern and out-of-pattern triplets
/// **Then** it returns true and false respectively
///
/// **Mutation coverage**
/// - `src/solver/faer_sparse.rs` - `SparseCache::refresh`
///   (kills the `bool` -> `false` FnValue replacement)
///
/// **Characterization**
/// - In-pattern triplets return true; an out-of-pattern triplet returns false.
///
/// Tags: [contract,solver,boundary]
#[test]
fn refresh_reports_fit() {
    let pattern = [(0usize, 0usize), (0, 1), (1, 0), (1, 1)];
    let mut cache = SparseCache::<f64>::build(2, pattern.into_iter()).expect("cache");
    assert!(cache.refresh(&[Triplet::new(0, 0, 1.0), Triplet::new(1, 1, 2.0)]));
    assert!(!cache.refresh(&[Triplet::new(2, 2, 1.0)]));
}
