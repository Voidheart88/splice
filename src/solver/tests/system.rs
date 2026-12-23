//! Tests for the solver typestate and the pure `LinearSystem`.

use crate::solver::system::{LinearSystem, SolverState};
use crate::solver::{FaerSolver, Solver};

/// Residual of an exact solution is zero
///
/// **Given** the system `[[2, -1], [-1, 3]]·x = [5, 7]`
/// **When** the exact solution `x = [4.4, 3.8]` is evaluated
/// **Then** the residual norm is zero
///
/// **Characterization**
/// - Catches a wrong residual computation; the oracle evaluates the exact
///   solution of the stated system independently.
///
/// Tags: [invariant,linear-system,numerical]
#[test]
fn test_linear_system_residual_exact_solution() {
    // Given: a 2x2 system with a known solution
    let mut system = LinearSystem::new(2);
    system.stamp_a((0, 0, 2.0));
    system.stamp_a((0, 1, -1.0));
    system.stamp_a((1, 0, -1.0));
    system.stamp_a((1, 1, 3.0));
    system.stamp_b((0, 5.0));
    system.stamp_b((1, 7.0));

    // When: the exact solution is evaluated
    let residual = system.residual_norm(&[4.4, 3.8]);

    // Then: residual is (near) zero
    assert!(residual < 1e-12, "residual = {residual}");
}

/// Residual measures the distance to the solution
///
/// **Given** the system `2x = 4`
/// **When** the wrong solution `x = 3` is evaluated
/// **Then** the residual equals `|2·3 − 4| = 2`
///
/// **Characterization**
/// - Catches a wrong residual sign or scale; exact 0 and 2 oracles from
///   the 1x1 system 2x = 4.
///
/// Tags: [contract,linear-system,numerical]
#[test]
fn test_linear_system_residual_wrong_solution() {
    // Given: 1x1 system 2x = 4
    let mut system = LinearSystem::new(1);
    system.stamp_a((0, 0, 2.0));
    system.stamp_b((0, 4.0));

    // Then: exact solution has zero residual, x = 3 has residual 2
    assert_eq!(system.residual_norm(&[2.0]), 0.0);
    assert_eq!(system.residual_norm(&[3.0]), 2.0);
}

/// Mark/truncate restores a base system
///
/// **Given** a system with a base stamp and a mark
/// **When** extra stamps are appended and then truncated
/// **Then** only the base stamps remain
///
/// **Characterization**
/// - Catches truncate keeping too much or too little; exact prefix entries
///   asserted after mark/truncate.
///
/// Tags: [invariant,linear-system,boundary]
#[test]
fn test_linear_system_mark_truncate() {
    // Given: a base system
    let mut system = LinearSystem::new(2);
    system.stamp_a((0, 0, 1.0));
    system.stamp_b((0, 1.0));
    let mark = system.mark();

    // When: nonlinear stamps are appended
    system.stamp_a((1, 1, 2.0));
    system.stamp_b((1, 2.0));
    assert_eq!(system.a().len(), 2);
    assert_eq!(system.b().len(), 2);

    // And: truncated back to the mark
    system.truncate(mark);

    // Then: only the base stamps remain
    assert_eq!(system.a(), &[(0, 0, 1.0)]);
    assert_eq!(system.b(), &[(0, 1.0)]);
}

/// Typestate: a pattern-initialized solver solves an assembled system
///
/// **Given** a `SolverState` initialized with its sparsity pattern
/// **When** an assembled 1x1 system `2x = 4` is solved
/// **Then** the solution is `x = 2`
///
/// **Characterization**
/// - Catches a broken typestate handoff or solve; the 1x1 solution is
///   exact and independent of solver internals.
///
/// Tags: [integration,solver,numerical]
#[test]
fn test_solver_state_solves_after_pattern() {
    // Given: an initialized solver
    let backend = FaerSolver::new(1).expect("solver");
    let mut solver = SolverState::new(backend)
        .with_pattern(vec![(0, 0)], vec![])
        .expect("pattern");

    // And: a 1x1 system 2x = 4
    let mut system = LinearSystem::new(1);
    system.stamp_a((0, 0, 2.0));
    system.stamp_b((0, 4.0));

    // When: the system is solved
    let solution = solver.solve(&system).expect("solve");

    // Then: x = 2
    assert!((solution[0] - 2.0).abs() < 1e-12, "x = {}", solution[0]);
}
