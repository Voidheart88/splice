//! Zero-allocation proof for the KLU-style solver's warm solve.

use crate::sim::tests::allocation::measure_allocations;
use crate::solver::Solver;
use crate::solver::SpliceKluSolver;
use crate::spot::Numeric;

/// One full assembly of a fixed 3x3 system and its solve.
fn solve_once(solver: &mut SpliceKluSolver) {
    let entries = [
        (0usize, 0usize, 2.0),
        (0, 1, -1.0),
        (1, 0, -1.0),
        (1, 1, 3.0),
        (1, 2, -1.0),
        (2, 1, -1.0),
        (2, 2, 2.0),
    ];
    let rhs: [(usize, Numeric); 3] = [(0, 1.0), (1, 1.0), (2, 1.0)];
    entries.iter().for_each(|&entry| solver.insert_a(&entry));
    rhs.iter().for_each(|&entry| solver.insert_b(&entry));
    let solution = solver.solve().expect("solve");
    assert_eq!(solution.len(), 3);
}

/// [KLU] A warm solve does not allocate
///
/// **Given** a KLU solver with a symbolic analysis, warmed by one solve
/// **When** the identical system is assembled and solved again
/// **Then** no heap allocation happens - every buffer is reused
///
/// **Characterization**
/// - Warm KLU solve must make zero heap allocations; real resource invariant.
///
/// Tags: [resource,solver]
#[test]
fn test_klu_warm_solve_does_not_allocate() {
    // Given: a warmed solver
    let pattern = [
        (0usize, 0usize),
        (0, 1),
        (1, 0),
        (1, 1),
        (1, 2),
        (2, 1),
        (2, 2),
    ];
    let mut solver = SpliceKluSolver::new(3).expect("solver");
    solver
        .try_init(pattern.to_vec(), Vec::new())
        .expect("symbolic");
    solve_once(&mut solver);

    // When: the identical solve runs again
    let stats = measure_allocations(|| solve_once(&mut solver));

    // Then: nothing was allocated
    assert_eq!(
        stats.count, 0,
        "warm solve allocated {} times ({} bytes)",
        stats.count, stats.bytes
    );
}
