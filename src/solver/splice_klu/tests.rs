//! Unit tests for the KLU solver entry points and their bookkeeping.

use super::*;

use crate::solver::Solver;
use crate::spot::{ComplexNumeric, Numeric};

/// Solves one real system through the whole solver.
fn solve_real(
    n: usize,
    entries: &[(usize, usize, Numeric)],
    b: &[(usize, Numeric)],
) -> Result<Vec<Numeric>, SolverError> {
    let mut solver = SpliceKluSolver::new(n).expect("solver");
    let pattern: Vec<(usize, usize)> = entries.iter().map(|&(row, col, _)| (row, col)).collect();
    solver.try_init(pattern, Vec::new()).expect("symbolic");
    entries.iter().for_each(|&entry| solver.insert_a(&entry));
    b.iter().for_each(|&entry| solver.insert_b(&entry));
    solver.solve().map(<[Numeric]>::to_vec)
}

/// [KLU] Duplicate right-hand-side entries accumulate
///
/// **Given** A = diag(2, 3) and b entries (0, 3), (0, 4), (1, 5)
/// **When** the system is solved
/// **Then** b is the sum [7, 5] and x is exactly [3.5, 5/3]
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/mod.rs` - `<impl Solver for SpliceKluSolver>::solve`
///   (kills `+=` -> `-=`/`*=` at both RHS assembly sites: the entries of one
///   row must be summed, not subtracted or multiplied)
#[test]
fn solve_accumulates_duplicate_rhs_entries() {
    let entries = [(0usize, 0usize, 2.0), (1, 1, 3.0)];
    let b = [(0usize, 3.0), (0, 4.0), (1, 5.0)];
    let x = solve_real(2, &entries, &b).expect("solve");
    assert_eq!(x, vec![3.5, 5.0 / 3.0]);
}

/// [KLU] The second solve refines an inexact first solution
///
/// **Given** A = [[4, 1], [2, 3]] and b = [1, 2], whose solution
/// [0.1, 0.6] is not representable exactly
/// **When** the system is solved
/// **Then** x is [0.1, 0.6] within 1e-12
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/mod.rs` - `<impl Solver for SpliceKluSolver>::solve`
///   (kills `x += rhs` -> `x *= rhs` and deleting the `-` of the residual
///   `mul_add`: with a non-zero correction the product collapses to ~0 and
///   the wrong residual sign doubles the error)
#[test]
fn solve_refines_towards_the_exact_solution() {
    let entries = [
        (0usize, 0usize, 4.0),
        (0, 1, 1.0),
        (1, 0, 2.0),
        (1, 1, 3.0),
    ];
    let b = [(0usize, 1.0), (1, 2.0)];
    let x = solve_real(2, &entries, &b).expect("solve");
    x.iter()
        .zip([0.1, 0.6])
        .for_each(|(actual, expected)| assert!((actual - expected).abs() < 1e-12, "x={x:?}"));
}

/// [KLU] After a solve the assembled entries are cleared
///
/// **Given** a solved 2x2 diagonal system
/// **When** `solve` is called a second time without new entries
/// **Then** it fails: the matrix is empty and therefore singular
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/mod.rs` - `<impl Solver for SpliceKluSolver>::clear_values`
///   (kills the no-op replacement: keeping the old entries would factor the
///   old matrix again and return Ok)
#[test]
fn clear_values_empties_after_solve() {
    let mut solver = SpliceKluSolver::new(2).expect("solver");
    solver
        .try_init(vec![(0, 0), (1, 1)], Vec::new())
        .expect("symbolic");
    solver.insert_a(&(0, 0, 2.0));
    solver.insert_a(&(1, 1, 3.0));
    solver.insert_b(&(0, 2.0));
    solver.insert_b(&(1, 3.0));
    assert_eq!(solver.solve().expect("first solve").to_vec(), vec![1.0, 1.0]);
    assert!(solver.solve().is_err(), "the second solve has no entries");
}

/// [KLU] Reset drops pending entries but keeps the symbolic structure
///
/// **Given** inserted entries for a 2x2 diagonal system
/// **When** `reset` is called before solving
/// **Then** the solve fails on the empty singular matrix
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/mod.rs` - `<impl Solver for SpliceKluSolver>::reset`
///   (kills the no-op replacement: reset must clear the pending entries)
#[test]
fn reset_clears_pending_entries() {
    let mut solver = SpliceKluSolver::new(2).expect("solver");
    solver
        .try_init(vec![(0, 0), (1, 1)], Vec::new())
        .expect("symbolic");
    solver.insert_a(&(0, 0, 2.0));
    solver.insert_a(&(1, 1, 3.0));
    solver.insert_b(&(0, 2.0));
    solver.insert_b(&(1, 3.0));
    solver.reset();
    assert!(solver.solve().is_err(), "reset must drop the entries");
}

/// [KLU] Entries assembled out of row order still factor correctly
///
/// **Given** A = [[2, 1], [1, 2]] inserted column by column in reverse row
/// order and b = [3, 3]
/// **When** the system is solved
/// **Then** x is exactly [1, 1] (the columns must be sorted by row)
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/mod.rs` - `SpliceKluSolver::assemble_real`
///   (kills the no-op replacement: unsorted columns would be misread by the
///   scatter)
#[test]
fn assemble_real_sorts_by_row() {
    let entries = [
        (1usize, 0usize, 1.0),
        (0, 0, 2.0),
        (1, 1, 2.0),
        (0, 1, 1.0),
    ];
    let b = [(0usize, 3.0), (1, 3.0)];
    let x = solve_real(2, &entries, &b).expect("solve");
    assert_eq!(x, vec![1.0, 1.0]);
}

/// [KLU] The complex path accumulates duplicate RHS entries too
///
/// **Given** A = diag(2i, 3) and complex b entries (0, i), (0, i), (1, 3)
/// **When** `solve_cplx` runs
/// **Then** x is [1, 1] (the two i entries sum to 2i = 2i * 1)
///
/// **Mutation coverage**
/// - `src/solver/splice_klu/mod.rs` - `<impl Solver for SpliceKluSolver>::solve_cplx`
///   (kills `+=` -> `-=`/`*=` on the complex RHS, the `!factored` deletion
///   and the Ok(...) return replacements)
#[test]
fn solve_cplx_accumulates_duplicate_rhs_entries() {
    let mut solver = SpliceKluSolver::new(2).expect("solver");
    solver
        .try_init(vec![(0, 0), (1, 1)], Vec::new())
        .expect("symbolic");
    solver.insert_cplx_a(&(0, 0, ComplexNumeric::new(0.0, 2.0)));
    solver.insert_cplx_a(&(1, 1, ComplexNumeric::new(3.0, 0.0)));
    solver.insert_cplx_b(&(0, ComplexNumeric::new(0.0, 1.0)));
    solver.insert_cplx_b(&(0, ComplexNumeric::new(0.0, 1.0)));
    solver.insert_cplx_b(&(1, ComplexNumeric::new(3.0, 0.0)));
    let x = solver.solve_cplx().expect("solve").to_vec();
    assert_eq!(x, vec![ComplexNumeric::new(1.0, 0.0), ComplexNumeric::new(1.0, 0.0)]);
}
