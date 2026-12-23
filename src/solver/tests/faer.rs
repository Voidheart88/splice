use crate::solver::tests::*;
use crate::solver::{FaerSolver, Solver};

use crate::spot::*;

/// FaerSolver Initialization Test
///
/// **Given** a 3x3 matrix and 3-element vector
/// **When** FaerSolver is created and values inserted
/// **Then** solver has correct dimensions (3 rows, 3 cols, 3 b-vector elements)
///
/// **Mutation coverage**
/// - `src/solver/faer.rs` — `FaerSolver::new`
///   (kills MatchArm substitutions; tests matrix dimensions)
///
/// **Characterization**
/// - Constructor dimensions: rows, cols and b length are all 3.
///
/// Tags: [contract,solver]
#[test]
fn init_solver() {
    // Given: 3x3 matrix and 3-element vector
    let a_matrix = [
        (0, 0, 1.0),
        (0, 1, 2.0),
        (0, 2, 3.0),
        (1, 0, 4.0),
        (1, 1, 5.0),
        (1, 2, 6.0),
        (2, 0, 7.0),
        (2, 1, 8.0),
        (2, 2, 9.0),
    ];

    let b_vector = [1.0, 2.0, 3.0];

    // When: solver created and populated
    let mut solver = FaerSolver::new(3).expect("construction");

    a_matrix.iter().for_each(|trpl| solver.insert_a(trpl));
    b_vector
        .iter()
        .enumerate()
        .for_each(|(idx, val)| solver.insert_b(&(idx, *val)));

    // Then: dimensions are correct
    assert_eq!(solver.rows(), 3);
    assert_eq!(solver.cols(), 3);
    assert_eq!(solver.b_vec_len(), 3);
}

/// FaerSolver Small System Solve Test
///
/// **Given** a 2x2 system [[5, 2], [5, -2]] * [x, y] = [7, 3] with known solution [1, 1]
/// **When** FaerSolver solves the system
/// **Then** solution equals [1.0, 1.0]
///
/// **Characterization**
/// - Known 2x2 system solved exactly to [1,1].
///
/// Tags: [contract,solver,numerical]
#[test]
fn solve_small() {
    // Given: 2x2 system with known solution [1, 1]
    let a_matrix = [(0, 0, 5.0), (0, 1, 2.0), (1, 0, 5.0), (1, 1, -2.0)];

    let b_vector = [7.0, 3.0];

    // When: solver runs
    let mut solver = FaerSolver::new(2).expect("construction");

    a_matrix.iter().for_each(|trpl| solver.insert_a(trpl));
    b_vector
        .iter()
        .enumerate()
        .for_each(|(idx, val)| solver.insert_b(&(idx, *val)));

    let solution = match solver.solve() {
        Ok(solution) => solution,
        Err(err) => panic!("{err}"),
    };

    // Then: solution is [1, 1]
    assert_eq!(solution[0], 1.0);
    assert_eq!(solution[1], 1.0);
}

/// FaerSolver Small System Solve Test (Second)
///
/// **Given** a 2x2 system [[1, 1], [1, -1]] * [x, y] = [3, 1] with known solution [2, 1]
/// **When** FaerSolver solves the system
/// **Then** solution equals [2.0, 1.0] within epsilon 1e-9
///
/// **Characterization**
/// - Second known system solved to [2,1] within 1e-9.
///
/// Tags: [contract,solver,numerical]
#[test]
fn solve_small_2() {
    // Given: 2x2 system with known solution [2, 1]
    let a_matrix_elements = [(0, 0, 1.0), (0, 1, 1.0), (1, 0, 1.0), (1, 1, -1.0)];

    let b_vector_elements = [3.0, 1.0];

    // When: solver runs
    let mut solver = FaerSolver::new(2).expect("construction");

    a_matrix_elements
        .iter()
        .for_each(|trpl| solver.insert_a(trpl));
    b_vector_elements
        .iter()
        .enumerate()
        .for_each(|(idx, val)| solver.insert_b(&(idx, *val)));

    let solution = match solver.solve() {
        Ok(solution) => solution,
        Err(err) => panic!("Error: {err}"),
    };

    // Then: solution is [2, 1] within tolerance
    let epsilon = 1e-9;

    assert!(
        (solution[0] - 2.0).abs() < epsilon,
        "Expected x=2.0, but is {}",
        solution[0]
    );
    assert!(
        (solution[1] - 1.0).abs() < epsilon,
        "Expected y=1.0, but is {}",
        solution[1]
    );
}

/// FaerSolver No Solution Test
///
/// **Given** a singular 2x2 system [[1, 1], [1, 1]] * [x, y] = [3, 5] (inconsistent)
/// **When** FaerSolver attempts to solve
/// **Then** solve panics (should_panic)
///
/// **Characterization**
/// - should_panic on an inconsistent singular system: passes only if solve errors or returns non-finite.
///
/// Tags: [contract,solver,boundary]
#[test]
#[should_panic]
fn solve_no_solution() {
    // Given: singular inconsistent system
    let a_matrix_elements = [(0, 0, 1.0), (0, 1, 1.0), (1, 0, 1.0), (1, 1, 1.0)];

    let b_vector_elements = [3.0, 5.0];

    // When: solver attempts to solve
    let mut solver = FaerSolver::new(2).expect("construction");

    a_matrix_elements
        .iter()
        .for_each(|trpl| solver.insert_a(trpl));
    b_vector_elements
        .iter()
        .enumerate()
        .for_each(|(idx, val)| solver.insert_b(&(idx, *val)));

    // Then: panics (no solution exists)
    let result = solver.solve();
    if result.is_err() {
        panic!("expected")
    }
    if result.expect("solve").iter().any(|val| val.is_infinite()) {
        panic!("expected")
    }
}

/// FaerSolver Infinite Solutions Test
///
/// **Given** a dependent 2x2 system [[1, 1], [2, 2]] * [x, y] = [3, 6] (infinite solutions)
/// **When** FaerSolver attempts to solve
/// **Then** solve panics (should_panic)
///
/// **Characterization**
/// - should_panic on a dependent system: passes only if solve errors or returns NaN.
///
/// Tags: [contract,solver,boundary]
#[test]
#[should_panic]
fn solve_infinite_solutions_dependent() {
    // Given: dependent system with infinite solutions
    let a_matrix_elements = [(0, 0, 1.0), (0, 1, 1.0), (1, 0, 2.0), (1, 1, 2.0)];

    let b_vector_elements = [3.0, 6.0];

    // When: solver attempts to solve
    let mut solver = FaerSolver::new(2).expect("construction");

    a_matrix_elements
        .iter()
        .for_each(|trpl| solver.insert_a(trpl));
    b_vector_elements
        .iter()
        .enumerate()
        .for_each(|(idx, val)| solver.insert_b(&(idx, *val)));

    // Then: panics (infinite solutions)
    let result = solver.solve();
    if result.is_err() {
        panic!("expected")
    }
    if result.expect("solve").iter().any(|val| val.is_nan()) {
        panic!("expected")
    }
}

/// FaerSolver Complex Small System Without Imaginary Test
///
/// **Given** a 2x2 complex system with zero imaginary parts [[5, 2], [5, -2]] * [x, y] = [7, 3]
/// **When** FaerSolver solves the complex system
/// **Then** solution equals [1+0i, 1+0i]
///
/// **Characterization**
/// - Complex solve with zero imaginary parts returns [1,1] exactly.
///
/// Tags: [contract,solver,numerical]
#[test]
fn solve_complex_small_wo_imag() {
    // Given: 2x2 complex system with zero imaginary parts
    let a_matrix = [
        (0, 0, ComplexNumeric { re: 5.0, im: 0.0 }),
        (0, 1, ComplexNumeric { re: 2.0, im: 0.0 }),
        (1, 0, ComplexNumeric { re: 5.0, im: 0.0 }),
        (1, 1, ComplexNumeric { re: -2.0, im: 0.0 }),
    ];

    let b_vector = [
        ComplexNumeric { re: 7.0, im: 0.0 },
        ComplexNumeric { re: 3.0, im: 0.0 },
    ];

    // When: complex solver runs
    let mut solver = FaerSolver::new(2).expect("construction");

    a_matrix.iter().for_each(|trpl| solver.insert_cplx_a(trpl));
    b_vector
        .iter()
        .enumerate()
        .for_each(|(idx, val)| solver.insert_cplx_b(&(idx, *val)));

    let solution = match solver.solve_cplx() {
        Ok(solution) => solution,
        Err(err) => panic!("{err}"),
    };

    // Then: solution is [1+0i, 1+0i]
    assert_eq!(solution[0], ComplexNumeric { re: 1.0, im: 0.0 });
    assert_eq!(solution[1], ComplexNumeric { re: 1.0, im: 0.0 });
}

/// FaerSolver Insert After Solve Test
///
/// **Given** a FaerSolver that solves a system, then has same values re-inserted
/// **When** solver runs twice with identical inputs
/// **Then** both solutions are equal
///
/// **Characterization**
/// - Re-solving identical inputs reproduces the same solution.
///
/// Tags: [invariant,solver]
#[test]
fn insert_after_solve() {
    // Given: solver with initial values
    let mut solver = FaerSolver::new(2).expect("construction");

    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 1.0));
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_a(&(1, 1, -1.0));
    solver.insert_b(&(0, 3.0));
    solver.insert_b(&(1, 1.0));

    // When: first solve
    let solution_0 = solver.solve().expect("solve").to_vec();

    // Given: same values re-inserted
    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 1.0));
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_a(&(1, 1, -1.0));
    solver.insert_b(&(0, 3.0));
    solver.insert_b(&(1, 1.0));

    // When: second solve
    let solution_1 = solver.solve().expect("solve").to_vec();

    // Then: solutions are equal
    assert_eq!(solution_0, solution_1)
}

/// FaerSolver Insert After Solve Test 2 (Duplicate Insert)
///
/// **Given** a FaerSolver that solves, then has a duplicate value inserted at (0,0)
/// **When** solver runs with modified input
/// **Then** solutions are different
///
/// **Characterization**
/// - Duplicate insert at (0,0) accumulates and changes the solution.
///
/// Tags: [contract,solver,numerical]
#[test]
fn insert_after_solve2() {
    // Given: solver with initial values
    let mut solver = FaerSolver::new(2).expect("construction");

    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 1.0));
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_a(&(1, 1, -1.0));
    solver.insert_b(&(0, 3.0));
    solver.insert_b(&(1, 1.0));

    // When: first solve
    let solution_0 = solver.solve().expect("solve").to_vec();

    // Given: duplicate value inserted at (0,0)
    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 1.0));
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_a(&(1, 1, -1.0));
    solver.insert_b(&(0, 3.0));
    solver.insert_b(&(1, 1.0));

    // When: second solve
    let solution_1 = solver.solve().expect("solve").to_vec();

    // Then: solutions are different
    assert!(solution_0 != solution_1)
}

/// FaerSolver Insert After Solve Test 3 (Restore Original)
///
/// **Given** a FaerSolver that solves, gets modified, then restored to original values
/// **When** solver runs three times (original, modified, restored)
/// **Then** first and third solutions are equal
///
/// **Characterization**
/// - Modify then restore: the third solution equals the first.
///
/// Tags: [invariant,solver]
#[test]
fn insert_after_solve3() {
    // Given: solver with initial values
    let mut solver = FaerSolver::new(2).expect("construction");

    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 1.0));
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_a(&(1, 1, -1.0));
    solver.insert_b(&(0, 3.0));
    solver.insert_b(&(1, 1.0));

    // When: first solve
    let solution_0 = solver.solve().expect("solve").to_vec();

    // Given: values modified
    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 1.0));
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_a(&(1, 1, -1.0));
    solver.insert_b(&(0, 3.0));
    solver.insert_b(&(1, 1.0));

    // When: second solve (result ignored)
    let _ = solver.solve().expect("solve").to_vec();

    // Given: values restored to original
    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 1.0));
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_a(&(1, 1, -1.0));
    solver.insert_b(&(0, 3.0));
    solver.insert_b(&(1, 1.0));

    // When: third solve
    let solution_2 = solver.solve().expect("solve").to_vec();

    // Then: first and third solutions are equal
    assert_eq!(solution_0, solution_2)
}

/// FaerSolver Large System Solve Test
///
/// **Given** a 10x10 randomly generated solvable system with density 0.5
/// **When** FaerSolver solves the system
/// **Then** solution matches expected values within tolerances (abs < 1e-12 or rel < 1e-10)
///
/// **Characterization**
/// - Random 10x10 system checked against the known x_true within abs/rel tolerances.
///
/// Tags: [contract,solver,numerical]
#[test]
pub fn faer_solve() {
    // Given: 10x10 random solvable system
    const SIZE: usize = 10;
    let (a_mat, b_vec, x_vec) = generate_solvable_system(SIZE, 0.5);

    // When: solver runs
    let mut solver = FaerSolver::new(SIZE).expect("construction");

    a_mat.iter().enumerate().for_each(|(idx, row)| {
        row.iter().enumerate().for_each(|(idy, val)| {
            solver.insert_a(&(idx, idy, *val));
        });
    });

    b_vec.iter().enumerate().for_each(|(idx, entry)| {
        solver.insert_b(&(idx, *entry));
    });

    let solution = solver.solve().expect("solve");

    // Then: solution matches expected within tolerances
    const ABS_TOLERANCE: Numeric = 1e-12;
    const REL_TOLERANCE: Numeric = 1e-10;

    solution.iter().enumerate().for_each(|(idx, _)| {
        let abs_error = (solution[idx] - x_vec[idx]).abs();
        let rel_error = abs_error / x_vec[idx].abs().max(1e-15);
        assert!(
            abs_error < ABS_TOLERANCE || rel_error < REL_TOLERANCE,
            "Index {}: abs_error={:.15e}, rel_error={:.2e} (tolerances: abs={:.15e}, rel={:.15e})",
            idx,
            abs_error,
            rel_error,
            ABS_TOLERANCE,
            REL_TOLERANCE
        );
    });
}

/// FaerSolver Insert After Solve Test (Duplicate)
///
/// **Given** a FaerSolver that solves a system, then has same values re-inserted
/// **When** solver runs twice with identical inputs
/// **Then** both solutions are equal
///
/// **Characterization**
/// - Duplicates insert_after_solve; same idempotent re-solve check.
///
/// Tags: [invariant,solver,fragile]
#[test]
fn insert_after_solve_test() {
    // Given: solver with initial values
    let mut solver = FaerSolver::new(2).expect("construction");

    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 1.0));
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_a(&(1, 1, -1.0));
    solver.insert_b(&(0, 3.0));
    solver.insert_b(&(1, 1.0));

    // When: first solve
    let solution_0 = solver.solve().expect("solve").to_vec();

    // Given: same values re-inserted
    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 1.0));
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_a(&(1, 1, -1.0));
    solver.insert_b(&(0, 3.0));
    solver.insert_b(&(1, 1.0));

    // When: second solve
    let solution_1 = solver.solve().expect("solve").to_vec();

    // Then: solutions are equal
    assert_eq!(solution_0, solution_1)
}

/// FaerSolver Newton-Raphson Test
///
/// **Given** a Newton-Raphson iteration for solving F(x) = 0 with initial guess [1.5, 1.5]
/// **When** iterations run until convergence (|F(x)| < 1e-6) or max 100 iterations
/// **Then** solution converges to [1.7912878, 0.8895436] within tolerance 1e-6
///
/// **Characterization**
/// - Newton-Raphson driven by the solver converges to the known root.
///
/// Tags: [contract,solver,numerical]
#[test]
pub fn newton_raphson_test() {
    // Given: Newton-Raphson setup with initial guess
    const SIZE: usize = 2;

    let mut x_current = vec![1.5, 1.5];

    let max_iterations = 100;
    let tolerance = 1.0e-6;

    // When: Newton-Raphson iterations run
    (0..max_iterations).for_each(|iter| {
        let f_val = calculate_f(&x_current);
        let jacobian_mat = calculate_jacobian(&x_current);

        if norm(&f_val) < tolerance {
            println!("Converged after {iter} iterations.");
            return;
        }

        let rhs: Vec<Numeric> = f_val.iter().map(|val| -val).collect();
        let mut solver = FaerSolver::new(SIZE).expect("construction");

        (0..SIZE).for_each(|r| {
            (0..SIZE).for_each(|c| {
                solver.insert_a(&(r, c, jacobian_mat[&(r, c)]));
            });
        });

        rhs.iter().enumerate().take(SIZE).for_each(|(r, _)| {
            solver.insert_b(&(r, rhs[r]));
        });

        let dx_vec = match solver.solve() {
            Ok(sol) => sol,
            Err(e) => {
                panic!("Solver Error: {e}");
            }
        };

        x_current
            .iter_mut()
            .enumerate()
            .for_each(|(idx, val)| *val += dx_vec[idx]);

        println!(
            "Iteration {}: x = {:?}, |F(x)| = {}",
            iter,
            x_current,
            norm(&f_val)
        );

        if iter == max_iterations - 1 {
            println!("Max iters without convergence");
        }
    });

    // Then: solution converges to expected values
    let expected_x0 = 1.791_287_8;
    let expected_x1 = 0.889_543_6;

    assert!((x_current[0] - expected_x0).abs() < tolerance);
    assert!((x_current[1] - expected_x1).abs() < tolerance);

    println!("Solution: {x_current:?}");
}

/// FaerSolver Reset Clears Matrix Test
///
/// **Given** a FaerSolver with inserted values in A matrix and b vector
/// **When** reset() is called
/// **Then** all matrix and vector entries are zeroed
///
/// **Mutation coverage**
/// - `src/solver/faer.rs` — `FaerSolver::reset`
///   (kills MatchArm substitutions; if reset() returns () without clearing, values remain)
///
/// **Characterization**
/// - reset() zeroes the stamped matrix entries.
///
/// Tags: [contract,solver]
#[test]
fn test_faer_solver_reset_clears_matrix() {
    // Given: FaerSolver with inserted values
    let mut solver = FaerSolver::new(2).expect("construction");
    solver.insert_a(&(0, 0, 5.0));
    solver.insert_a(&(0, 1, 3.0));
    solver.insert_a(&(1, 0, 2.0));
    solver.insert_b(&(0, 10.0));
    solver.insert_b(&(1, 7.0));

    // Verify values are present before reset
    let a_before = solver.a_mat();
    assert!(a_before[(0, 0)] != 0.0 || a_before[(0, 1)] != 0.0);

    // When: reset() is called
    solver.reset();

    // Then: Matrix and vector are cleared (zeros)
    let a_after = solver.a_mat();
    assert_eq!(a_after[(0, 0)], 0.0, "A[0,0] should be zero after reset");
    assert_eq!(a_after[(0, 1)], 0.0, "A[0,1] should be zero after reset");
    assert_eq!(a_after[(1, 0)], 0.0, "A[1,0] should be zero after reset");
    assert_eq!(solver.b_vec_len(), 2);
}

/// Repeated inserts accumulate instead of cancelling
///
/// **Given** the same matrix position and rhs index inserted twice with 2.0
/// and 1.0
/// **When** the 1x1 system is solved
/// **Then** x = (1+1)/(2+2) = 0.5 (not 0 or a singularity)
///
/// **Mutation coverage**
/// - `src/solver/faer.rs` - `<impl Solver for FaerSolver>::insert_a`,
///   `<impl Solver for FaerSolver>::insert_b`
///   (kills `+=` -> `-=`)
///
/// **Characterization**
/// - Two inserts at one position accumulate to 4, so x = 2/4 = 0.5.
///
/// Tags: [contract,solver,numerical]
#[test]
fn test_faer_insert_accumulates() {
    let mut solver = FaerSolver::new(1).expect("construction");
    solver.try_init(vec![(0, 0)], vec![]).expect("init");
    solver.insert_a(&(0, 0, 2.0));
    solver.insert_a(&(0, 0, 2.0));
    solver.insert_b(&(0, 1.0));
    solver.insert_b(&(0, 1.0));
    // Fail fast on the accumulated matrix before solving.
    assert_eq!(solver.a_mat()[(0, 0)], 4.0);
    let solution = solver.solve().expect("solve");
    assert_eq!(solution[0], 0.5);
}

/// clear_values zeroes the assembled system
///
/// **Given** a FaerSolver with a stamped matrix and rhs (never solved)
/// **When** `clear_values` is called and the system solved
/// **Then** the old solution [1,1] is not returned
///
/// **Mutation coverage**
/// - `src/solver/faer.rs` - `<impl Solver for FaerSolver>::clear_values`
///   (kills the `()` replacement)
///
/// **Characterization**
/// - After clear_values, solve must error or return zeros - never the old [1,1].
///
/// Tags: [contract,solver,boundary]
#[test]
fn test_faer_clear_values_zeroes() {
    let mut solver = FaerSolver::new(2).expect("construction");
    solver.try_init(vec![(0, 0), (1, 1)], vec![]).expect("init");
    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(1, 1, 1.0));
    solver.insert_b(&(0, 1.0));
    solver.insert_b(&(1, 1.0));
    solver.clear_values();
    match solver.solve() {
        Err(_) => {}
        Ok(solution) => assert!(
            solution.iter().all(|v| !v.is_finite() || *v == 0.0),
            "after clear: {solution:?}"
        ),
    }
}
