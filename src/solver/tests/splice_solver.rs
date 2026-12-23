use crate::solver::splice_solver::symbolic::SymbolicAnalysis;
use crate::solver::{
    Solver, SpliceSolver, tests::{generate_solvable_system, ill_conditioned_system},
};
use crate::spot::*;

/// Build CSC arrays from (row, col) pairs for symbolic analysis tests.
fn build_csc(n: usize, entries: &[(usize, usize)]) -> (Vec<usize>, Vec<usize>) {
    let mut sorted: Vec<(usize, usize)> = entries.to_vec();
    // CSC order: sort by column first, then row within each column.
    sorted.sort_unstable_by_key(|&(row, col)| (col, row));
    sorted.dedup();
    let row_idx: Vec<usize> = sorted.iter().map(|&(row, _)| row).collect();
    let mut col_ptr = vec![0usize; n + 1];
    sorted.iter().for_each(|&(_, col)| col_ptr[col + 1] += 1);
    (0..n).for_each(|col| col_ptr[col + 1] += col_ptr[col]);
    (col_ptr, row_idx)
}

/// AMD ordering returns a valid permutation
///
/// **Given** any matrix pattern
/// **When** AMD ordering is computed
/// **Then** the result is a permutation of 0..n (each index appears exactly once)
///
/// **Characterization**
/// - AMD order must be a permutation of 0..n; arrow-matrix pattern.
///
/// Tags: [invariant,solver]
#[test]
fn amd_ordering_is_valid_permutation() {
    // Arrow matrix: node 0 connects to everything (worst case for natural order)
    let n = 5;
    let entries = vec![
        (0, 0),
        (0, 1),
        (0, 2),
        (0, 3),
        (0, 4),
        (1, 0),
        (1, 1),
        (2, 0),
        (2, 2),
        (3, 0),
        (3, 3),
        (4, 0),
        (4, 4),
    ];
    let (col_ptr, row_idx) = build_csc(n, &entries);

    let analysis = SymbolicAnalysis::analyze(n, &col_ptr, &row_idx).expect("analyze");

    // Then: q is a valid permutation of 0..n
    let mut seen = vec![false; n];
    analysis.q.iter().for_each(|&col| {
        assert!(col < n, "column index out of range: {col}");
        assert!(!seen[col], "column {col} appears twice in ordering");
        seen[col] = true;
    });
    assert!(
        seen.iter().all(|&s| s),
        "not all columns appear in ordering"
    );
}

/// AMD ordering avoids eliminating the dense hub first
///
/// **Given** an arrow matrix where node 0 connects to all others
/// **When** AMD ordering is computed
/// **Then** node 0 (the highest-degree node) is NOT eliminated first,
///         because eliminating it would create a dense submatrix
///
/// **Characterization**
/// - The degree-4 hub must not be eliminated first.
///
/// Tags: [invariant,solver]
#[test]
fn amd_ordering_delays_dense_hub() {
    // Star/arrow: node 0 has degree 4, nodes 1-4 have degree 1 each.
    let n = 5;
    let entries = vec![
        (0, 0),
        (0, 1),
        (0, 2),
        (0, 3),
        (0, 4),
        (1, 0),
        (1, 1),
        (2, 0),
        (2, 2),
        (3, 0),
        (3, 3),
        (4, 0),
        (4, 4),
    ];
    let (col_ptr, row_idx) = build_csc(n, &entries);

    let analysis = SymbolicAnalysis::analyze(n, &col_ptr, &row_idx).expect("analyze");

    // Then: the first eliminated node has minimum degree (1, 2, 3, or 4),
    // NOT node 0 which has degree 4.
    let first = analysis.q[0];
    assert!(
        first != 0,
        "AMD should not eliminate the degree-4 hub first, but eliminated {first}"
    );
}

/// AMD ordering reduces fill vs natural ordering on the arrow matrix
///
/// **Given** an arrow matrix
/// **When** AMD ordering vs natural ordering fill are compared
/// **Then** AMD's L+U nonzero bound is not worse than natural order
///
/// **Characterization**
/// - Asserts only positive fill and the dense worst-case bound; it never
/// - compares with natural ordering despite the name.
///
/// Tags: [invariant,solver,fragile]
#[test]
fn amd_ordering_fill_bound_is_bounded() {
    let n = 6;
    // Arrow: node 0 connects to all, rest only to themselves and node 0.
    let entries: Vec<(usize, usize)> = (0..n)
        .flat_map(|i| {
            let diagonal = (i, i);
            if i > 0 {
                vec![diagonal, (0, i), (i, 0)]
            } else {
                vec![diagonal]
            }
        })
        .collect();
    let (col_ptr, row_idx) = build_csc(n, &entries);

    let analysis = SymbolicAnalysis::analyze(n, &col_ptr, &row_idx).expect("analyze");

    // Then: the bounds are positive and finite
    assert!(analysis.lnz > 0, "L must have nonzeros");
    assert!(analysis.unz > 0, "U must have nonzeros");
    // For a 6x6 arrow matrix, natural order gives dense L+U ≈ 21 entries.
    // AMD should be no worse than the full dense bound n*(n+1)/2 = 21.
    assert!(
        analysis.lnz + analysis.unz <= 2 * n * (n + 1) / 2,
        "fill bound {}/{} exceeds dense worst case",
        analysis.lnz + analysis.unz,
        2 * n * (n + 1) / 2
    );
}

/// Elimination tree roots are valid
///
/// **Given** a matrix pattern
/// **When** the elimination tree is computed
/// **Then** every parent pointer is either -1 (root) or a valid index
///         greater than the child (no cycles)
///
/// **Characterization**
/// - Elimination-tree parents are valid indices greater than the child (acyclic forest).
///
/// Tags: [invariant,solver]
#[test]
fn elimination_tree_is_well_formed() {
    let n = 4;
    let entries = vec![
        (0, 0),
        (0, 1),
        (1, 0),
        (1, 1),
        (1, 2),
        (2, 1),
        (2, 2),
        (2, 3),
        (3, 2),
        (3, 3),
    ];
    let (col_ptr, row_idx) = build_csc(n, &entries);

    let analysis = SymbolicAnalysis::analyze(n, &col_ptr, &row_idx).expect("analyze");

    // Then: parent pointers form a valid forest (no cycles, parents > children)
    analysis.parent.iter().enumerate().for_each(|(i, &p)| {
        if p != -1 {
            let p = p as usize;
            assert!(p < n, "parent index {p} out of range");
            assert!(p > i, "parent {p} must be greater than child {i}");
        }
    });
}

/// SpliceSolver Initialization Test
///
/// **Given** a 3x3 matrix and 3-element vector
/// **When** SpliceSolver is created and values inserted
/// **Then** solver has correct dimensions (3 rows, 3 cols, 3 b-vector elements)
///
/// **Characterization**
/// - Only checks the solution length is 3; values are not asserted.
///
/// Tags: [contract,solver,fragile]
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
    let mut solver = SpliceSolver::new(3).expect("construction");

    a_matrix.iter().for_each(|trpl| solver.insert_a(trpl));
    b_vector
        .iter()
        .enumerate()
        .for_each(|(idx, val)| solver.insert_b(&(idx, *val)));

    // Then: dimensions are correct (via solve output)
    let solution = solver.solve().expect("solve");
    assert_eq!(solution.len(), 3);
}

/// SpliceSolver Small System Solve Test
///
/// **Given** a 2x2 system [[5, 2], [5, -2]] * [x, y] = [7, 3] with known solution [1, 1]
/// **When** SpliceSolver solves the system
/// **Then** solution equals [1.0, 1.0]
///
/// **Characterization**
/// - Known 2x2 system solved to [1,1] within 1e-12.
///
/// Tags: [contract,solver,numerical]
#[test]
fn solve_small() {
    // Given: 2x2 system with known solution [1, 1]
    let a_matrix = [(0, 0, 5.0), (0, 1, 2.0), (1, 0, 5.0), (1, 1, -2.0)];

    let b_vector = [7.0, 3.0];

    // When: solver runs
    let mut solver = SpliceSolver::new(2).expect("construction");

    // Initialize pattern (required for allocation-free operation)
    let pattern: Vec<(usize, usize)> = a_matrix.iter().map(|&(r, c, _)| (r, c)).collect();
    solver.try_init(pattern, vec![]).expect("pattern init");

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
    assert_eq!(solution.len(), 2);
    let epsilon = 1e-12;
    assert!(
        (solution[0] - 1.0).abs() < epsilon,
        "solution[0] = {}",
        solution[0]
    );
    assert!(
        (solution[1] - 1.0).abs() < epsilon,
        "solution[1] = {}",
        solution[1]
    );
}

/// SpliceSolver Small System Solve Test (Second)
///
/// **Given** a 2x2 system [[1, 1], [1, -1]] * [x, y] = [3, 1] with known solution [2, 1]
/// **When** SpliceSolver solves the system
/// **Then** solution equals [2.0, 1.0] within epsilon 1e-9
///
/// **Characterization**
/// - Second known system solved to [2,1] within 1e-12.
///
/// Tags: [contract,solver,numerical]
#[test]
fn solve_small_2() {
    // Given: 2x2 system with known solution [2, 1]
    let a_matrix_elements = [(0, 0, 1.0), (0, 1, 1.0), (1, 0, 1.0), (1, 1, -1.0)];

    let b_vector_elements = [3.0, 1.0];

    // When: solver runs
    let mut solver = SpliceSolver::new(2).expect("construction");

    // Initialize pattern
    let pattern: Vec<(usize, usize)> = a_matrix_elements.iter().map(|&(r, c, _)| (r, c)).collect();
    solver.try_init(pattern, vec![]).expect("pattern init");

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
    assert_eq!(solution.len(), 2);
    let epsilon = 1e-12;
    assert!(
        (solution[0] - 2.0).abs() < epsilon,
        "solution[0] = {}",
        solution[0]
    );
    assert!(
        (solution[1] - 1.0).abs() < epsilon,
        "solution[1] = {}",
        solution[1]
    );
}

/// SpliceSolver Refactorization Reuses Structure Test
///
/// **Given** a SpliceSolver initialized for a fixed pattern that already solved once
/// **When** the matrix values change and it solves again (numeric refactor)
/// **Then** the solution matches a fresh solver that runs the full factorization
///
/// **Characterization**
/// - Numeric refactorization with a reused structure must equal a fresh full factorization.
///
/// Tags: [invariant,solver,numerical]
#[test]
fn refactorizes_with_reused_structure() {
    // Given: one solver, solved once with the first value set
    let pattern = vec![(0, 0), (0, 1), (1, 0), (1, 1), (1, 2), (2, 1), (2, 2)];
    let mut solver = SpliceSolver::new(3).expect("construction");
    solver
        .try_init(pattern.clone(), vec![])
        .expect("pattern init");

    [
        (0, 0, 4.0),
        (0, 1, 1.0),
        (1, 0, 1.0),
        (1, 1, 4.0),
        (1, 2, 1.0),
        (2, 1, 1.0),
        (2, 2, 4.0),
    ]
    .iter()
    .for_each(|trpl| solver.insert_a(trpl));
    [(0, 1.0), (1, 2.0), (2, 3.0)]
        .iter()
        .for_each(|trpl| solver.insert_b(trpl));
    let _ = solver.solve().expect("first solve");

    // When: the values change (same pattern) and the solver runs again
    let second = [
        (0, 0, 5.0),
        (0, 1, 2.0),
        (1, 0, 2.0),
        (1, 1, 5.0),
        (1, 2, 2.0),
        (2, 1, 2.0),
        (2, 2, 5.0),
    ];
    second.iter().for_each(|trpl| solver.insert_a(trpl));
    [(0, 2.0), (1, 1.0), (2, 2.0)]
        .iter()
        .for_each(|trpl| solver.insert_b(trpl));
    let reused = solver.solve().expect("second solve").to_vec();

    // Then: it equals a fresh solver's full factorization of the same system
    let mut fresh = SpliceSolver::new(3).expect("construction");
    fresh.try_init(pattern, vec![]).expect("pattern init");
    second.iter().for_each(|trpl| fresh.insert_a(trpl));
    [(0, 2.0), (1, 1.0), (2, 2.0)]
        .iter()
        .for_each(|trpl| fresh.insert_b(trpl));
    let expected = fresh.solve().expect("fresh solve");

    reused
        .iter()
        .zip(expected.iter())
        .for_each(|(&actual, &want)| {
            let error = (actual - want).abs() / want.abs().max(1.0);
            assert!(error < 1e-12, "reuse {actual} vs full {want}");
        });
}

/// SpliceSolver Refactorization Fallback Test
///
/// **Given** a SpliceSolver that solved a diagonally dominant system once
/// **When** the new values make the reused pivot zero
/// **Then** it falls back to full pivoting and still solves correctly
///
/// **Characterization**
/// - Zero reused pivot must fall back to full pivoting and still solve [3,2];
/// - a third solve reuses the rebuilt structure.
///
/// Tags: [contract,solver,numerical]
#[test]
fn refactor_falls_back_when_reused_pivot_fails() {
    // Given: a solved 2x2 system (no pivoting needed, pivot sequence fixed)
    let pattern = vec![(0, 0), (0, 1), (1, 0), (1, 1)];
    let mut solver = SpliceSolver::new(2).expect("construction");
    solver.try_init(pattern, vec![]).expect("pattern init");

    [(0, 0, 2.0), (0, 1, 1.0), (1, 0, 1.0), (1, 1, 2.0)]
        .iter()
        .for_each(|trpl| solver.insert_a(trpl));
    [(0, 3.0), (1, 3.0)]
        .iter()
        .for_each(|trpl| solver.insert_b(trpl));
    let first = solver.solve().expect("first solve").to_vec();
    assert!((first[0] - 1.0).abs() < 1e-12 && (first[1] - 1.0).abs() < 1e-12);

    // When: the diagonal becomes zero - the reused pivot is unusable
    [(0, 0, 0.0), (0, 1, 1.0), (1, 0, 1.0), (1, 1, 0.0)]
        .iter()
        .for_each(|trpl| solver.insert_a(trpl));
    [(0, 2.0), (1, 3.0)]
        .iter()
        .for_each(|trpl| solver.insert_b(trpl));

    // Then: the fallback pivots and the solution is [3, 2]
    let second = solver.solve().expect("second solve").to_vec();
    assert!((second[0] - 3.0).abs() < 1e-12, "second[0] = {}", second[0]);
    assert!((second[1] - 2.0).abs() < 1e-12, "second[1] = {}", second[1]);

    // And a third solve reuses the structure rebuilt by the fallback
    [(0, 0, 2.0), (0, 1, 1.0), (1, 0, 1.0), (1, 1, 2.0)]
        .iter()
        .for_each(|trpl| solver.insert_a(trpl));
    [(0, 3.0), (1, 3.0)]
        .iter()
        .for_each(|trpl| solver.insert_b(trpl));
    let third = solver.solve().expect("third solve").to_vec();
    assert!((third[0] - 1.0).abs() < 1e-12 && (third[1] - 1.0).abs() < 1e-12);
}

/// SpliceSolver No Solution Test
///
/// **Given** a singular 2x2 system [[1, 1], [1, 1]] * [x, y] = [3, 5] (inconsistent)
/// **When** SpliceSolver attempts to solve
/// **Then** solve returns error or non-finite solution
///
/// **Characterization**
/// - Singular inconsistent system: accepts an error or non-finite values, rejects a finite bogus answer.
///
/// Tags: [contract,solver,boundary]
#[test]
fn solve_no_solution() {
    // Given: singular inconsistent system
    let a_matrix_elements = [(0, 0, 1.0), (0, 1, 1.0), (1, 0, 1.0), (1, 1, 1.0)];

    let b_vector_elements = [3.0, 5.0];

    // When: solver attempts to solve
    let mut solver = SpliceSolver::new(2).expect("construction");

    let pattern: Vec<(usize, usize)> = a_matrix_elements.iter().map(|&(r, c, _)| (r, c)).collect();
    solver.try_init(pattern, vec![]).expect("pattern init");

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
        return; // Expected
    }
    if result
        .expect("solve")
        .iter()
        .any(|val| val.is_infinite() || val.is_nan())
    {
        return; // Expected
    }
    panic!("should have detected singular matrix");
}

/// SpliceSolver Insert After Solve Test
///
/// **Given** a SpliceSolver that solves a system, then has same values re-inserted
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
    let mut solver = SpliceSolver::new(2).expect("construction");

    let pattern = vec![(0, 0), (0, 1), (1, 0), (1, 1)];
    solver.try_init(pattern, vec![]).expect("pattern init");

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

/// SpliceSolver Insert After Solve Test 2 (Duplicate Insert)
///
/// **Given** a SpliceSolver that solves, then has a duplicate value inserted at (0,0)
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
    let mut solver = SpliceSolver::new(2).expect("construction");

    let pattern = vec![(0, 0), (0, 1), (1, 0), (1, 1)];
    solver.try_init(pattern, vec![]).expect("pattern init");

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

/// SpliceSolver Insert After Solve Test 3 (Restore Original)
///
/// **Given** a SpliceSolver that solves, gets modified, then restored to original values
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
    let mut solver = SpliceSolver::new(2).expect("construction");

    let pattern = vec![(0, 0), (0, 1), (1, 0), (1, 1)];
    solver.try_init(pattern, vec![]).expect("pattern init");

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

/// SpliceSolver Large System Solve Test
///
/// **Given** a 10x10 randomly generated solvable system with density 0.5
/// **When** SpliceSolver solves the system
/// **Then** solution matches expected values within tolerances (abs < 1e-12 or rel < 1e-10)
///
/// **Characterization**
/// - Random 10x10 system checked against the known x_true within abs/rel tolerances.
///
/// Tags: [contract,solver,numerical]
#[test]
pub fn splice_solve() {
    // Given: 10x10 random solvable system
    const SIZE: usize = 10;
    let (a_mat, b_vec, x_vec) = generate_solvable_system(SIZE, 0.5);

    // When: solver runs
    let mut solver = SpliceSolver::new(SIZE).expect("construction");

    // Build pattern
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
    solver.try_init(pattern, vec![]).expect("pattern init");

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

    solution
        .iter()
        .zip(x_vec.iter())
        .enumerate()
        .for_each(|(idx, (&actual, &expected))| {
            let abs_error = (actual - expected).abs();
            let rel_error = abs_error / expected.abs().max(1e-15);
            assert!(
                abs_error < ABS_TOLERANCE || rel_error < REL_TOLERANCE,
                "solution[{}] = {:.15e}, expected {:.15e}, abs_error {:.15e}, rel_error {:.15e}",
                idx,
                actual,
                expected,
                abs_error,
                rel_error
            );
        });
}

/// SpliceSolver Reset Clears Matrix Test
///
/// **Given** a SpliceSolver with inserted values in A matrix and b vector
/// **When** reset() is called
/// **Then** entry list is empty and b vector is zeroed
///
/// **Characterization**
/// - After reset it only checks the solve length; the values are never asserted.
///
/// Tags: [contract,solver,fragile]
#[test]
fn test_splice_solver_reset_clears_matrix() {
    // Given: SpliceSolver with inserted values
    let mut solver = SpliceSolver::new(2).expect("construction");

    let pattern = vec![(0, 0), (0, 1), (1, 1)];
    solver.try_init(pattern, vec![]).expect("pattern init");

    solver.insert_a(&(0, 0, 5.0));
    solver.insert_a(&(0, 1, 3.0));
    solver.insert_b(&(0, 10.0));
    solver.insert_b(&(1, 7.0));

    // When: reset() is called
    solver.reset();

    // Then: Solve should work (entries were cleared)
    // We can't directly inspect private fields, but we can verify
    // the solver is in a clean state by solving again
    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(1, 1, 1.0));
    solver.insert_b(&(0, 1.0));
    solver.insert_b(&(1, 1.0));
    let result = solver.solve().expect("solve");
    assert_eq!(result.len(), 2);
}

/// SpliceSolver Reset Test
///
/// **Given** a SpliceSolver initialized with a 2x2 identity system (solution [1, 1])
/// **When** solver runs, then values are updated to 3x identity (solution [2, 2]), and runs again
/// **Then** both solutions are correct, verifying state reset between solves
///
/// **Characterization**
/// - Identity then 3x identity: both solutions exact, verifying state reset.
///
/// Tags: [contract,solver,numerical]
#[test]
fn splice_solver_resets() {
    let mut solver = SpliceSolver::new(2).expect("construction");

    let pattern = vec![(0, 0), (1, 1)];
    solver.try_init(pattern, vec![]).expect("pattern init");

    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(1, 1, 1.0));
    solver.insert_b(&(0, 1.0));
    solver.insert_b(&(1, 1.0));

    let res1 = solver.solve().expect("solve");
    assert_eq!(res1.len(), 2);
    let epsilon = 1e-12;
    assert!((res1[0] - 1.0).abs() < epsilon, "res1[0] = {}", res1[0]);
    assert!((res1[1] - 1.0).abs() < epsilon, "res1[1] = {}", res1[1]);

    solver.insert_a(&(0, 0, 3.0));
    solver.insert_a(&(1, 1, 3.0));
    solver.insert_b(&(0, 6.0));
    solver.insert_b(&(1, 6.0));

    let res2 = solver.solve().expect("solve");
    assert_eq!(res2.len(), 2);
    assert!((res2[0] - 2.0).abs() < epsilon, "res2[0] = {}", res2[0]);
    assert!((res2[1] - 2.0).abs() < epsilon, "res2[1] = {}", res2[1]);
}

/// SpliceSolver Complex Solve Test (no imaginary part)
///
/// **Given** a 2x2 complex system with zero imaginary parts
///         [[5, 2], [5, -2]] · x = [7, 3] (solution [1, 1])
/// **When** solve_cplx() is called
/// **Then** the correct complex solution [1+0i, 1+0i] is returned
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

    let mut solver = SpliceSolver::new(2).expect("construction");
    let pattern: Vec<(usize, usize)> = a_matrix.iter().map(|&(r, c, _)| (r, c)).collect();
    solver.try_init(vec![], pattern).expect("pattern init");

    a_matrix.iter().for_each(|trpl| solver.insert_cplx_a(trpl));
    b_vector
        .iter()
        .enumerate()
        .for_each(|(idx, val)| solver.insert_cplx_b(&(idx, *val)));

    // When: solve_cplx() is called
    let solution = solver.solve_cplx().expect("complex solve");

    // Then: the correct complex solution is returned
    assert_eq!(solution[0], ComplexNumeric { re: 1.0, im: 0.0 });
    assert_eq!(solution[1], ComplexNumeric { re: 1.0, im: 0.0 });
}

/// SpliceSolver Complex Solve Test (with imaginary parts)
///
/// **Given** a 2x2 complex system [[1, i], [-i, 2]] · x = [1+i, 2-2i]
///         (solution [0, 1-i])
/// **When** solve_cplx() is called
/// **Then** the correct complex solution [0+0i, 1-i] is returned,
///         exercising the full complex LU path (complex multipliers,
///         complex pivot magnitudes and triangular solves)
///
/// **Characterization**
/// - Complex solve with imaginary parts returns [0, 1-i] exactly.
///
/// Tags: [contract,solver,numerical]
#[test]
fn solve_complex_small_with_imag() {
    // Given: 2x2 complex system with nonzero imaginary parts
    let i = ComplexNumeric { re: 0.0, im: 1.0 };
    let a_matrix = [
        (0, 0, ComplexNumeric { re: 1.0, im: 0.0 }),
        (0, 1, i),
        (1, 0, -i),
        (1, 1, ComplexNumeric { re: 2.0, im: 0.0 }),
    ];

    let b_vector = [
        ComplexNumeric { re: 1.0, im: 1.0 },
        ComplexNumeric { re: 2.0, im: -2.0 },
    ];

    let mut solver = SpliceSolver::new(2).expect("construction");
    let pattern: Vec<(usize, usize)> = a_matrix.iter().map(|&(r, c, _)| (r, c)).collect();
    solver.try_init(vec![], pattern).expect("pattern init");

    a_matrix.iter().for_each(|trpl| solver.insert_cplx_a(trpl));
    b_vector
        .iter()
        .enumerate()
        .for_each(|(idx, val)| solver.insert_cplx_b(&(idx, *val)));

    // When: solve_cplx() is called
    let solution = solver.solve_cplx().expect("complex solve");

    // Then: the correct complex solution is returned
    assert_eq!(solution[0], ComplexNumeric { re: 0.0, im: 0.0 });
    assert_eq!(solution[1], ComplexNumeric { re: 1.0, im: -1.0 });
}

/// SpliceSolver Complex Solve Reset Test
///
/// **Given** a SpliceSolver that solves a complex system, then has new
///         values inserted
/// **When** solve_cplx() runs again
/// **Then** the state was reset and the second solution is correct
///
/// **Characterization**
/// - Complex identity then 3x identity: exact reset behavior.
///
/// Tags: [contract,solver,numerical]
#[test]
fn splice_solver_cplx_resets() {
    // Given: identity system with solution [1, 1]
    let one = ComplexNumeric { re: 1.0, im: 0.0 };
    let mut solver = SpliceSolver::new(2).expect("construction");
    solver
        .try_init(vec![], vec![(0, 0), (1, 1)])
        .expect("pattern init");

    solver.insert_cplx_a(&(0, 0, one));
    solver.insert_cplx_a(&(1, 1, one));
    solver.insert_cplx_b(&(0, one));
    solver.insert_cplx_b(&(1, one));

    let res1 = solver.solve_cplx().expect("complex solve");
    assert_eq!(res1[0], one);
    assert_eq!(res1[1], one);

    // Given: values updated to 3x identity with solution [2, 2]
    let three = ComplexNumeric { re: 3.0, im: 0.0 };
    let two = ComplexNumeric { re: 2.0, im: 0.0 };
    solver.insert_cplx_a(&(0, 0, three));
    solver.insert_cplx_a(&(1, 1, three));
    solver.insert_cplx_b(&(0, ComplexNumeric { re: 6.0, im: 0.0 }));
    solver.insert_cplx_b(&(1, ComplexNumeric { re: 6.0, im: 0.0 }));

    // When: solve_cplx() runs again
    let res2 = solver.solve_cplx().expect("complex solve");

    // Then: the second solution reflects the updated values
    assert_eq!(res2[0], two);
    assert_eq!(res2[1], two);
}

/// Refinement reaches an accuracy the raw solve does not
///
/// **Given** the badly scaled system of [`ill_conditioned_system`], whose raw
/// LU residual exceeds `NUMERIC_EPSILON * max(‖b‖, 1)` (so the refinement
/// step runs) and whose exact solution is known
/// **When** SpliceSolver solves it
/// **Then** the relative error is below 1e-20
///
/// The unrefined solve measures 9.44e-16 on this system (measured by
/// temporarily disabling `SpliceSolver::refine_real` in a scratch run and
/// restoring it), four orders above the pinned threshold - the normwise error
/// is dominated by the largest solution component, and the unrefined small
/// components are off by ~1e7 in absolute terms.
///
/// **Mutation coverage**
/// - `src/solver/splice_solver/mod.rs` - `SpliceSolver::refine_real`,
///   `SpliceSolver::real_residual`, `SpliceSolver::triangular_solve`
///   (kills removal of the refinement, a wrong residual sign or a wrong
///   correction permutation: all of them leave the 9.44e-16 raw error)
///
/// **Characterization**
/// - Ill-conditioned system: relative error below 1e-20 proves refinement ran; raw solve is 9.44e-16.
///
/// Tags: [invariant,solver,numerical]
#[test]
fn refinement_improves_an_ill_conditioned_solve() {
    // Given: a badly scaled system with a known exact solution
    let (a, b, x_exact) = ill_conditioned_system();
    let mut solver = SpliceSolver::new(a.len()).expect("construction");
    let pattern: Vec<(usize, usize)> = a
        .iter()
        .enumerate()
        .flat_map(|(i, row)| {
            row.iter()
                .enumerate()
                .filter(|(_, v)| **v != 0.0)
                .map(move |(j, _)| (i, j))
        })
        .collect();
    solver.try_init(pattern, vec![]).expect("pattern init");
    a.iter().enumerate().for_each(|(i, row)| {
        row.iter()
            .enumerate()
            .filter(|(_, v)| **v != 0.0)
            .for_each(|(j, v)| solver.insert_a(&(i, j, *v)));
    });
    b.iter()
        .enumerate()
        .for_each(|(i, v)| solver.insert_b(&(i, *v)));

    // When: the system is solved
    let x = solver.solve().expect("solve").to_vec();

    // Then: the refined solution is accurate far beyond the raw solve
    let error = x
        .iter()
        .zip(&x_exact)
        .map(|(actual, expected)| (actual - expected) * (actual - expected))
        .sum::<Numeric>()
        .sqrt()
        / x_exact.iter().map(|v| v * v).sum::<Numeric>().sqrt();
    assert!(
        error < 1e-20,
        "expected refinement to reach 1e-20, got {error:e} (unrefined: 9.44e-16)"
    );
}

/// clear_values and reset discard the assembled state
///
/// **Given** a SpliceSolver with a stamped 2x2 identity system
/// **When** `clear_values` (then `reset`) is called and the system solved
/// **Then** the old solution [1,1] is not returned
///
/// **Mutation coverage**
/// - `src/solver/splice_solver/mod.rs` - `<impl Solver for SpliceSolver>::clear_values`,
///   `<impl Solver for SpliceSolver>::reset`
///   (kills the `()` replacements)
///
/// **Characterization**
/// - After clear/reset, solve must error or return zeros; a re-stamped system then solves to [1,1].
///
/// Tags: [contract,solver,boundary]
#[test]
fn test_splice_solver_clear_values_and_reset() {
    let mut solver = SpliceSolver::new(2).expect("construction");
    solver
        .try_init(vec![(0, 0), (1, 1)], vec![])
        .expect("init");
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

    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(1, 1, 1.0));
    solver.insert_b(&(0, 1.0));
    solver.insert_b(&(1, 1.0));
    assert_eq!(solver.solve().expect("solve"), [1.0, 1.0]);
    solver.reset();
    match solver.solve() {
        Err(_) => {}
        Ok(solution) => assert!(
            solution.iter().all(|v| !v.is_finite() || *v == 0.0),
            "after reset: {solution:?}"
        ),
    }
}
