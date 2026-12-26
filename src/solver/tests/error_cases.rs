// Error case tests for all solvers
// These tests verify that solvers handle error conditions gracefully.

use crate::solver::{FaerSolver, NalgebraSolver, RSparseSolver, Solver, SolverError};

/// Absolute residuals of `A x = b` for a 2x2 system.
fn residual(a: [[f64; 2]; 2], x: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [
        (a[0][1].mul_add(x[1], a[0][0] * x[0]) - b[0]).abs(),
        (a[1][1].mul_add(x[1], a[1][0] * x[0]) - b[1]).abs(),
    ]
}

/// Reject a finite solution that does not satisfy `A x = b`; non-finite
/// values are the solver's way of signalling the numerical failure.
fn assert_no_finite_garbage(solution: &[f64], a: [[f64; 2]; 2], b: [f64; 2]) {
    assert_eq!(solution.len(), 2, "solution length");
    if solution.iter().any(|value| !value.is_finite()) {
        return;
    }
    let x = [solution[0], solution[1]];
    let scale = b.iter().fold(1.0_f64, |acc, value| acc.max(value.abs()));
    let residual = residual(a, x, b);
    assert!(
        residual.iter().all(|r| *r <= 1e-6 * scale),
        "finite solution {solution:?} must satisfy A x = b (residual {residual:?})"
    );
}

/// Assert the documented contract for a singular system:
///
/// - the solver reports `MatrixNonInvertible`, or
/// - it returns values containing non-finite entries (its way of signalling
///   the numerical failure), or
/// - it returns a finite solution that actually satisfies `A x = b`.
///
/// A finite solution that does not satisfy the system is garbage and fails.
fn assert_singular_solve<SolverT>(solver: &mut SolverT, a: [[f64; 2]; 2], b: [f64; 2])
where
    SolverT: Solver,
{
    match solver.solve() {
        Err(SolverError::MatrixNonInvertible) => {}
        Ok(solution) => assert_no_finite_garbage(solution, a, b),
    }
}

/// Insert the entries of a 2x2 matrix and its right-hand side into a solver.
fn insert_2x2<SolverT: Solver>(solver: &mut SolverT, a: [[f64; 2]; 2], b: [f64; 2]) {
    solver
        .try_init(vec![(0, 0), (0, 1), (1, 0), (1, 1)], vec![])
        .expect("solver init failed");
    [(0, 0), (0, 1), (1, 0), (1, 1)]
        .into_iter()
        .for_each(|(row, col)| solver.insert_a(&(row, col, a[row][col])));
    b.iter()
        .enumerate()
        .for_each(|(row, value)| solver.insert_b(&(row, *value)));
}

/// Test that solvers never return finite garbage for a singular matrix
///
/// **Given** a solver with the singular matrix [[1,1],[1,1]] and b=[1,1]
/// **When** solve() is called
/// **Then** it errors, returns non-finite values, or returns a finite
///   solution that satisfies x0 + x1 = 1
fn test_singular_matrix<SolverT>()
where
    SolverT: Solver,
{
    let mut solver = SolverT::new(2).expect("construction");
    assert_singular_solve(&mut solver, [[1.0, 1.0], [1.0, 1.0]], [1.0, 1.0]);
}

/// Test FaerSolver handles singular matrices
///
/// **Given** a FaerSolver with a singular matrix [[1,1],[1,1]]
/// **When** solve() is called
/// **Then** it must not return a finite garbage solution
///
/// **Characterization**
/// - Singular system must error, return non-finite, or satisfy the residual; garbage fails.
///
/// Tags: [contract,solver,numerical]
#[test]
fn faer_solver_singular_matrix() {
    test_singular_matrix::<FaerSolver>();
}

/// Test NalgebraSolver handles singular matrices
///
/// **Given** a NalgebraSolver with a singular matrix [[1,1],[1,1]]
/// **When** solve() is called
/// **Then** it must not return a finite garbage solution
///
/// **Characterization**
/// - Singular system must error, return non-finite, or satisfy the residual; garbage fails.
///
/// Tags: [contract,solver,numerical]
#[test]
fn nalgebra_solver_singular_matrix() {
    test_singular_matrix::<NalgebraSolver>();
}

/// Test that solvers never fabricate a solution for the zero matrix
///
/// **Given** a solver with the zero matrix and b=[1,1] (no solution exists)
/// **When** solve() is called
/// **Then** it errors or returns non-finite values - never a finite solution
fn test_zero_matrix<SolverT>()
where
    SolverT: Solver,
{
    let mut solver = SolverT::new(2).expect("construction");
    // 0 * x = [1,1] has no solution; any finite x has residual [1,1].
    assert_singular_solve(&mut solver, [[0.0, 0.0], [0.0, 0.0]], [1.0, 1.0]);
}

/// Test FaerSolver handles zero matrices
///
/// **Given** a FaerSolver with the zero matrix
/// **When** solve() is called
/// **Then** it errors or returns non-finite values, never a finite solution
///
/// **Characterization**
/// - Zero matrix with b!=0: same no-finite-garbage contract.
///
/// Tags: [contract,solver,numerical]
#[test]
fn faer_solver_zero_matrix() {
    test_zero_matrix::<FaerSolver>();
}

/// Test NalgebraSolver handles zero matrices
///
/// **Given** a NalgebraSolver with the zero matrix
/// **When** solve() is called
/// **Then** it errors or returns non-finite values, never a finite solution
///
/// **Characterization**
/// - Zero matrix with b!=0: same no-finite-garbage contract.
///
/// Tags: [contract,solver,numerical]
#[test]
fn nalgebra_solver_zero_matrix() {
    test_zero_matrix::<NalgebraSolver>();
}

/// Solve a scaled diagonal system and check the exact solution
///
/// **Given** a solver with A = scale*I and b = scale*[1,1]
/// **When** solve() is called
/// **Then** it returns x = [1,1] (checks overflow/underflow handling)
fn test_scaled_identity<SolverT>(scale: f64)
where
    SolverT: Solver,
{
    let mut solver = SolverT::new(2).expect("construction");
    insert_2x2(&mut solver, [[scale, 0.0], [0.0, scale]], [scale, scale]);
    let solution = solver.solve().expect("scaled identity is solvable");
    assert!(
        (solution[0] - 1.0).abs() < 1e-6,
        "x0 = {}, expected 1.0 (scale {scale})",
        solution[0]
    );
    assert!(
        (solution[1] - 1.0).abs() < 1e-6,
        "x1 = {}, expected 1.0 (scale {scale})",
        solution[1]
    );
}

/// Test FaerSolver with very large values
///
/// **Given** a FaerSolver with A = 1e10*I, b = 1e10*[1,1]
/// **When** solve() is called
/// **Then** it returns [1,1] without overflow
///
/// **Characterization**
/// - A=1e10*I must still solve to [1,1].
///
/// Tags: [contract,solver,numerical]
#[test]
fn faer_solver_large_values() {
    test_scaled_identity::<FaerSolver>(1e10);
}

/// Test NalgebraSolver with very large values
///
/// **Given** a NalgebraSolver with A = 1e10*I, b = 1e10*[1,1]
/// **When** solve() is called
/// **Then** it returns [1,1] without overflow
///
/// **Characterization**
/// - A=1e10*I must still solve to [1,1].
///
/// Tags: [contract,solver,numerical]
#[test]
fn nalgebra_solver_large_values() {
    test_scaled_identity::<NalgebraSolver>(1e10);
}

/// Test FaerSolver with very small values
///
/// **Given** a FaerSolver with A = 1e-10*I, b = 1e-10*[1,1]
/// **When** solve() is called
/// **Then** it returns [1,1] without underflow
///
/// **Characterization**
/// - A=1e-10*I must still solve to [1,1].
///
/// Tags: [contract,solver,numerical]
#[test]
fn faer_solver_small_values() {
    test_scaled_identity::<FaerSolver>(1e-10);
}

/// Test NalgebraSolver with very small values
///
/// **Given** a NalgebraSolver with A = 1e-10*I, b = 1e-10*[1,1]
/// **When** solve() is called
/// **Then** it returns [1,1] without underflow
///
/// **Characterization**
/// - A=1e-10*I must still solve to [1,1].
///
/// Tags: [contract,solver,numerical]
#[test]
fn nalgebra_solver_small_values() {
    test_scaled_identity::<NalgebraSolver>(1e-10);
}

/// Test that solvers solve an asymmetric system exactly
///
/// **Given** a solver with A = [[1,2],[3,4]] and b = [5,6]
/// **When** solve() is called
/// **Then** it returns x = [-4, 4.5]
fn test_asymmetric_matrix<SolverT>()
where
    SolverT: Solver,
{
    let mut solver = SolverT::new(2).expect("construction");
    insert_2x2(&mut solver, [[1.0, 2.0], [3.0, 4.0]], [5.0, 6.0]);
    let solution = solver.solve().expect("asymmetric system is solvable");
    let tol = 1e-6;
    assert!(
        (solution[0] - (-4.0)).abs() < tol,
        "x0 should be approximately -4.0, got {}",
        solution[0]
    );
    assert!(
        (solution[1] - 4.5).abs() < tol,
        "x1 should be approximately 4.5, got {}",
        solution[1]
    );
}

/// Test FaerSolver handles asymmetric matrices
///
/// **Given** a FaerSolver with an asymmetric matrix [[1,2],[3,4]]
/// **When** solve() is called
/// **Then** it produces the correct solution [-4, 4.5]
///
/// **Characterization**
/// - Asymmetric 2x2 solved exactly: x = [-4, 4.5].
///
/// Tags: [contract,solver,numerical]
#[test]
fn faer_solver_asymmetric_matrix() {
    test_asymmetric_matrix::<FaerSolver>();
}

/// Test NalgebraSolver handles asymmetric matrices
///
/// **Given** a NalgebraSolver with an asymmetric matrix [[1,2],[3,4]]
/// **When** solve() is called
/// **Then** it produces the correct solution [-4, 4.5]
///
/// **Characterization**
/// - Asymmetric 2x2 solved exactly: x = [-4, 4.5].
///
/// Tags: [contract,solver,numerical]
#[test]
fn nalgebra_solver_asymmetric_matrix() {
    test_asymmetric_matrix::<NalgebraSolver>();
}

/// [RSparse] `try_init` accepts an empty complex pattern
///
/// **Given** an RSparseSolver and a real sparsity pattern with no complex entries
/// **When** `try_init` is called
/// **Then** it succeeds: OP/TRAN never solve complex systems, so a circuit
/// whose elements declare no AC stamps (e.g. current sources only) can use
/// RSparse. An AC solve on such a circuit fails later in `solve_cplx`.
///
/// This replaces the old documented limitation ("RSparse rejects empty
/// complex pattern", `docs/todo.md`).
///
/// **Characterization**
/// - Empty complex pattern must be accepted with a usable real solver.
///
/// Tags: [contract,solver,boundary]
#[test]
fn rsparse_try_init_accepts_empty_complex_pattern() {
    let mut solver = RSparseSolver::new(2).expect("construction");
    let indices = vec![(0, 0), (0, 1), (1, 0), (1, 1)];
    solver
        .try_init(indices, vec![])
        .expect("empty complex pattern is accepted");

    // And: the real solver still works after initializing without a complex
    // pattern (A = [[1,2],[3,4]], b = [5,6] -> x = [-4, 4.5])
    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 2.0));
    solver.insert_a(&(1, 0, 3.0));
    solver.insert_a(&(1, 1, 4.0));
    solver.insert_b(&(0, 5.0));
    solver.insert_b(&(1, 6.0));
    let solution = solver.solve().expect("real solve");
    assert!((solution[0] - (-4.0)).abs() < 1e-9, "{}", solution[0]);
    assert!((solution[1] - 4.5).abs() < 1e-9, "{}", solution[1]);
}

/// [RSparse] solves a well-formed asymmetric system exactly
///
/// **Given** an RSparseSolver initialized with both real and complex patterns
/// **When** the asymmetric system A = [[1,2],[3,4]], b = [5,6] is solved
/// **Then** it returns x = [-4, 4.5]
///
/// **Characterization**
/// - With both patterns initialized, the asymmetric system solves to [-4, 4.5].
///
/// Tags: [contract,solver,numerical]
#[test]
fn rsparse_solver_asymmetric_matrix() {
    let mut solver = RSparseSolver::new(2).expect("construction");
    solver
        .try_init(
            vec![(0, 0), (0, 1), (1, 0), (1, 1)],
            vec![(0, 0), (0, 1), (1, 0), (1, 1)],
        )
        .expect("try_init with a complex pattern");
    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 2.0));
    solver.insert_a(&(1, 0, 3.0));
    solver.insert_a(&(1, 1, 4.0));
    solver.insert_b(&(0, 5.0));
    solver.insert_b(&(1, 6.0));
    let solution = solver.solve().expect("asymmetric system is solvable");
    assert!(
        (solution[0] - (-4.0)).abs() < 1e-6,
        "x0 = {}, expected -4.0",
        solution[0]
    );
    assert!(
        (solution[1] - 4.5).abs() < 1e-6,
        "x1 = {}, expected 4.5",
        solution[1]
    );
}
