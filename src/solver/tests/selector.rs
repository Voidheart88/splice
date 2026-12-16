use crate::solver::SolverSelector;

/// Solver Recommendation Test
///
/// **Given** a SolverSelector
/// **When** recommend_solver is called for sizes 5, 50, and 200
/// **Then** recommendations match expected solver names:
///   - Size 5: NalgebraSolver (best for very small circuits)
///   - Size 50: FaerSparseSolver (best for small-medium circuits)
///   - Size 200: FaerSparseSolver (best for large circuits)
#[test]
fn test_solver_recommendation() {
    // Given: default selector
    let selector = SolverSelector::new();

    // When: recommendations requested for different sizes
    // Then: correct solver names returned
    assert_eq!(
        selector.recommend_solver(5),
        "NalgebraSolver (best for very small circuits)"
    );

    assert_eq!(
        selector.recommend_solver(50),
        "FaerSparseSolver (best for small-medium circuits)"
    );

    assert_eq!(
        selector.recommend_solver(200),
        "FaerSparseSolver (best for large circuits)"
    );
}
