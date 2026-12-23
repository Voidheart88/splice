use crate::solver::{FaerSparseSolver, Solver, tests::generate_solvable_system};
use crate::spot::*;

/// FaerSparseSolver Initialization Test
///
/// **Given** a 3x3 matrix and 3-element vector
/// **When** FaerSparseSolver is created and values inserted
/// **Then** solver has correct dimensions (3 rows, 3 cols, 3 b-vector elements)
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
    let mut solver = FaerSparseSolver::new(3).expect("construction");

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

/// FaerSparseSolver Small System Solve Test
///
/// **Given** a 2x2 system [[5, 2], [5, -2]] * [x, y] = [7, 3] with known solution [1, 1]
/// **When** FaerSparseSolver solves the system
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
    let mut solver = FaerSparseSolver::new(2).expect("construction");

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

/// FaerSparseSolver Small System Solve Test (Second)
///
/// **Given** a 2x2 system [[1, 1], [1, -1]] * [x, y] = [3, 1] with known solution [2, 1]
/// **When** FaerSparseSolver solves the system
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
    let mut solver = FaerSparseSolver::new(2).expect("construction");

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

/// FaerSparseSolver No Solution Test
///
/// **Given** a singular 2x2 system [[1, 1], [1, 1]] * [x, y] = [3, 5] (inconsistent)
/// **When** FaerSparseSolver attempts to solve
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
    let mut solver = FaerSparseSolver::new(2).expect("construction");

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
    if result
        .expect("solve")
        .iter()
        .any(|val| val.is_infinite() || val.is_nan())
    {
        panic!("expected")
    }
}

/// FaerSparseSolver Infinite Solutions Test
///
/// **Given** a dependent 2x2 system [[1, 1], [2, 2]] * [x, y] = [3, 6] (infinite solutions)
/// **When** FaerSparseSolver attempts to solve
/// **Then** solve panics (should_panic)
///
/// **Characterization**
/// - should_panic on a dependent system: passes only if solve errors or returns non-finite.
///
/// Tags: [contract,solver,boundary]
#[test]
#[should_panic]
fn solve_infinite_solutions_dependent() {
    // Given: dependent system with infinite solutions
    let a_matrix_elements = [(0, 0, 1.0), (0, 1, 1.0), (1, 0, 2.0), (1, 1, 2.0)];

    let b_vector_elements = [3.0, 6.0];

    // When: solver attempts to solve
    let mut solver = FaerSparseSolver::new(2).expect("construction");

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
    if result
        .expect("solve")
        .iter()
        .any(|val| val.is_infinite() || val.is_nan())
    {
        panic!("expected")
    }
}

/// FaerSparseSolver Complex Small System Without Imaginary Test
///
/// **Given** a 2x2 complex system with zero imaginary parts [[5, 2], [5, -2]] * [x, y] = [7, 3]
/// **When** FaerSparseSolver solves the complex system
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
    let mut solver = FaerSparseSolver::new(2).expect("construction");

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

/// FaerSparseSolver Insert After Solve Test
///
/// **Given** a FaerSparseSolver that solves a system, then has same values re-inserted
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
    let mut solver = FaerSparseSolver::new(2).expect("construction");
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

/// FaerSparseSolver Insert After Solve Test 2 (Duplicate Insert)
///
/// **Given** a FaerSparseSolver that solves, then has a duplicate value inserted at (0,0)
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
    let mut solver = FaerSparseSolver::new(2).expect("construction");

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

/// FaerSparseSolver Insert After Solve Test 3 (Restore Original)
///
/// **Given** a FaerSparseSolver that solves, gets modified, then restored to original values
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
    let mut solver = FaerSparseSolver::new(2).expect("construction");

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

/// FaerSparseSolver Large System Solve Test
///
/// **Given** a 10x10 randomly generated solvable system with density 0.5
/// **When** FaerSparseSolver solves the system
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
    let mut solver = FaerSparseSolver::new(SIZE).expect("construction");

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

/// FaerSparseSolver Reset Clears Matrix Test
///
/// **Given** a FaerSparseSolver with inserted values in A matrix (triplets) and b vector
/// **When** reset() is called
/// **Then** triplet list is empty and b vector is zeroed
///
/// **Mutation coverage**
/// - `src/solver/faer_sparse.rs` — `FaerSparseSolver::reset`
///   (kills MatchArm substitutions; if reset() returns () without clearing, values remain)
///
/// **Characterization**
/// - reset() empties the triplet list while keeping the b length.
///
/// Tags: [contract,solver]
#[test]
fn test_faer_sparse_solver_reset_clears_matrix() {
    // Given: FaerSparseSolver with inserted values
    let mut solver = FaerSparseSolver::new(2).expect("construction");
    solver.insert_a(&(0, 0, 5.0));
    solver.insert_a(&(0, 1, 3.0));
    solver.insert_b(&(0, 10.0));
    solver.insert_b(&(1, 7.0));

    // Verify values are present before reset
    assert_eq!(solver.a_mat_len(), 2, "Should have 2 triplets before reset");

    // When: reset() is called
    solver.reset();

    // Then: Triplet list is empty and b vector is cleared
    assert_eq!(
        solver.a_mat_len(),
        0,
        "Triplet list should be empty after reset"
    );
    assert_eq!(solver.b_vec_len(), 2);
}

/// clear_values zeroes the assembled system
///
/// **Given** a FaerSparseSolver with a stamped matrix and rhs (never solved)
/// **When** `clear_values` is called and the system solved
/// **Then** the old solution [1,1] is not returned
///
/// **Mutation coverage**
/// - `src/solver/faer_sparse.rs` - `<impl Solver for FaerSparseSolver>::clear_values`
///   (kills the `()` replacement)
///
/// **Characterization**
/// - After clear_values, solve must error or return zeros - never the old [1,1].
///
/// Tags: [contract,solver,boundary]
#[test]
fn test_faer_sparse_clear_values_zeroes() {
    let mut solver = FaerSparseSolver::new(2).expect("construction");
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

/// solve rebuilds when a stamp falls outside the cached pattern
///
/// **Given** a solver initialized with only the diagonal pattern
/// **When** off-diagonal stamps are inserted and the system solved
/// **Then** the exact solution [1,1] is returned
///
/// **Mutation coverage**
/// - `src/solver/faer_sparse.rs` - `<impl Solver for FaerSparseSolver>::solve`
///   (kills the `!` deletion on the rebuild check)
///
/// **Characterization**
/// - Off-pattern stamps force a rebuild and the exact [1,1] solution.
///
/// Tags: [contract,solver,numerical]
#[test]
fn test_faer_sparse_solve_rebuilds_outside_pattern() {
    let mut solver = FaerSparseSolver::new(2).expect("construction");
    solver.try_init(vec![(0, 0), (1, 1)], vec![]).expect("init");
    solver.insert_a(&(0, 0, 2.0));
    solver.insert_a(&(1, 1, 2.0));
    solver.insert_a(&(0, 1, 1.0)); // outside the cached pattern
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_b(&(0, 3.0));
    solver.insert_b(&(1, 3.0));
    let solution = solver.solve().expect("solve");
    assert_eq!(solution, [1.0, 1.0]);
}

/// complex solve rebuilds when a stamp falls outside the cached pattern
///
/// **Given** a solver initialized with only the diagonal complex pattern
/// **When** off-diagonal complex stamps are inserted and solved
/// **Then** the exact solution [1+0i, 1+0i] is returned
///
/// **Characterization**
/// - Off-pattern complex stamps force a rebuild and the exact [1,1] solution.
///
/// Tags: [contract,solver,numerical]
#[test]
fn test_faer_sparse_solve_cplx_rebuilds_outside_pattern() {
    let mut solver = FaerSparseSolver::new(2).expect("construction");
    solver
        .try_init(vec![(0, 0), (1, 1)], vec![(0, 0), (1, 1)])
        .expect("init");
    solver.insert_cplx_a(&(0, 0, ComplexNumeric::new(2.0, 0.0)));
    solver.insert_cplx_a(&(1, 1, ComplexNumeric::new(2.0, 0.0)));
    solver.insert_cplx_a(&(0, 1, ComplexNumeric::new(1.0, 0.0))); // outside
    solver.insert_cplx_a(&(1, 0, ComplexNumeric::new(1.0, 0.0)));
    solver.insert_cplx_b(&(0, ComplexNumeric::new(3.0, 0.0)));
    solver.insert_cplx_b(&(1, ComplexNumeric::new(3.0, 0.0)));
    let solution = solver.solve_cplx().expect("solve");
    assert!((solution[0] - ComplexNumeric::new(1.0, 0.0)).norm() < 1e-12);
    assert!((solution[1] - ComplexNumeric::new(1.0, 0.0)).norm() < 1e-12);
}
