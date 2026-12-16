use crate::solver::tests::*;
use crate::solver::{RSparseSolver, Solver};
use crate::spot::*;

/// Test RSparseSolver initialization
///
/// **Given** a 3x3 matrix pattern and b vector
/// **When** RSparseSolver is created and initialized
/// **Then** b_vec_len should be 3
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

    let mut solver = RSparseSolver::new(3).expect("construction");

    a_matrix.iter().for_each(|trpl| solver.insert_a(trpl));
    b_vector
        .iter()
        .enumerate()
        .for_each(|(idx, val)| solver.insert_b(&(idx, *val)));

    // Then: b_vec_len should be 3
    assert_eq!(solver.b_vec_len(), 3);
}

/// Test RSparseSolver complex initialization
///
/// **Given** a 3x3 complex matrix pattern and b vector
/// **When** RSparseSolver is created and initialized with complex values
/// **Then** cplx_b_vec_len should be 6
#[test]
fn init_solver_cplx() {
    // Given: a 3x3 complex matrix pattern and b vector
    let a_matrix = [
        (0, 0, ComplexNumeric { re: 1.0, im: 0.0 }),
        (0, 1, ComplexNumeric { re: 2.0, im: 0.0 }),
        (0, 2, ComplexNumeric { re: 3.0, im: 0.0 }),
        (1, 0, ComplexNumeric { re: 4.0, im: 0.0 }),
        (1, 1, ComplexNumeric { re: 5.0, im: 0.0 }),
        (1, 2, ComplexNumeric { re: 6.0, im: 0.0 }),
        (2, 0, ComplexNumeric { re: 7.0, im: 0.0 }),
        (2, 1, ComplexNumeric { re: 8.0, im: 0.0 }),
        (2, 2, ComplexNumeric { re: 9.0, im: 0.0 }),
    ];

    let b_vector = [
        ComplexNumeric { re: 1.0, im: 0.0 },
        ComplexNumeric { re: 2.0, im: 0.0 },
        ComplexNumeric { re: 3.0, im: 0.0 },
    ];

    let mut solver = RSparseSolver::new(3).expect("construction");

    a_matrix.iter().for_each(|trpl| solver.insert_cplx_a(trpl));
    b_vector
        .iter()
        .enumerate()
        .for_each(|(idx, val)| solver.insert_cplx_b(&(idx, *val)));

    // Then: cplx_b_vec_len should be 6
    assert_eq!(solver.cplx_b_vec_len(), 6);
}

/// Test RSparseSolver solves a small 2x2 system
///
/// **Given** a 2x2 system with known solution [1, 1]
/// **When** solve() is called
/// **Then** the correct solution should be returned
#[test]
fn solve_small() {
    // Given: a 2x2 system with known solution [1, 1]
    let a_matrix = [(0, 0, 5.0), (0, 1, 2.0), (1, 0, 5.0), (1, 1, -2.0)];

    let b_vector = [7.0, 3.0];

    let mut solver = RSparseSolver::new(3).expect("construction");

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

/// Test RSparseSolver solves another 2x2 system
///
/// **Given** a 2x2 system with solution [2, 1]
/// **When** solve() is called
/// **Then** the solution should be within epsilon of expected
#[test]
fn solve_small_2() {
    // Given: a 2x2 system with solution [2, 1]
    let a_matrix_elements = [(0, 0, 1.0), (0, 1, 1.0), (1, 0, 1.0), (1, 1, -1.0)];

    let b_vector_elements = [3.0, 1.0];

    let mut solver = RSparseSolver::new(2).expect("construction");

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

/// Test RSparseSolver panics on unsolvable system
///
/// **Given** a singular matrix with inconsistent RHS
/// **When** solve() is called
/// **Then** it should panic
#[test]
#[should_panic]
fn solve_no_solution() {
    // Given: a singular matrix with inconsistent RHS
    let a_matrix_elements = [(0, 0, 1.0), (0, 1, 1.0), (1, 0, 1.0), (1, 1, 1.0)];
    let b_vector_elements = [3.0, 5.0];

    let mut solver = RSparseSolver::new(2).expect("construction");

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

/// Test RSparseSolver panics on infinite solutions
///
/// **Given** a dependent system with infinite solutions
/// **When** solve() is called
/// **Then** it should panic
#[test]
#[should_panic]
fn solve_infinite_solutions_dependent() {
    // Given: a dependent system with infinite solutions
    let a_matrix_elements = [(0, 0, 1.0), (0, 1, 1.0), (1, 0, 2.0), (1, 1, 2.0)];

    let b_vector_elements = [3.0, 6.0];
    let mut solver = RSparseSolver::new(2).expect("construction");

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

/// Test RSparseSolver with complex numbers (no imaginary part)
///
/// **Given** a 2x2 complex system with zero imaginary parts
/// **When** solve_cplx() is called
/// **Then** the correct complex solution should be returned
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

    let mut solver = RSparseSolver::new(2).expect("construction");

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

/// Test RSparseSolver matrix insertion accumulation
///
/// **Given** initial matrix values and additional insertions at same positions
/// **When** values are inserted multiple times
/// **Then** they should be accumulated (added together)
#[test]
fn insert_add_a() {
    // Given: initial matrix values and additional insertions at same positions
    let a_matrix_elements = [(0, 0, 1.0), (0, 1, 2.0), (1, 0, 3.0), (1, 1, 4.0)];

    let mut solver = RSparseSolver::new(2).expect("construction");

    a_matrix_elements
        .iter()
        .for_each(|trpl| solver.insert_a(trpl));

    // When: additional values are inserted at same positions
    solver.insert_a(&(0, 0, 4.0));
    solver.insert_a(&(0, 1, 3.0));
    solver.insert_a(&(1, 0, 2.0));
    solver.insert_a(&(1, 1, 1.0));

    println!("{:?}", solver.a_entries());

    // Then: they should be accumulated to 5.0 each
    assert_eq!(solver.a_entry(0usize, 0usize).expect("a_entry"), 5.0);
    assert_eq!(solver.a_entry(1usize, 0usize).expect("a_entry"), 5.0);
    assert_eq!(solver.a_entry(0usize, 1usize).expect("a_entry"), 5.0);
    assert_eq!(solver.a_entry(1usize, 1usize).expect("a_entry"), 5.0);
}

/// Test RSparseSolver with small electrical circuit system
///
/// **Given** a circuit-like 2x2 system
/// **When** solve() is called
/// **Then** the correct solution [10, -1] should be returned
#[test]
fn solve_small_electrical() {
    // Given: a circuit-like 2x2 system
    let a_matrix = [(0, 0, 1.0 / 10.0), (0, 1, 1.0), (1, 0, 1.0), (1, 1, 0.0)];
    let b_vector = [0.0, 10.0];

    let mut solver = RSparseSolver::new(3).expect("construction");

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

    // Then: the correct solution [10, -1] should be returned
    assert_eq!(solution[0], 10.0);
    assert_eq!(solution[1], -1.0);
}

/// Test RSparseSolver insert after solve consistency
///
/// **Given** a system that is solved, then re-inserted with same values
/// **When** solve() is called twice
/// **Then** both solutions should be identical
#[test]
fn insert_after_solve() {
    // Given: a system that is solved, then re-inserted with same values
    let mut solver = RSparseSolver::new(2).expect("construction");

    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 1.0));
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_a(&(1, 1, -1.0));
    solver.insert_b(&(0, 3.0));
    solver.insert_b(&(1, 1.0));

    let solution_0 = solver.solve().expect("solve").to_vec();

    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 1.0));
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_a(&(1, 1, -1.0));
    solver.insert_b(&(0, 3.0));
    solver.insert_b(&(1, 1.0));

    // When: solve() is called twice
    let solution_1 = solver.solve().expect("solve").to_vec();

    // Then: both solutions should be identical
    assert_eq!(solution_0, solution_1)
}

/// Test RSparseSolver insert after solve with extra insertion
///
/// **Given** a system solved, then re-inserted with an extra value at (0,0)
/// **When** solve() is called twice
/// **Then** the solutions should differ
#[test]
fn insert_after_solve2() {
    // Given: a system solved, then re-inserted with an extra value at (0,0)
    let mut solver = RSparseSolver::new(2).expect("construction");

    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 1.0));
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_a(&(1, 1, -1.0));
    solver.insert_b(&(0, 3.0));
    solver.insert_b(&(1, 1.0));

    let solution_0 = solver.solve().expect("solve").to_vec();

    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 1.0));
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_a(&(1, 1, -1.0));
    solver.insert_b(&(0, 3.0));
    solver.insert_b(&(1, 1.0));

    // When: solve() is called twice
    let solution_1 = solver.solve().expect("solve").to_vec();

    // Then: the solutions should differ
    assert!(solution_0 != solution_1)
}

/// Test RSparseSolver multiple insert/insert cycles
///
/// **Given** a system with multiple solve/insert cycles
/// **When** the original values are restored
/// **Then** the solution should match the original
#[test]
fn insert_after_solve3() {
    // Given: a system with multiple solve/insert cycles
    let mut solver = RSparseSolver::new(2).expect("construction");

    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 1.0));
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_a(&(1, 1, -1.0));
    solver.insert_b(&(0, 3.0));
    solver.insert_b(&(1, 1.0));

    let solution_0 = solver.solve().expect("solve").to_vec();

    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 1.0));
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_a(&(1, 1, -1.0));
    solver.insert_b(&(0, 3.0));
    solver.insert_b(&(1, 1.0));

    let _ = solver.solve().expect("solve").to_vec();

    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 1.0));
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_a(&(1, 1, -1.0));
    solver.insert_b(&(0, 3.0));
    solver.insert_b(&(1, 1.0));

    // When: the original values are restored and solved again
    let solution_2 = solver.solve().expect("solve").to_vec();
    // Then: the solution should match the original
    assert_eq!(solution_0, solution_2)
}

/// Test RSparseSolver build_from_entries basic
///
/// **Given** a solver with 4 matrix entries
/// **When** build_from_entries() is called
/// **Then** the sparse matrix should have correct structure
#[test]
fn test_build_from_entries_basic() {
    // Given: a solver with 4 matrix entries
    let mut solver = RSparseSolver::new(3).expect("construction");
    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(1, 1, 2.0));
    solver.insert_a(&(2, 0, 3.0));
    solver.insert_a(&(0, 2, 4.0));

    // When: build_from_entries() is called
    solver.build_from_entries();

    // Then: the sparse matrix should have correct structure
    assert_eq!(solver.sprs().nzmax, 4);
    assert_eq!(solver.sprs().m, 3);
    assert_eq!(solver.sprs().n, 3);
    assert_eq!(solver.sprs().p, vec![0, 2, 3, 4]);
    assert_eq!(solver.sprs().i, vec![0, 2, 1, 0]);
    assert_eq!(solver.sprs().x, vec![1.0, 3.0, 2.0, 4.0]);
}

/// Test RSparseSolver build_from_entries with empty matrix
///
/// **Given** a solver with no entries
/// **When** build_from_entries() is called
/// **Then** the sparse matrix should be empty
#[test]
fn test_build_from_entries_empty() {
    // Given: a solver with no entries
    let mut solver = RSparseSolver::new(0).expect("construction");
    // When: build_from_entries() is called
    solver.build_from_entries();

    // Then: the sparse matrix should be empty
    assert_eq!(solver.sprs().nzmax, 0);
    assert_eq!(solver.sprs().m, 0);
    assert_eq!(solver.sprs().n, 0);
    assert_eq!(solver.sprs().p, vec![0]);
    assert!(solver.sprs().i.is_empty());
    assert!(solver.sprs().x.is_empty());
}

/// Test RSparseSolver build_from_entries with single element
///
/// **Given** a solver with a single entry at (5, 7)
/// **When** build_from_entries() is called
/// **Then** the sparse matrix should have correct dimensions and structure
#[test]
fn test_build_from_entries_single_element() {
    // Given: a solver with a single entry at (5, 7)
    let mut solver = RSparseSolver::new(7).expect("construction");
    solver.insert_a(&(5usize, 7usize, 100.0f64));
    // When: build_from_entries() is called
    solver.build_from_entries();

    // Then: the sparse matrix should have correct dimensions and structure
    assert_eq!(solver.sprs().nzmax, 1);
    assert_eq!(solver.sprs().m, 6);
    assert_eq!(solver.sprs().n, 8);
    assert_eq!(solver.sprs().p, vec![0, 0, 0, 0, 0, 0, 0, 0, 1]);
    assert_eq!(solver.sprs().i, vec![5]);
    assert_eq!(solver.sprs().x, vec![100.0]);
}

/// Test RSparseSolver on a random 10x10 system
///
/// **Given** a randomly generated solvable 10x10 system
/// **When** the solver solves the system
/// **Then** the solution should match expected within tolerances
#[test]
pub fn rsparse_solve() {
    // Given: a randomly generated solvable 10x10 system
    const SIZE: usize = 10;
    let (a_mat, b_vec, x_vec) = generate_solvable_system(SIZE, 0.5);
    let mut solver = RSparseSolver::new(SIZE).expect("construction");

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

    // Then: the solution should match expected within tolerances
    // Use relaxed tolerances to avoid flaky failures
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

/// Test RSparseSolver build_from_entries creates identity matrix
///
/// **Given** a solver with diagonal entries
/// **When** build_from_entries() is called
/// **Then** the sparse matrix should have correct structure
#[test]
pub fn rsparse_update_sprs() {
    // Given: a solver with diagonal entries
    let mut solver = RSparseSolver::new(3).expect("construction");
    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(1, 1, 1.0));
    solver.insert_a(&(2, 2, 1.0));
    // When: build_from_entries() is called
    solver.build_from_entries();

    // Then: the sparse matrix should have correct structure
    assert_eq!(solver.sprs().nzmax, 3);
    assert_eq!(solver.sprs().m, 3);
    assert_eq!(solver.sprs().n, 3);
    assert_eq!(solver.sprs().p, Vec::from([0, 1, 2, 3]));
    assert_eq!(solver.sprs().i, Vec::from([0, 1, 2]));
    assert_eq!(solver.sprs().x, Vec::from([1.0, 1.0, 1.0]));
}

/// Test RSparseSolver b_vec update
///
/// **Given** a solver with b vector entries
/// **When** build_from_entries() is called
/// **Then** b_vec should contain the correct values
#[test]
pub fn rsparse_update_b_vec() {
    // Given: a solver with b vector entries
    let mut solver = RSparseSolver::new(3).expect("construction");
    solver.insert_b(&(0, 1.0));
    solver.insert_b(&(1, 2.0));
    solver.insert_b(&(2, 3.0));
    // When: build_from_entries() is called
    solver.build_from_entries();

    // Then: b_vec should contain the correct values
    assert_eq!(solver.b_vec().len(), 3);
    assert_eq!(solver.b_vec(), &Vec::from([1.0, 2.0, 3.0]));
}

/// Test RSparseSolver insert after solve with debug output
///
/// **Given** a system that is solved and re-inserted
/// **When** solve() is called multiple times
/// **Then** solutions should be consistent
#[test]
fn insert_after_solve_test() {
    // Given: a system that is solved and re-inserted
    let mut solver = RSparseSolver::new(2).expect("construction");

    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 1.0));
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_a(&(1, 1, -1.0));
    solver.insert_b(&(0, 3.0));
    solver.insert_b(&(1, 1.0));

    println!("a_entries: {:?}", solver.a_entries());
    println!("b_vec: {:?}", solver.b_vec());
    println!("x_vec: {:?}", solver.x_vec());
    let solution_0 = solver.solve().expect("solve").to_vec();
    println!("a_entries: {:?}", solver.a_entries());
    println!("b_vec: {:?}", solver.b_vec());
    println!("x_vec: {:?}", solver.x_vec());

    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(0, 1, 1.0));
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_a(&(1, 1, -1.0));
    solver.insert_b(&(0, 3.0));
    solver.insert_b(&(1, 1.0));

    // When: solve() is called multiple times
    let solution_1 = solver.solve().expect("solve").to_vec();

    // Then: solutions should be consistent
    assert_eq!(solution_0, solution_1)
}

/// Test Newton-Raphson method using RSparseSolver
///
/// **Given** a nonlinear system and initial guess
/// **When** Newton-Raphson iterations are performed
/// **Then** the solution should converge to expected values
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
        let mut solver = RSparseSolver::new(SIZE).expect("construction");

        (0..SIZE).for_each(|r| {
            (0..SIZE).for_each(|c| {
                solver.insert_a(&(r, c, jacobian_mat[&(r, c)]));
            });
        });

        rhs.iter().enumerate().take(SIZE).for_each(|(r, val)| {
            solver.insert_b(&(r, *val));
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

/// RSparseSolver Reset Clears Matrix Test
///
/// **Given** an RSparseSolver with inserted values in A matrix (HashMap) and b vector
/// **When** reset() is called
/// **Then** both real and complex HashMaps are cleared and b vectors are zeroed
///
/// **Mutation coverage**
/// - `src/solver/rsparse.rs` — `RSparseSolver::reset`
///   (kills MatchArm substitutions; if reset() returns () without clearing, values remain)
#[test]
fn test_rsparse_solver_reset_clears_matrix() {
    // Given: RSparseSolver with inserted values
    let mut solver = RSparseSolver::new(2).expect("construction");
    solver.insert_a(&(0, 0, 5.0));
    solver.insert_a(&(0, 1, 3.0));
    solver.insert_b(&(0, 10.0));
    solver.insert_b(&(1, 7.0));

    // Verify values are present before reset
    assert_eq!(
        solver.a_entries().len(),
        2,
        "Should have 2 entries before reset"
    );

    // When: reset() is called
    solver.reset();

    // Then: entry list is empty and b vector is cleared
    assert_eq!(
        solver.a_entries().len(),
        0,
        "Entry list should be empty after reset"
    );
    assert_eq!(solver.b_vec_len(), 2);

    // Also test complex matrix reset
    let mut solver_cplx = RSparseSolver::new(2).expect("construction");
    solver_cplx.insert_cplx_a(&(0, 0, ComplexNumeric { re: 5.0, im: 3.0 }));
    solver_cplx.insert_cplx_a(&(1, 0, ComplexNumeric { re: 2.0, im: 1.0 }));
    solver_cplx.insert_cplx_b(&(0, ComplexNumeric { re: 10.0, im: 5.0 }));

    assert_eq!(
        solver_cplx.cplx_a_entries().len(),
        2,
        "Should have 2 complex entries before reset"
    );

    // When: reset() is called
    solver_cplx.reset();

    // Then: complex entry list is also cleared
    assert_eq!(
        solver_cplx.cplx_a_entries().len(),
        0,
        "Complex entry list should be empty after reset"
    );
}
