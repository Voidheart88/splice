//! Numeric factorization tests for the KLU-style solver.

use crate::solver::SpliceKluSolver;
use crate::solver::Solver;

/// [KLU] Solves a small resistive system
#[test]
fn test_klu_solves_resistive_system() {
    // Given: A = [[2,-1,0],[-1,3,-1],[0,-1,2]] with x = [1,1,1], so b = [1,1,1]
    let entries = [
        (0usize, 0usize, 2.0),
        (0, 1, -1.0),
        (1, 0, -1.0),
        (1, 1, 3.0),
        (1, 2, -1.0),
        (2, 1, -1.0),
        (2, 2, 2.0),
    ];
    let mut solver = SpliceKluSolver::new(3).expect("solver");
    let pattern: Vec<(usize, usize)> = entries.iter().map(|&(row, col, _)| (row, col)).collect();
    solver.try_init(pattern, Vec::new()).expect("symbolic");
    entries.iter().for_each(|&entry| solver.insert_a(&entry));
    [(0usize, 1.0), (1, 1.0), (2, 1.0)]
        .iter()
        .for_each(|&entry| solver.insert_b(&entry));

    // When: the system is solved
    let x = solver.solve().expect("solve").to_vec();

    // Then: the known solution comes back
    [1.0, 1.0, 1.0]
        .iter()
        .zip(&x)
        .for_each(|(expected, actual)| assert!((expected - actual).abs() < 1e-12, "x={x:?}"));
}

/// [KLU] Pivots when the diagonal is zero
#[test]
fn test_klu_pivots_on_zero_diagonal() {
    // Given: A = [[0,1],[1,0]], b = [1,2] -> x = [2,1]
    let mut solver = SpliceKluSolver::new(2).expect("solver");
    solver
        .try_init(vec![(0, 1), (1, 0)], Vec::new())
        .expect("symbolic");
    solver.insert_a(&(0, 1, 1.0));
    solver.insert_a(&(1, 0, 1.0));
    solver.insert_b(&(0, 1.0));
    solver.insert_b(&(1, 2.0));

    // When: the system is solved
    let x = solver.solve().expect("solve").to_vec();

    // Then: the row swap was applied
    assert!(
        (x[0] - 2.0).abs() < 1e-12 && (x[1] - 1.0).abs() < 1e-12,
        "x={x:?}"
    );
}

/// [KLU] Matches the dense faer solver on a tridiagonal system
#[test]
fn test_klu_matches_faer_on_tridiagonal() {
    use crate::solver::FaerSolver;
    use crate::spot::Numeric;

    // Given: a diagonally dominant tridiagonal system
    let n = 6usize;
    let mut entries: Vec<(usize, usize, Numeric)> = Vec::new();
    (0..n).for_each(|i| {
        entries.push((i, i, 4.0));
        if i > 0 {
            entries.push((i, i - 1, -1.0));
            entries.push((i - 1, i, -1.0));
        }
    });
    let pattern: Vec<(usize, usize)> = entries.iter().map(|&(row, col, _)| (row, col)).collect();
    let rhs: Vec<(usize, Numeric)> = (0..n).map(|i| (i, (i + 1) as Numeric)).collect();

    let solve_with = |mut solver: Box<dyn Solver>| -> Vec<Numeric> {
        solver.try_init(pattern.clone(), Vec::new()).expect("init");
        entries.iter().for_each(|&entry| solver.insert_a(&entry));
        rhs.iter().for_each(|&entry| solver.insert_b(&entry));
        solver.solve().expect("solve").to_vec()
    };

    // When: both solvers run
    let klu = solve_with(Box::new(SpliceKluSolver::new(n).expect("new")));
    let faer = solve_with(Box::new(FaerSolver::new(n).expect("new")));

    // Then: every node agrees within 1e-9
    klu.iter()
        .zip(&faer)
        .for_each(|(a, b)| assert!((a - b).abs() < 1e-9, "klu={klu:?} faer={faer:?}"));
}

/// [KLU] Solves a complex system exactly
#[test]
fn test_klu_solves_complex_system() {
    use crate::spot::ComplexNumeric;

    // Given: A = [[1+i, 2], [-1, 1-i]] with x = [1, i], so b = [1+3i, i]
    let entries = [
        (0usize, 0usize, ComplexNumeric::new(1.0, 1.0)),
        (0, 1, ComplexNumeric::new(2.0, 0.0)),
        (1, 0, ComplexNumeric::new(-1.0, 0.0)),
        (1, 1, ComplexNumeric::new(1.0, -1.0)),
    ];
    let mut solver = SpliceKluSolver::new(2).expect("solver");
    let pattern: Vec<(usize, usize)> = entries.iter().map(|&(row, col, _)| (row, col)).collect();
    solver.try_init(pattern, Vec::new()).expect("symbolic");
    entries.iter().for_each(|&entry| solver.insert_cplx_a(&entry));
    solver.insert_cplx_b(&(0, ComplexNumeric::new(1.0, 3.0)));
    solver.insert_cplx_b(&(1, ComplexNumeric::new(0.0, 1.0)));

    // When: the complex system is solved
    let x = solver.solve_cplx().expect("solve").to_vec();

    // Then: the known solution comes back
    assert!(
        (x[0] - ComplexNumeric::new(1.0, 0.0)).norm() < 1e-12,
        "x={x:?}"
    );
    assert!(
        (x[1] - ComplexNumeric::new(0.0, 1.0)).norm() < 1e-12,
        "x={x:?}"
    );
}
