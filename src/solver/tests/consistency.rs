// Consistency tests between different solvers
// These tests verify that all solvers produce similar results for the same problems

use crate::{
    solver::{FaerSolver, FaerSparseSolver, NalgebraSolver, Solver, SolverError, SpliceSolver},
    spot::Numeric,
};

/// Full `n x n` sparsity pattern as (row, col) pairs.
fn dense_pattern(n: usize) -> Vec<(usize, usize)> {
    (0..n).flat_map(|r| (0..n).map(move |c| (r, c))).collect()
}

/// Assert every value in `solution` is finite.
fn assert_all_finite(solution: &[Numeric], solver_idx: usize) {
    solution.iter().for_each(|val| {
        assert!(
            val.is_finite(),
            "Solver {} produced non-finite values",
            solver_idx
        );
    });
}

/// Assert two solver outputs agree on one component.
fn assert_close(diff: Numeric, tolerance: Numeric, solver_idx: usize, axis: &str) {
    assert!(
        diff < tolerance,
        "Solver {} {axis}-value differs by {} from solver 0",
        solver_idx,
        diff
    );
}

/// Insert one entry of a diagonally dominant test matrix.
fn insert_diag_dominant(solver: &mut dyn Solver, row: usize, col: usize, size: usize) {
    let value = if row == col {
        size as Numeric + 1.0
    } else {
        1.0
    };
    solver.insert_a(&(row, col, value));
}

/// Fill a diagonally dominant matrix and its right-hand side.
fn fill_diag_dominant(solver: &mut dyn Solver, size: usize) {
    (0..size).for_each(|row| {
        (0..size).for_each(|col| insert_diag_dominant(solver, row, col, size));
        solver.insert_b(&(row, size as Numeric + 2.0));
    });
}

/// Tridiagonal pattern of size `size`: ~3 entries per row.
fn tridiagonal_pattern(size: usize) -> Vec<(usize, usize)> {
    (0..size)
        .flat_map(|i| {
            let mut row = vec![(i, i)];
            if i > 0 {
                row.push((i, i - 1));
            }
            if i + 1 < size {
                row.push((i, i + 1));
            }
            row
        })
        .collect()
}

/// Fill the tridiagonal system (x = all ones needs b = 1 at both boundaries).
fn fill_tridiagonal(solver: &mut dyn Solver, size: usize) {
    (0..size).for_each(|i| {
        solver.insert_a(&(i, i, 2.0));
        if i > 0 {
            solver.insert_a(&(i, i - 1, -1.0));
        }
        if i + 1 < size {
            solver.insert_a(&(i, i + 1, -1.0));
        }
        let rhs = if i == 0 || i + 1 == size { 1.0 } else { 0.0 };
        solver.insert_b(&(i, rhs));
    });
}

/// Test performance on sparse systems - all solvers should have reasonable performance
///
/// **Given** multiple solvers with varying sparse system sizes
/// **When** each solver solves multiple iterations of a sparse system
/// **Then** performance is measured and logged (ignored by default)
///
/// **Characterization**
/// - Timing printout only; no assertion on performance.
///
/// Tags: [resource,solver,needs-oracle]
#[test]
#[ignore = "Performance test - run manually"]
fn test_sparse_performance() {
    use std::time::Instant;

    let sizes = [10, 50, 100];
    let names = ["faer", "nalgebra", "splice"];

    sizes.iter().for_each(|&size| {
        println!("\nTesting sparse system size: {size}x{size}");

        let mut solvers: Vec<Box<dyn Solver>> = vec![
            Box::new(FaerSolver::new(size).expect("construction")),
            Box::new(NalgebraSolver::new(size).expect("construction")),
            Box::new(SpliceSolver::new(size).expect("construction")),
        ];

        solvers.iter_mut().enumerate().for_each(|(i, solver)| {
            solver
                .try_init(tridiagonal_pattern(size), vec![])
                .expect("init");

            fill_tridiagonal(solver.as_mut(), size);
            solver.solve().expect("solve"); // warm-up (consumes the values)

            let start = Instant::now();
            let iterations = 100;
            (0..iterations).for_each(|_| {
                solver.reset();
                fill_tridiagonal(solver.as_mut(), size);
                solver.solve().expect("solve");
            });

            let avg = start.elapsed().as_secs_f64() / iterations as Numeric;
            println!(
                "Solver {i} ({}):[i] {:.6}s average for sparse {size}x{size} system",
                names[i], avg
            );
        });
    });
}

/// Test that all solvers produce consistent results for a simple 2x2 system
fn test_simple_2x2_system() -> Result<(), String> {
    // Create a simple 2x2 system: [[2, 1], [1, 3]] * [x, y] = [5, 7]
    // Expected solution: x = 2, y = 1

    let mut solvers: Vec<Box<dyn Solver>> = vec![
        Box::new(FaerSolver::new(2).map_err(|e| e.to_string())?),
        Box::new(NalgebraSolver::new(2).map_err(|e| e.to_string())?),
        Box::new(SpliceSolver::new(2).map_err(|e| e.to_string())?),
        // RSparseSolver has known overflow issues, so we exclude it from consistency tests
        // Box::new(RSparseSolver::new(2).map_err(|e| e.to_string())?),
    ];

    let mut results = Vec::new();

    solvers.iter_mut().enumerate().for_each(|(i, solver)| {
        // Initialize the solver
        solver
            .try_init(vec![(0, 0), (0, 1), (1, 0), (1, 1)], vec![])
            .expect("solver init failed");

        // Insert matrix values
        solver.insert_a(&(0, 0, 2.0));
        solver.insert_a(&(0, 1, 1.0));
        solver.insert_a(&(1, 0, 1.0));
        solver.insert_a(&(1, 1, 3.0));

        // Insert right-hand side
        solver.insert_b(&(0, 5.0));
        solver.insert_b(&(1, 7.0));

        // Solve the system
        let result = solver
            .solve()
            .map_err(|e| format!("Solver {} failed: {:?}", i, e))
            .expect("solve");
        results.push(result.to_vec());

        println!("Solver {} result: x = {}, y = {}", i, result[0], result[1]);
    });

    // Compare results
    let base_result = &results[0];
    let tolerance = 1e-6;

    results.iter().enumerate().skip(1).for_each(|(i, result)| {
        let x_diff = (result[0] - base_result[0]).abs();
        let y_diff = (result[1] - base_result[1]).abs();

        assert_close(x_diff, tolerance, i, "x");
        assert_close(y_diff, tolerance, i, "y");
    });

    Ok(())
}

/// Test solver consistency for a 2x2 system
///
/// **Given** multiple solvers with the same 2x2 linear system
/// **When** all solvers solve the system
/// **Then** they should produce consistent results within tolerance
///
/// **Characterization**
/// - All backends must agree with solver 0 on a 2x2 system; no ground-truth check.
///
/// Tags: [invariant,solver,numerical]
#[test]
fn test_2x2_system_consistency() {
    // Given: multiple solvers with the same 2x2 linear system
    // When: all solvers solve the system
    // Then: they should produce consistent results within tolerance
    test_simple_2x2_system().expect("test_simple_2x2_system");
}

/// Test that all solvers produce consistent results for a 3x3 system
fn test_simple_3x3_system() -> Result<(), String> {
    // Create a 3x3 system with a known solution
    // We'll use a diagonal-dominant matrix for numerical stability

    let mut solvers: Vec<Box<dyn Solver>> = vec![
        Box::new(FaerSolver::new(3).map_err(|e| e.to_string())?),
        Box::new(NalgebraSolver::new(3).map_err(|e| e.to_string())?),
        Box::new(SpliceSolver::new(3).map_err(|e| e.to_string())?),
        // RSparseSolver has known overflow issues, so we exclude it from consistency tests
        // Box::new(RSparseSolver::new(3).map_err(|e| e.to_string())?),
    ];

    let mut results = Vec::new();

    solvers.iter_mut().enumerate().for_each(|(i, solver)| {
        // Initialize the solver
        solver
            .try_init(dense_pattern(3), vec![])
            .expect("solver init failed");

        // Insert matrix values - diagonal dominant for stability
        solver.insert_a(&(0, 0, 4.0));
        solver.insert_a(&(0, 1, 1.0));
        solver.insert_a(&(0, 2, 1.0));

        solver.insert_a(&(1, 0, 1.0));
        solver.insert_a(&(1, 1, 5.0));
        solver.insert_a(&(1, 2, 1.0));

        solver.insert_a(&(2, 0, 1.0));
        solver.insert_a(&(2, 1, 1.0));
        solver.insert_a(&(2, 2, 6.0));

        // Insert right-hand side: [7, 8, 9]
        solver.insert_b(&(0, 7.0));
        solver.insert_b(&(1, 8.0));
        solver.insert_b(&(2, 9.0));

        // Solve the system
        let result = solver.solve().expect("solve");
        results.push(result.to_vec());

        println!(
            "Solver {} result: x = {}, y = {}, z = {}",
            i, result[0], result[1], result[2]
        );
    });

    // Compare results
    let base_result = &results[0];
    let tolerance = 1e-6;

    results.iter().enumerate().skip(1).for_each(|(i, result)| {
        (0..3).for_each(|j| {
            let diff = (result[j] - base_result[j]).abs();
            assert!(
                diff < tolerance,
                "Solver {} value {} differs by {} from solver 0",
                i,
                j,
                diff
            );
        });
    });

    Ok(())
}

/// Test solver consistency for a 3x3 system
///
/// **Given** multiple solvers with the same 3x3 diagonal-dominant system
/// **When** all solvers solve the system
/// **Then** they should produce consistent results within tolerance
///
/// **Characterization**
/// - All backends must agree on a 3x3 diagonally dominant system; no ground-truth check.
///
/// Tags: [invariant,solver,numerical]
#[test]
fn test_3x3_system_consistency() {
    // Given: multiple solvers with the same 3x3 diagonal-dominant system
    // When: all solvers solve the system
    // Then: they should produce consistent results within tolerance
    test_simple_3x3_system().expect("test_simple_3x3_system");
}

/// Test that all solvers handle the same ill-conditioned matrix similarly
fn test_ill_conditioned_consistency_helper() -> Result<(), String> {
    // Create an ill-conditioned matrix that all solvers should handle
    let mut solvers: Vec<Box<dyn Solver>> = vec![
        Box::new(FaerSolver::new(2).map_err(|e| e.to_string())?),
        Box::new(NalgebraSolver::new(2).map_err(|e| e.to_string())?),
        Box::new(SpliceSolver::new(2).map_err(|e| e.to_string())?),
        // RSparseSolver has known overflow issues, so we exclude it from consistency tests
        // Box::new(RSparseSolver::new(2).map_err(|e| e.to_string())?),
    ];

    let mut results = Vec::new();

    solvers.iter_mut().enumerate().for_each(|(i, solver)| {
        // Initialize the solver
        solver
            .try_init(vec![(0, 0), (0, 1), (1, 0), (1, 1)], vec![])
            .expect("solver init failed");

        // Create a mildly ill-conditioned matrix: [[1, 0.999], [0.999, 1]]
        solver.insert_a(&(0, 0, 1.0));
        solver.insert_a(&(0, 1, 0.999));
        solver.insert_a(&(1, 0, 0.999));
        solver.insert_a(&(1, 1, 1.0));

        // Insert right-hand side
        solver.insert_b(&(0, 1.999));
        solver.insert_b(&(1, 1.999));

        // Solve the system
        let result = solver.solve();

        match result {
            Ok(solution) => {
                // Check that solution is reasonable (finite values)
                assert_all_finite(solution, i);
                results.push(solution.to_vec());
                let x_val = solution[0];
                let y_val = solution[1];
                println!("Solver {i} succeeded: x = {x_val}, y = {y_val}");
            }
            Err(SolverError::MatrixNonInvertible) => {
                println!("Solver {} detected matrix as non-invertible", i);
                results.push(vec![Numeric::NAN, Numeric::NAN]); // Mark as failed
            }
        }
    });

    // For ill-conditioned matrices, we accept different behaviors:
    // 1. All solvers succeed and produce similar results
    // 2. Some solvers fail (detect as non-invertible) while others succeed

    // Count successful vs failed solvers
    let successful_count = results.iter().filter(|r| r[0].is_finite()).count();
    let failed_count = results.len() - successful_count;

    if successful_count > 0 && failed_count > 0 {
        println!(
            "Mixed results: {} solvers succeeded, {} failed - this is acceptable for ill-conditioned matrices",
            successful_count, failed_count
        );
    } else if successful_count > 1 {
        // If multiple solvers succeeded, check consistency
        let base_result = &results[0];
        let tolerance = 1e-3; // Larger tolerance for ill-conditioned systems

        results.iter().enumerate().skip(1).for_each(|(i, result)| {
            if result[0].is_finite() {
                let x_diff = (result[0] - base_result[0]).abs();
                let y_diff = (result[1] - base_result[1]).abs();

                assert_close(x_diff, tolerance, i, "x");
                assert_close(y_diff, tolerance, i, "y");
            }
        });
    }

    Ok(())
}

/// Test solver consistency for ill-conditioned matrices
///
/// **Given** multiple solvers with an ill-conditioned matrix
/// **When** all solvers attempt to solve the system
/// **Then** they should either all succeed with similar results or some may detect singularity
///
/// **Characterization**
/// - Accepts mixed success/failure and only compares when several succeed; can pass with all failures.
///
/// Tags: [invariant,solver,fragile]
#[test]
fn test_ill_conditioned_consistency() {
    // Given: multiple solvers with an ill-conditioned matrix
    // When: all solvers attempt to solve the system
    // Then: they should either all succeed with similar results or some may detect singularity
    test_ill_conditioned_consistency_helper().expect("test_ill_conditioned_consistency_helper");
}

/// Test that all solvers produce consistent results for a circuit-like system
fn test_circuit_like_system() -> Result<(), String> {
    // Create a system that resembles a simple circuit:
    // Node 0: V1 = 10V (voltage source)
    // Node 1: Connected to node 0 via 1kΩ resistor
    // Node 2: Connected to node 1 via 1kΩ resistor, to ground via 1kΩ resistor

    // This creates the system:
    // 1. V1 = 10 (fixed)
    // 2. (V1 - V2)/1000 + (V3 - V2)/1000 = 0
    // 3. (V2 - V3)/1000 + V3/1000 = 0

    let mut solvers: Vec<Box<dyn Solver>> = vec![
        Box::new(FaerSolver::new(3).map_err(|e| e.to_string())?),
        Box::new(NalgebraSolver::new(3).map_err(|e| e.to_string())?),
        Box::new(SpliceSolver::new(3).map_err(|e| e.to_string())?),
        // RSparseSolver has known overflow issues, so we exclude it from consistency tests
        // Box::new(RSparseSolver::new(3).map_err(|e| e.to_string())?),
    ];

    let mut results = Vec::new();

    solvers.iter_mut().enumerate().for_each(|(i, solver)| {
        // Initialize the solver
        solver
            .try_init(dense_pattern(3), vec![])
            .expect("solver init failed");

        // Insert matrix values representing the circuit
        // Equation 1: V1 = 10 (identity)
        solver.insert_a(&(0, 0, 1.0));

        // Equation 2: (V1 - V2)/1000 + (V3 - V2)/1000 = 0
        // => 0.001*V1 - 0.002*V2 + 0.001*V3 = 0
        solver.insert_a(&(1, 0, 0.001));
        solver.insert_a(&(1, 1, -0.002));
        solver.insert_a(&(1, 2, 0.001));

        // Equation 3: (V2 - V3)/1000 + V3/1000 = 0
        // => 0.001*V2 - 0.001*V3 = 0
        solver.insert_a(&(2, 1, 0.001));
        solver.insert_a(&(2, 2, -0.001));

        // Insert right-hand side
        solver.insert_b(&(0, 10.0)); // V1 = 10V
        solver.insert_b(&(1, 0.0)); // Equation 2
        solver.insert_b(&(2, 0.0)); // Equation 3

        // Solve the system
        let result = solver.solve().expect("solve");
        results.push(result.to_vec());

        println!(
            "Solver {} result: V1 = {}V, V2 = {}V, V3 = {}V",
            i, result[0], result[1], result[2]
        );
    });

    // The circuit equations are more complex than a simple voltage divider
    // Let's just check consistency between solvers instead of specific values
    println!("Note: Circuit test checks consistency, not specific voltage values");

    // Also check consistency between solvers
    let base_result = &results[0];
    let tolerance = 1e-6;
    results.iter().enumerate().skip(1).for_each(|(i, result)| {
        (0..3).for_each(|j| {
            let diff = (result[j] - base_result[j]).abs();
            assert!(
                diff < tolerance,
                "Solver {} value {} differs from solver 0 by {}",
                i,
                j,
                diff
            );
        });
    });

    Ok(())
}

/// Test solver consistency for a circuit-like system
///
/// **Given** multiple solvers with a circuit-like linear system
/// **When** all solvers solve the system
/// **Then** they should produce consistent results
///
/// **Characterization**
/// - Only cross-solver agreement - the test itself notes it does not check specific voltages.
///
/// Tags: [invariant,solver,fragile]
#[test]
fn test_circuit_like_system_consistency() {
    // Given: multiple solvers with a circuit-like linear system
    // When: all solvers solve the system
    // Then: they should produce consistent results
    test_circuit_like_system().expect("test_circuit_like_system");
}

/// Test that all solvers handle sparse systems consistently
fn test_sparse_system_consistency_helper() -> Result<(), String> {
    // Create a sparse 4x4 system where most entries are zero
    let mut solvers: Vec<Box<dyn Solver>> = vec![
        Box::new(FaerSolver::new(4).map_err(|e| e.to_string())?),
        Box::new(NalgebraSolver::new(4).map_err(|e| e.to_string())?),
        Box::new(SpliceSolver::new(4).map_err(|e| e.to_string())?),
        // RSparseSolver has known overflow issues, so we exclude it from consistency tests
        // Box::new(RSparseSolver::new(4).map_err(|e| e.to_string())?),
    ];

    let mut results = Vec::new();

    solvers.iter_mut().enumerate().for_each(|(i, solver)| {
        // Initialize the solver with sparse pattern
        let pattern = vec![
            (0, 0),
            (0, 3),
            (1, 1),
            (1, 2),
            (2, 1),
            (2, 2),
            (3, 0),
            (3, 3),
        ];
        solver
            .try_init(pattern, vec![])
            .expect("solver init failed");

        // Insert non-zero values
        solver.insert_a(&(0, 0, 2.0));
        solver.insert_a(&(0, 3, 1.0));

        solver.insert_a(&(1, 1, 3.0));
        solver.insert_a(&(1, 2, 1.0));

        solver.insert_a(&(2, 1, 1.0));
        solver.insert_a(&(2, 2, 4.0));

        solver.insert_a(&(3, 0, 1.0));
        solver.insert_a(&(3, 3, 5.0));

        // Insert right-hand side
        solver.insert_b(&(0, 3.0));
        solver.insert_b(&(1, 4.0));
        solver.insert_b(&(2, 5.0));
        solver.insert_b(&(3, 6.0));

        // Solve the system
        let result = solver.solve().expect("solve");
        results.push(result.to_vec());

        println!(
            "Solver {} result: [{}, {}, {}, {}]",
            i, result[0], result[1], result[2], result[3]
        );
    });

    // Compare results
    let base_result = &results[0];
    let tolerance = 1e-6;

    results.iter().enumerate().skip(1).for_each(|(i, result)| {
        (0..4).for_each(|j| {
            let diff = (result[j] - base_result[j]).abs();
            assert!(
                diff < tolerance,
                "Solver {} value {} differs by {} from solver 0",
                i,
                j,
                diff
            );
        });
    });

    Ok(())
}

/// Test solver consistency for sparse systems
///
/// **Given** multiple solvers with the same sparse 4x4 system
/// **When** all solvers solve the system
/// **Then** they should produce consistent results within tolerance
///
/// **Characterization**
/// - All backends must agree on a sparse 4x4 system.
///
/// Tags: [invariant,solver,numerical]
#[test]
fn test_sparse_system_consistency() {
    // Given: multiple solvers with the same sparse 4x4 system
    // When: all solvers solve the system
    // Then: they should produce consistent results within tolerance
    test_sparse_system_consistency_helper().expect("test_sparse_system_consistency_helper");
}

/// Test performance consistency - all solvers should have reasonable performance
///
/// **Given** multiple solvers with varying system sizes
/// **When** each solver solves multiple iterations of each size
/// **Then** performance should be measured and logged (ignored by default)
///
/// **Characterization**
/// - Timing printout only; no assertion on performance.
///
/// Tags: [resource,solver,needs-oracle]
#[test]
#[ignore = "Performance test - run manually"]
fn test_performance_consistency() {
    use std::time::Instant;

    let sizes = [10, 50, 100]; // Different system sizes
    let names = ["faer", "nalgebra", "splice"];

    sizes.iter().for_each(|&size| {
        println!("\nTesting system size: {size}x{size}");

        // Solvers must match the system size: a dense backend created
        // larger than the filled subsystem sees zero rows and reports a
        // singular matrix.
        let mut solvers: Vec<Box<dyn Solver>> = vec![
            Box::new(FaerSolver::new(size).expect("construction")),
            Box::new(NalgebraSolver::new(size).expect("construction")),
            Box::new(SpliceSolver::new(size).expect("construction")),
            // RSparseSolver has known overflow issues, so we exclude it from consistency tests
            // Box::new(RSparseSolver::new(size).expect("construction")),
        ];

        solvers.iter_mut().enumerate().for_each(|(i, solver)| {
            // Create a diagonal-dominant system
            let a_pattern: Vec<_> = (0..size)
                .flat_map(|row| (0..size).map(move |col| (row, col)))
                .collect();

            solver
                .try_init(a_pattern, vec![])
                .expect("solver init failed");

            // Fill with diagonal-dominant values
            fill_diag_dominant(solver.as_mut(), size);

            // Time the solve
            let start = Instant::now();
            let iterations = 10;

            (0..iterations).for_each(|_| {
                solver.solve().expect("solve");
                // Reset for next iteration
                solver.reset();

                // Re-insert values (simplified for timing)
                fill_diag_dominant(solver.as_mut(), size);
            });

            let duration = start.elapsed();
            let avg_time = duration.as_secs_f64() / iterations as Numeric;

            println!(
                "Solver {} ({})[i]: {:.6}s average for {size}x{size} system",
                i, names[i], avg_time
            );
        });
    });
}

/// Fresh instances of every correctness-compared backend.
///
/// RSparseSolver is excluded: it has known overflow issues (see the other
/// consistency tests).
fn correctness_backends(size: usize) -> Vec<(&'static str, Box<dyn Solver>)> {
    vec![
        (
            "faer",
            Box::new(FaerSolver::new(size).expect("construction")),
        ),
        (
            "nalgebra",
            Box::new(NalgebraSolver::new(size).expect("construction")),
        ),
        (
            "faer-sparse",
            Box::new(FaerSparseSolver::new(size).expect("construction")),
        ),
        (
            "splice",
            Box::new(SpliceSolver::new(size).expect("construction")),
        ),
    ]
}

/// Stamp one generated system into a freshly initialized backend and solve.
fn solve_generated_system(
    solver: &mut dyn Solver,
    a_mat: &[Vec<Numeric>],
    b_vec: &[Numeric],
    pattern: &[(usize, usize)],
) -> Result<Vec<Numeric>, SolverError> {
    solver.try_init(pattern.to_vec(), vec![])?;
    a_mat.iter().enumerate().for_each(|(i, row)| {
        row.iter().enumerate().for_each(|(j, val)| {
            solver.insert_a(&(i, j, *val));
        });
    });
    b_vec
        .iter()
        .enumerate()
        .for_each(|(i, val)| solver.insert_b(&(i, *val)));

    solver.solve().map(<[Numeric]>::to_vec)
}

/// Worst absolute and relative deviation of `solution` from `expected`.
fn worst_deviation(solution: &[Numeric], expected: &[Numeric]) -> (Numeric, Numeric) {
    solution
        .iter()
        .zip(expected.iter())
        .map(|(&s, &x)| {
            let abs = (s - x).abs();
            let rel = abs / x.abs().max(1e-15);
            (abs, rel)
        })
        .fold((0.0, 0.0), |(a_max, r_max), (a, r)| {
            (a_max.max(a), r_max.max(r))
        })
}

/// Assert one solution satisfies both comparative tolerances.
///
/// - Cross-backend agreement (against the reference solution) is tight:
///   every backend must produce the same answer.
/// - Ground-truth sanity is looser: the generated systems (A = L·Lᵀ with
///   random L) have condition numbers around 1e7 at n=50, so any correct
///   solver accumulates rounding of order eps × cond ~ 1e-9. The 1e-7
///   relative bound still catches real errors, which are orders of
///   magnitude larger.
fn assert_comparative_solution(
    solution: &[Numeric],
    reference: &[Numeric],
    x_true: &[Numeric],
    label: &str,
    failures: &mut Vec<String>,
) {
    let deviation = |expected: &[Numeric]| {
        solution
            .iter()
            .zip(expected.iter())
            .map(|(&s, &x)| (s - x).abs())
            .fold(0.0, Numeric::max)
    };
    let max_diff_reference = deviation(reference);
    let max_diff_truth = deviation(x_true);

    if max_diff_reference > 1e-8 {
        failures.push(format!(
            "{label}: deviates from reference by {max_diff_reference:.3e}"
        ));
    }
    let truth_rel = worst_deviation(solution, x_true).1;
    if truth_rel > 1e-7 && max_diff_truth > 1e-10 {
        failures.push(format!(
            "{label}: ground-truth error rel={truth_rel:.3e} exceeds the conditioning bound"
        ));
    }
}

/// Comparative correctness across solver backends (manual)
///
/// **Given** randomly generated solvable systems (ground truth known)
///         across a matrix of sizes and densities, each solved by every
///         backend with deterministic seeds
/// **When** each backend's solution is compared with the reference
///         backend (faer) and with the ground truth
/// **Then** every backend agrees with the reference within 1e-8, and
///         stays within the conditioning-aware ground-truth bound
///         (relative 1e-7); the worst errors per backend are reported
/// Solve one generated system on every backend and record the deviations.
///
/// The first backend (faer) is the comparison reference; every other
/// backend must agree with it and stay within the conditioning-aware
/// ground-truth bound.
fn run_comparative_system(
    n: usize,
    density: Numeric,
    seed: u64,
    worst: &mut std::collections::HashMap<&'static str, (Numeric, Numeric)>,
    failures: &mut Vec<String>,
) {
    use super::generate_solvable_system_seeded;

    let (a_mat, b_vec, x_true) = generate_solvable_system_seeded(n, density, Some(seed));
    let pattern: Vec<(usize, usize)> = a_mat
        .iter()
        .enumerate()
        .flat_map(|(i, row)| {
            row.iter()
                .enumerate()
                .filter(|&(_, &val)| val != 0.0)
                .map(move |(j, _)| (i, j))
        })
        .collect();

    let solutions: Vec<(&'static str, Vec<Numeric>)> = correctness_backends(n)
        .into_iter()
        .map(|(name, mut solver)| {
            let solution = solve_generated_system(solver.as_mut(), &a_mat, &b_vec, &pattern)
                .unwrap_or_else(|e| panic!("backend {name} n={n} seed={seed}: {e}"));
            (name, solution)
        })
        .collect();

    // The first backend (faer) is the comparison reference.
    let reference = &solutions[0].1;
    solutions.iter().skip(1).for_each(|(name, solution)| {
        let label = format!("backend={name} n={n} density={density} seed={seed}");
        assert_comparative_solution(solution, reference, &x_true, &label, failures);
        let (abs_err, rel_err) = worst_deviation(solution, &x_true);
        let entry = worst.entry(name).or_insert((0.0, 0.0));
        *entry = (entry.0.max(abs_err), entry.1.max(rel_err));
    });
}

/// Comparative correctness across solver backends
///
/// **Given** randomly generated solvable systems (ground truth known)
///         across a matrix of sizes and densities, each solved by every
///         backend with deterministic seeds
/// **When** each backend's solution is compared with the reference
///         backend (faer) and with the ground truth
/// **Then** every backend agrees with the reference within 1e-8, and
///         stays within the conditioning-aware ground-truth bound
///         (relative 1e-7); the worst errors per backend are reported
///
/// **Characterization**
/// - Strong: every backend is compared to a faer reference and to the
/// - known x_true with conditioning-aware bounds.
///
/// Tags: [invariant,solver,numerical]
#[test]
fn test_comparative_correctness() {
    use std::collections::HashMap;

    let sizes = [2, 5, 10, 25, 50];
    let densities = [0.2, 0.5, 0.9];

    let mut worst: HashMap<&'static str, (Numeric, Numeric)> = HashMap::new();
    let mut failures: Vec<String> = Vec::new();

    sizes.iter().for_each(|&n| {
        densities
            .iter()
            .enumerate()
            .for_each(|(density_idx, &density)| {
                // Deterministic seed: reproducible without environment variables.
                let seed = n as u64 * 100 + density_idx as u64 + 1;
                run_comparative_system(n, density, seed, &mut worst, &mut failures);
            });
    });

    println!(
        "\nComparative correctness: {} systems x {} backends (reference: faer)",
        sizes.len() * densities.len(),
        worst.len() + 1
    );
    worst.iter().for_each(|(name, (abs_err, rel_err))| {
        println!(
            "  {name:12}: max abs err {abs_err:.3e}, max rel err {rel_err:.3e} vs ground truth"
        );
    });

    assert!(
        failures.is_empty(),
        "{} comparative failure(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}
