//! Unit tests for the SpliceSolver pattern cache.

use super::*;

/// [SpliceSolver] cached keys match the triplet sequence exactly
///
/// **Given** a 2x2 pattern refreshed with one structure
/// **When** `matches_last` is asked about the same values, a reordered
/// sequence and a colliding entry
/// **Then** only the same structure matches (values may differ)
///
/// **Mutation coverage**
/// - `src/solver/splice_solver/mod.rs` - `SparsePattern<T>::matches_last`,
///   `SparsePattern<T>::rebuild_positions`
///   (kills `==` -> `!=` and `row * n + col` -> `row + n + col` /
///   `row / n + col`, which collide for distinct entries, and the `false`
///   FnValue)
///
/// **Characterization**
/// - Structure-only match: a changed value still matches, a reordered or colliding entry does not.
///
/// Tags: [contract,solver,numerical]
#[test]
fn pattern_cache_matches_last_structure() {
    let mut pattern =
        SparsePattern::<f64>::build(2, [(0, 0), (0, 1), (1, 0), (1, 1)].into_iter());
    pattern.refresh(&[(1, 0, 1.0)]);
    // Same structure with a different value: cached path applies.
    assert!(pattern.matches_last(&[(1, 0, 5.0)]));
    // Reordered structure: must not match.
    assert!(!pattern.matches_last(&[(0, 1, 1.0)]));
    // Colliding entry under a broken key formula: must not match.
    assert!(!pattern.matches_last(&[(0, 0, 1.0)]));
}
