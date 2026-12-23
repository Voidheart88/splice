use crate::solver::tests::*;
use crate::solver::{NalgebraSolver, Solver};
use crate::spot::*;

/// Test NalgebraSolver initialization
///
/// **Given** a 3x3 matrix pattern and b vector
/// **When** NalgebraSolver is created and initialized
/// **Then** rows, cols, and b_vec_len should all be 3
///
/// **Mutation coverage**
/// - `src/solver/nalgebra.rs` — `NalgebraSolver::new`
///   (kills MatchArm substitutions; tests matrix dimensions)
///
/// **Characterization**
/// - Constructor dimensions: rows, cols and b length are all 3.
///
/// Tags: [contract,solver]
#[test]
fn init_solver() {
    // Given: a 3x3 matrix pattern and b vector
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

    // When: NalgebraSolver is created and initialized
    let mut solver = NalgebraSolver::new(3).expect("construction");

    a_matrix.iter().for_each(|trpl| solver.insert_a(trpl));
    b_vector
        .iter()
        .enumerate()
        .for_each(|(idx, val)| solver.insert_b(&(idx, *val)));

    // Then: rows, cols, and b_vec_len should all be 3
    assert_eq!(solver.rows(), 3);
    assert_eq!(solver.cols(), 3);
    assert_eq!(solver.b_vec_len(), 3);
}

/// Test NalgebraSolver solves a small 2x2 system
///
/// **Given** a 2x2 system with known solution [1, 1]
/// **When** solve() is called
/// **Then** the correct solution should be returned
///
/// **Characterization**
/// - Known 2x2 system solved exactly to [1,1].
///
/// Tags: [contract,solver,numerical]
#[test]
fn solve_small() {
    // Given: a 2x2 system with known solution [1, 1]
    let a_matrix = [(0, 0, 5.0), (0, 1, 2.0), (1, 0, 5.0), (1, 1, -2.0)];

    let b_vector = [7.0, 3.0];

    let mut solver = NalgebraSolver::new(2).expect("construction");

    a_matrix.iter().for_each(|trpl| solver.insert_a(trpl));
    b_vector
        .iter()
        .enumerate()
        .for_each(|(idx, val)| solver.insert_b(&(idx, *val)));

    // When: solve() is called
    let solution = match solver.solve() {
        Ok(solution) => solution,
        Err(err) => panic!("{err}"),
    };
    // Then: the correct solution should be returned
    assert_eq!(solution[0], 1.0);
    assert_eq!(solution[1], 1.0);
}

/// Test NalgebraSolver solves another 2x2 system
///
/// **Given** a 2x2 system with solution [2, 1]
/// **When** solve() is called
/// **Then** the solution should be within epsilon of expected
///
/// **Characterization**
/// - Second known system solved to [2,1] within 1e-9.
///
/// Tags: [contract,solver,numerical]
#[test]
fn solve_small_2() {
    // Given: a 2x2 system with solution [2, 1]
    let a_matrix_elements = [(0, 0, 1.0), (0, 1, 1.0), (1, 0, 1.0), (1, 1, -1.0)];

    let b_vector_elements = [3.0, 1.0];

    let mut solver = NalgebraSolver::new(2).expect("construction");

    a_matrix_elements
        .iter()
        .for_each(|trpl| solver.insert_a(trpl));
    b_vector_elements
        .iter()
        .enumerate()
        .for_each(|(idx, val)| solver.insert_b(&(idx, *val)));

    // When: solve() is called
    let solution = match solver.solve() {
        Ok(solution) => solution,
        Err(err) => panic!("Error: {err}"),
    };

    let epsilon = 1e-9;

    // Then: the solution should be within epsilon of expected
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

/// Test NalgebraSolver panics on unsolvable system
///
/// **Given** a singular matrix with inconsistent RHS
/// **When** solve() is called
/// **Then** it should panic
///
/// **Characterization**
/// - Inverted oracle: should_panic with a panic only on Err, so it passes only if the singular solve returns Ok.
///
/// Tags: [contract,solver,fragile]
#[test]
#[should_panic]
fn solve_no_solution() {
    // Given: a singular matrix with inconsistent RHS
    let a_matrix_elements = [(0, 0, 1.0), (0, 1, 1.0), (1, 0, 1.0), (1, 1, 1.0)];

    let b_vector_elements = [3.0, 5.0];

    let mut solver = NalgebraSolver::new(2).expect("construction");

    a_matrix_elements
        .iter()
        .for_each(|trpl| solver.insert_a(trpl));
    b_vector_elements
        .iter()
        .enumerate()
        .for_each(|(idx, val)| solver.insert_b(&(idx, *val)));

    // When: solve() is called
    let result = solver.solve();
    if result.is_err() {
        panic!("expected")
    }
}

/// Test NalgebraSolver panics on infinite solutions
///
/// **Given** a dependent system with infinite solutions
/// **When** solve() is called
/// **Then** it should panic
///
/// **Characterization**
/// - Inverted oracle: same pattern for a dependent system - it passes if solve returns Ok.
///
/// Tags: [contract,solver,fragile]
#[test]
#[should_panic]
fn solve_infinite_solutions_dependent() {
    // Given: a dependent system with infinite solutions
    let a_matrix_elements = [(0, 0, 1.0), (0, 1, 1.0), (1, 0, 2.0), (1, 1, 2.0)];

    let b_vector_elements = [3.0, 6.0];
    let mut solver = NalgebraSolver::new(2).expect("construction");

    a_matrix_elements
        .iter()
        .for_each(|trpl| solver.insert_a(trpl));
    b_vector_elements
        .iter()
        .enumerate()
        .for_each(|(idx, val)| solver.insert_b(&(idx, *val)));

    // When: solve() is called
    let result = solver.solve();
    if result.is_err() {
        panic!("expected")
    }
}

/// Test NalgebraSolver with complex numbers (no imaginary part)
///
/// **Given** a 2x2 complex system with zero imaginary parts
/// **When** solve_cplx() is called
/// **Then** the correct complex solution should be returned
///
/// **Characterization**
/// - Complex solve with zero imaginary parts returns [1,1] exactly.
///
/// Tags: [contract,solver,numerical]
#[test]
fn solve_complex_small_wo_imag() {
    // Given: a 2x2 complex system with zero imaginary parts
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

    let mut solver = NalgebraSolver::new(2).expect("construction");

    a_matrix.iter().for_each(|trpl| solver.insert_cplx_a(trpl));
    b_vector
        .iter()
        .enumerate()
        .for_each(|(idx, val)| solver.insert_cplx_b(&(idx, *val)));

    // When: solve_cplx() is called
    let solution = match solver.solve_cplx() {
        Ok(solution) => solution,
        Err(err) => panic!("{err}"),
    };
    // Then: the correct complex solution should be returned
    assert_eq!(solution[0], ComplexNumeric { re: 1.0, im: 0.0 });
    assert_eq!(solution[1], ComplexNumeric { re: 1.0, im: 0.0 });
}

/// Test NalgebraSolver matrix insertion and accumulation
///
/// **Given** two insertions at the same position (0, 0)
/// **When** values are inserted
/// **Then** they should be accumulated (added together)
///
/// **Characterization**
/// - Inserts values and prints the matrix; asserts nothing.
///
/// Tags: [tautology,solver]
#[test]
fn insert_add_a_mat() {
    // Given: two insertions at the same position (0, 0)
    let a_matrix = [(0, 0, 1.0), (0, 0, 1.0)];

    let mut solver = NalgebraSolver::new(3).expect("construction");
    // When: values are inserted
    a_matrix.iter().for_each(|trpl| solver.insert_a(trpl));

    let a_mat = solver.a_mat();

    println!("{a_mat}");
    // Then: they should be accumulated (added together)
}

/// Test NalgebraSolver on a random 10x10 system
///
/// **Given** a randomly generated solvable 10x10 system
/// **When** the solver solves the system
/// **Then** the solution should match the expected result
///
/// **Characterization**
/// - Random 10x10 system checked against x_true through validate_solver_result.
///
/// Tags: [contract,solver,numerical]
#[test]
pub fn nalgebra_solve() {
    use super::flaky_test_logger::{FlakyTestLogger, validate_solver_result};

    const SIZE: usize = 10;
    let logger = FlakyTestLogger::new();

    // Given: a randomly generated solvable 10x10 system
    let (a_mat, b_vec, x_vec) = generate_solvable_system(SIZE, 0.5);

    // Log the seed being used for reproducibility
    if let Ok(seed) = std::env::var("SPLICE_TEST_SEED") { // FIXME: Tests should be independent of ENV Vars
        println!("Using random seed: {}", seed);
    }

    let mut solver = NalgebraSolver::new(SIZE).expect("construction");

    a_mat.iter().enumerate().for_each(|(idx, row)| {
        row.iter().enumerate().for_each(|(idy, val)| {
            solver.insert_a(&(idx, idy, *val));
        });
    });

    b_vec.iter().enumerate().for_each(|(idx, entry)| {
        solver.insert_b(&(idx, *entry));
    });

    // When: the solver solves the system
    let solution = solver.solve().expect("solve");

    // Then: the solution should match the expected result
    validate_solver_result(&logger, "nalgebra_solve", &a_mat, &b_vec, &x_vec, solution)
        .expect("Solver solution does not match expected result");
}

/// Test Newton-Raphson method using NalgebraSolver
///
/// **Given** a nonlinear system and initial guess
/// **When** Newton-Raphson iterations are performed
/// **Then** the solution should converge to expected values
///
/// **Characterization**
/// - Newton-Raphson driven by the solver converges to the known root.
///
/// Tags: [contract,solver,numerical]
#[test]
pub fn newton_raphson_test() {
    const SIZE: usize = 2;

    let mut x_current = vec![1.5, 1.5];

    let max_iterations = 100;
    let tolerance = 1.0e-6;

    println!("Start: {x_current:?}");

    (0..max_iterations).for_each(|iter| {
        let f_val = calculate_f(&x_current);
        let jacobian_mat = calculate_jacobian(&x_current);

        if norm(&f_val) < tolerance {
            println!("Converged after {iter} iterations.");
            return;
        }

        let rhs: Vec<Numeric> = f_val.iter().map(|val| -val).collect();
        let mut solver = NalgebraSolver::new(SIZE).expect("construction");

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
            println!("Max iters without convergence.");
        }
    });

    let expected_x0 = 1.791_287_8;
    let expected_x1 = 0.889_543_6;

    // Then: the solution should converge to expected values
    assert!((x_current[0] - expected_x0).abs() < tolerance);
    assert!((x_current[1] - expected_x1).abs() < tolerance);

    println!("Solution: {x_current:?}");
}

/// NalgebraSolver Reset Clears Matrix Test
///
/// **Given** a NalgebraSolver with inserted values in A matrix and b vector
/// **When** reset() is called
/// **Then** all matrix and vector entries are zeroed
///
/// **Mutation coverage**
/// - `src/solver/nalgebra.rs` — `NalgebraSolver::reset`
///   (kills MatchArm substitutions; if reset() returns () without clearing, values remain)
///
/// **Characterization**
/// - reset() zeroes the stamped matrix entries.
///
/// Tags: [contract,solver]
#[test]
fn test_nalgebra_solver_reset_clears_matrix() {
    // Given: NalgebraSolver with inserted values
    let mut solver = NalgebraSolver::new(2).expect("construction");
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

/// Debug output includes both matrices and vectors
///
/// **Given** a NalgebraSolver with a 2x2 pattern and one stamped value, and
/// an empty 40x40 one
/// **When** they are formatted with `{:?}`
/// **Then** the small one shows every section and value, the big one shows
/// the truncation notice
///
/// **Mutation coverage**
/// - `src/solver/nalgebra.rs` - `<impl Debug for NalgebraSolver>::fmt`
///   (kills the `Ok(Default::default())` FnValue replacement, `*` -> `+`/`/`
///   on the item counts and `<=` -> `>` on the truncation thresholds)
///
/// **Characterization**
/// - Debug output lists all four sections, stamped values and truncates exactly the two big matrices.
///
/// Tags: [contract,solver]
#[test]
fn test_nalgebra_debug_output() {
    let mut solver = NalgebraSolver::new(2).expect("construction");
    solver
        .try_init(vec![(0, 0), (0, 1), (1, 0), (1, 1)], vec![(0, 0)])
        .expect("init");
    solver.insert_a(&(0, 0, 2.0));
    solver.insert_b(&(0, 3.0));
    let debug = format!("{solver:?}");
    assert!(debug.contains("a_mat:"), "{debug}");
    assert!(debug.contains("b_vec:"), "{debug}");
    assert!(debug.contains("cplx_a_mat:"), "{debug}");
    assert!(debug.contains("cplx_b_vec:"), "{debug}");
    assert!(debug.contains("2.0"), "stamped value missing in {debug}");
    assert!(debug.contains("3.0"), "b value missing in {debug}");

    let big = NalgebraSolver::new(40).expect("construction");
    let debug = format!("{big:?}");
    // 40x40 matrices exceed MAX_ITEMS: both matrices must be truncated,
    // while the 40-entry vectors still print in full.
    assert_eq!(debug.matches("output truncated").count(), 2, "{debug}");

    // Exactly MAX_ITEMS entries in the complex rhs: still printed in full.
    let exact = NalgebraSolver::new(1_000).expect("construction");
    let debug = format!("{exact:?}");
    assert!(
        !debug.contains("cplx_b_vec: 1000 entries"),
        "1000 entries is not over the limit"
    );
}

/// try_init zeroes the stamped pattern positions
///
/// **Given** a solver with a value stamped at (0,0)
/// **When** `try_init` is called again with a pattern containing (0,0)
/// **Then** the debug output no longer contains the stamped value
///
/// **Mutation coverage**
/// - `src/solver/nalgebra.rs` - `<impl Solver for NalgebraSolver>::try_init`
///   (kills the `Ok(())` FnValue replacement)
///
/// **Characterization**
/// - Re-running try_init zeroes the previously stamped pattern entry.
///
/// Tags: [contract,solver]
#[test]
fn test_nalgebra_try_init_zeroes_pattern() {
    let mut solver = NalgebraSolver::new(2).expect("construction");
    solver.try_init(vec![(0, 0)], vec![]).expect("first init");
    solver.insert_a(&(0, 0, 5.0));
    assert!(format!("{solver:?}").contains("5.0"));
    solver.try_init(vec![(0, 0)], vec![]).expect("second init");
    assert!(
        !format!("{solver:?}").contains("5.0"),
        "try_init must zero the pattern entries"
    );
}

/// clear_values zeroes the assembled system
///
/// **Given** a NalgebraSolver with a stamped matrix and rhs (never solved)
/// **When** `clear_values` is called and the system solved
/// **Then** the old solution [1,1] is not returned
///
/// **Mutation coverage**
/// - `src/solver/nalgebra.rs` - `<impl Solver for NalgebraSolver>::clear_values`
///   (kills the `()` replacement)
///
/// **Characterization**
/// - After clear_values, solve must error or return zeros - never the old [1,1].
///
/// Tags: [contract,solver,boundary]
#[test]
fn test_nalgebra_clear_values_zeroes() {
    let mut solver = NalgebraSolver::new(2).expect("construction");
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
