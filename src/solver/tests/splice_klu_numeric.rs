//! Numeric factorization tests for the KLU-style solver.

use crate::solver::Solver;
use crate::solver::SpliceKluSolver;

/// [KLU] Solves a small resistive system
///
/// **Characterization**
/// - Known SPD system with x=[1,1,1] returns the exact solution.
///
/// Tags: [contract,solver,numerical]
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
///
/// **Characterization**
/// - Zero diagonal forces a row swap; x=[2,1] verifies it.
///
/// Tags: [contract,solver,numerical]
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
///
/// **Characterization**
/// - 100-node tridiagonal compared with faer within 1e-9; cross-backend oracle.
///
/// Tags: [invariant,solver,numerical]
#[test]
fn test_klu_matches_faer_on_tridiagonal() {
    use crate::solver::FaerSolver;
    use crate::spot::Numeric;

    // Given: a diagonally dominant tridiagonal system
    let n = 100usize;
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
///
/// **Characterization**
/// - Complex 2x2 with known x=[1,i] solved exactly.
///
/// Tags: [contract,solver,numerical]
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
    entries
        .iter()
        .for_each(|&entry| solver.insert_cplx_a(&entry));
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

/// Symbolic analysis, permuted columns and right-hand side.
type Setup = (
    crate::solver::splice_klu::symbolic::Symbolic,
    Vec<Vec<(usize, crate::spot::Numeric)>>,
    Vec<crate::spot::Numeric>,
);

/// Symbolic analysis, permuted columns and right-hand side of a diagonally
/// dominant tridiagonal system whose exact solution is `x = [1, .., 1]`.
fn tridiagonal_setup(n: usize) -> Setup {
    use crate::solver::splice_klu::amd::block_orderings;
    use crate::solver::splice_klu::btf::block_triangular_form;
    use crate::solver::splice_klu::symbolic::analyze;

    let mut pattern: Vec<Vec<usize>> = vec![Vec::new(); n];
    (0..n).for_each(|i| {
        pattern[i].push(i);
        if i > 0 {
            pattern[i].push(i - 1);
            pattern[i - 1].push(i);
        }
    });
    let btf = block_triangular_form(n, &pattern);
    let orderings = block_orderings(&btf, &pattern);
    let symbolic = analyze(n, &pattern, &btf, &orderings);

    let mut col_pos = vec![0; n];
    symbolic
        .col_perm
        .iter()
        .enumerate()
        .for_each(|(new, &old)| col_pos[old] = new);
    let mut row_pos = vec![0; n];
    symbolic
        .row_perm
        .iter()
        .enumerate()
        .for_each(|(new, &old)| row_pos[old] = new);

    let mut columns: Vec<Vec<(usize, crate::spot::Numeric)>> = vec![Vec::new(); n];
    pattern.iter().enumerate().for_each(|(col, rows)| {
        rows.iter().for_each(|&row| {
            let value = if row == col { 4.0 } else { -1.0 };
            columns[col_pos[col]].push((row_pos[row], value));
        });
    });
    columns
        .iter_mut()
        .for_each(|entries| entries.sort_unstable_by_key(|&(row, _)| row));

    // b = A x with x = [1, .., 1], permuted to the solver's row order.
    let mut b: Vec<crate::spot::Numeric> = vec![0.0; n];
    pattern.iter().enumerate().for_each(|(col, rows)| {
        rows.iter().for_each(|&row| {
            b[row] += if row == col { 4.0 } else { -1.0 };
        });
    });
    let b_perm: Vec<crate::spot::Numeric> = symbolic.row_perm.iter().map(|&row| b[row]).collect();
    (symbolic, columns, b_perm)
}

/// [KLU] Every pivot threshold solves the same system
///
/// **Characterization**
/// - Every pivot threshold factors and still yields x=1; robustness across tau.
///
/// Tags: [invariant,solver,numerical]
#[test]
fn test_tau_sweep_solutions_agree() {
    use crate::solver::splice_klu::numeric::{NumericLu, Workspace, factorize_into};

    // Given: a diagonally dominant tridiagonal system with x = [1, .., 1]
    let (symbolic, columns, rhs) = tridiagonal_setup(6);

    // When/Then: every threshold in the sweep factors and solves it
    [0.0, 1e-3, 1e-2, 0.1, 1.0].iter().for_each(|&tau| {
        let mut out = NumericLu::with_capacity(&symbolic);
        let mut workspace = Workspace::new(6);
        assert!(
            factorize_into(&symbolic, &columns, tau, &mut out, &mut workspace),
            "tau {tau} failed"
        );
        let mut x = rhs.clone();
        out.solve(&symbolic, &mut x, &mut workspace);
        x.iter()
            .for_each(|value| assert!((value - 1.0).abs() < 1e-9, "tau {tau}: x={x:?}"));
    });
}

/// [KLU] Refactorization replays the pivots and keeps the solution
///
/// **Characterization**
/// - Refactorizing the same matrix into the same storage reproduces the solution.
///
/// Tags: [invariant,solver,numerical]
#[test]
fn test_refactorization_replays_the_pivots() {
    use crate::solver::splice_klu::numeric::{NumericLu, Workspace, factorize_into};

    // Given: the same system, factorized once
    let (symbolic, columns, rhs) = tridiagonal_setup(6);
    let mut out = NumericLu::with_capacity(&symbolic);
    let mut workspace = Workspace::new(6);
    assert!(factorize_into(
        &symbolic,
        &columns,
        1e-3,
        &mut out,
        &mut workspace
    ));
    let mut first = rhs.clone();
    out.solve(&symbolic, &mut first, &mut workspace);

    // When: it is refactorized into the same storage (pivot replay)
    assert!(factorize_into(
        &symbolic,
        &columns,
        1e-3,
        &mut out,
        &mut workspace
    ));
    let mut second = rhs;
    out.solve(&symbolic, &mut second, &mut workspace);

    // Then: both produce the same solution
    first
        .iter()
        .zip(&second)
        .for_each(|(x, y)| assert!((x - y).abs() < 1e-12, "a={first:?} b={second:?}"));
}

/// [KLU] Stays exact with a stiff conductance spread
///
/// **Characterization**
/// - Diode-like MNA with a huge conductance: residual of A x - b is tiny.
///
/// Tags: [invariant,solver,numerical]
#[test]
fn test_klu_stiff_conductance() {
    use crate::spot::Numeric;

    // Given: a diode-like MNA system - a voltage source, a 1 kOhm resistor
    // and a junction with a very large conductance g_d.
    // vars: [branch, in, out]
    let g_d: Numeric = 1e3;
    let entries = [
        (0usize, 1usize, 1.0),
        (1, 0, 1.0),
        (1, 1, 1e-3),
        (1, 2, -1e-3),
        (2, 1, -1e-3),
        (2, 2, 1e-3 + g_d),
    ];
    let mut solver = SpliceKluSolver::new(3).expect("solver");
    let pattern: Vec<(usize, usize)> = entries.iter().map(|&(row, col, _)| (row, col)).collect();
    solver.try_init(pattern, Vec::new()).expect("symbolic");
    entries.iter().for_each(|&entry| solver.insert_a(&entry));
    // b: the source value and the junction current at out.
    solver.insert_b(&(0, 5.0));
    solver.insert_b(&(2, -0.5));

    // When: the system is solved
    let x = solver.solve().expect("solve").to_vec();

    // Then: the residual A x - b is tiny on every row
    let expected_rhs = [5.0, 0.0, -0.5];
    let residual: Vec<Numeric> = [0usize, 1, 2]
        .iter()
        .map(|&row| {
            entries
                .iter()
                .filter(|&&(r, _, _)| r == row)
                .map(|&(_, col, value)| value * x[col])
                .sum::<Numeric>()
                - expected_rhs[row]
        })
        .collect();
    residual
        .iter()
        .for_each(|r| assert!(r.abs() < 1e-9, "residual {residual:?} x={x:?}"));
}

/// [KLU] Solves disconnected blocks independently
///
/// **Characterization**
/// - Two disconnected 2x2 blocks solve independently to all ones.
///
/// Tags: [contract,solver,numerical]
#[test]
fn test_klu_solves_disconnected_blocks() {
    // Given: two disconnected 2x2 systems [[2,1],[1,2]] with b = [3,3],
    // so x = [1,1] in each block.
    let entries = [
        (0usize, 0usize, 2.0),
        (0, 1, 1.0),
        (1, 0, 1.0),
        (1, 1, 2.0),
        (2, 2, 2.0),
        (2, 3, 1.0),
        (3, 2, 1.0),
        (3, 3, 2.0),
    ];
    let mut solver = SpliceKluSolver::new(4).expect("solver");
    let pattern: Vec<(usize, usize)> = entries.iter().map(|&(row, col, _)| (row, col)).collect();
    solver.try_init(pattern, Vec::new()).expect("symbolic");
    entries.iter().for_each(|&entry| solver.insert_a(&entry));
    (0..4).for_each(|row| solver.insert_b(&(row, 3.0)));

    // When: the system is solved
    let x = solver.solve().expect("solve").to_vec();

    // Then: every entry is one
    x.iter()
        .for_each(|value| assert!((value - 1.0).abs() < 1e-12, "x={x:?}"));
}

/// [KLU] The residual stays tiny at 1000 unknowns
///
/// **Characterization**
/// - 1000 unknowns: residual norm below 1e-9.
///
/// Tags: [invariant,solver,numerical]
#[test]
fn test_klu_residual_at_scale() {
    use crate::solver::splice_klu::numeric::{NumericLu, Workspace, factorize_into};
    use crate::spot::Numeric;

    // Given: a 1000-node tridiagonal system
    let n = 1000usize;
    let (symbolic, columns, rhs) = tridiagonal_setup(n);

    // When: it is factorized and solved
    let mut out = NumericLu::with_capacity(&symbolic);
    let mut workspace = Workspace::new(n);
    assert!(factorize_into(
        &symbolic,
        &columns,
        1e-3,
        &mut out,
        &mut workspace
    ));
    let mut x = rhs.clone();
    out.solve(&symbolic, &mut x, &mut workspace);

    // Then: every equation is satisfied (residual of the permuted system)
    let residual: Vec<Numeric> = columns
        .iter()
        .enumerate()
        .map(|(col, entries)| {
            entries
                .iter()
                .map(|&(row, value)| value * x[row])
                .sum::<Numeric>()
                - rhs[col]
        })
        .collect();
    let norm = residual
        .iter()
        .map(|value| value * value)
        .sum::<Numeric>()
        .sqrt();
    assert!(norm < 1e-9, "residual norm {norm}");
}
