use crate::solver::{SolverSelectionStrategy, SolverSelector};

/// Automatic Solver Selection Test
///
/// **Given** a SolverSelector with Automatic strategy
/// **When** select_solver is called for sizes 5, 50, and 200
/// **Then** all selections succeed (Ok result)
#[test]
fn test_automatic_solver_selection() {
    // Given: selector with Automatic strategy
    let selector = SolverSelector::new(SolverSelectionStrategy::Automatic);

    // When: solvers selected for different sizes
    // Then: all selections succeed
    assert!(selector.select_solver(5).is_ok());
    assert!(selector.select_solver(50).is_ok());
    assert!(selector.select_solver(200).is_ok());
}

/// Hybrid Solver Selection Test
///
/// **Given** a SolverSelector with Hybrid strategy
/// **When** select_solver is called for sizes 5 and 200
/// **Then** all selections succeed (Ok result)
#[test]
fn test_hybrid_solver_selection() {
    // Given: selector with Hybrid strategy
    let selector = SolverSelector::new(SolverSelectionStrategy::Hybrid);

    // When: solvers selected for different sizes
    // Then: all selections succeed
    assert!(selector.select_solver(5).is_ok());
    assert!(selector.select_solver(200).is_ok());
}

/// Custom Threshold Solver Selection Test
///
/// **Given** a SolverSelector with Hybrid strategy and custom threshold 20
/// **When** select_solver is called for sizes 10 and 30
/// **Then** all selections succeed (Ok result)
#[test]
fn test_custom_threshold() {
    // Given: selector with custom threshold
    let selector = SolverSelector::with_threshold(
        SolverSelectionStrategy::Hybrid,
        20, // Custom threshold
    );

    // When: solvers selected with custom threshold
    // Then: all selections succeed
    assert!(selector.select_solver(10).is_ok());
    assert!(selector.select_solver(30).is_ok());
}

/// Solver Recommendation Test
///
/// **Given** a SolverSelector with Automatic strategy
/// **When** recommend_solver is called for sizes 5, 50, and 200
/// **Then** recommendations match expected solver names:
///   - Size 5: NalgebraSolver (best for very small circuits)
///   - Size 50: FaerSparseSolver (best for small-medium circuits)
///   - Size 200: FaerSparseSolver (best for large circuits)
#[test]
fn test_solver_recommendation() {
    // Given: selector with Automatic strategy
    let selector = SolverSelector::new(SolverSelectionStrategy::Automatic);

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
