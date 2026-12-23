//! Allocation-free proofs for the SpliceSolver.
//!
//! The diode-circuit baseline is small (n=3); these tests size the systems
//! so that dense LU fill exceeds the sparse symbolic bound, exposing any
//! capacity undersizing in the factor extraction buffers.

use crate::sim::tests::allocation::measure_allocations;
use crate::solver::tests::{generate_solvable_system, ill_conditioned_system};
use crate::solver::{Solver, SpliceSolver};
use crate::spot::Numeric;

/// [SpliceSolver] Warm solves of a banded system do not allocate
///
/// **Given** a 100x100 tridiagonal system (LU stays banded) whose exact
/// solution is all ones
/// **When** it is solved repeatedly with the counting allocator
/// **Then** warm solves allocate zero bytes
///
/// **Characterization**
/// - Banded solve: all-ones solution checked, then warm solve must allocate zero bytes.
///
/// Tags: [resource,solver,numerical]
#[test]
fn splice_solver_no_allocation_on_banded_system() {
    let n = 100;
    let mut solver = SpliceSolver::new(n).expect("construction");

    // Pattern: tridiagonal.
    let pattern: Vec<(usize, usize)> = (0..n)
        .flat_map(|i| {
            let mut row = vec![(i, i)];
            if i > 0 {
                row.push((i, i - 1));
            }
            if i + 1 < n {
                row.push((i, i + 1));
            }
            row
        })
        .collect();
    solver.try_init(pattern, vec![]).expect("pattern init");

    let stamp = |solver: &mut SpliceSolver| {
        (0..n).for_each(|i| {
            solver.insert_a(&(i, i, 2.0));
            if i > 0 {
                solver.insert_a(&(i, i - 1, -1.0));
            }
            if i + 1 < n {
                solver.insert_a(&(i, i + 1, -1.0));
            }
            // x = all ones needs b = 1 at both boundaries and 0 inside.
            let rhs = if i == 0 || i + 1 == n { 1.0 } else { 0.0 };
            solver.insert_b(&(i, rhs));
        });
    };

    // Warm-up: any internal capacity grows once.
    stamp(&mut solver);
    let solution = solver.solve().expect("solve");
    assert_eq!(solution.len(), n);

    // Sanity: the solution is all ones.
    solution
        .iter()
        .enumerate()
        .for_each(|(i, &v)| assert!((v - 1.0).abs() < 1e-9, "x[{i}] = {v}"));

    // Measured solve: must not allocate.
    stamp(&mut solver);
    let stats = measure_allocations(|| {
        solver.solve().expect("solve");
    });
    assert_eq!(
        (stats.count, stats.bytes),
        (0, 0),
        "warm solve on a banded system must not allocate"
    );
}

/// Random sparse system whose dense LU fill exceeds the sparse bound.
///
/// **Given** a 100x100 random sparse system (density 0.1) whose LU
///        elimination creates fill far beyond the symbolic nnz estimate
/// **When** the system is solved twice
/// **Then** the warm solve performs zero allocations - the factor buffers
///        must be sized for the dense fill the dense kernel produces
///
/// **Characterization**
/// - Fill-heavy random system: solution checked against x_true, then zero allocation.
///
/// Tags: [resource,solver,numerical]
#[test]
fn splice_solver_no_allocation_on_fill_heavy_system() {
    let n = 100;
    let (a_mat, b_vec, x_vec) = generate_solvable_system(n, 0.1);
    let mut solver = SpliceSolver::new(n).expect("construction");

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

    let stamp = |solver: &mut SpliceSolver| {
        a_mat.iter().enumerate().for_each(|(i, row)| {
            row.iter().enumerate().for_each(|(j, val)| {
                solver.insert_a(&(i, j, *val));
            });
        });
        b_vec
            .iter()
            .enumerate()
            .for_each(|(i, val)| solver.insert_b(&(i, *val)));
    };

    // Warm-up: any internal capacity grows once.
    stamp(&mut solver);
    let solution = solver.solve().expect("solve");
    assert_eq!(solution.len(), n);

    // Sanity: the solution matches the expected vector.
    solution
        .iter()
        .zip(x_vec.iter())
        .enumerate()
        .for_each(|(i, (&s, &x))| {
            let abs_error = (s - x).abs();
            let rel_error = abs_error / x.abs().max(1e-15);
            assert!(
                abs_error < 1e-9 || rel_error < 1e-9,
                "x[{i}] = {s}, expected {x}"
            );
        });

    // Measured solve: must not allocate.
    stamp(&mut solver);
    let stats = measure_allocations(|| {
        solver.solve().expect("solve");
    });
    assert_eq!(
        (stats.count, stats.bytes),
        (0, 0),
        "warm solve on a fill-heavy system must not allocate: {stats:?}"
    );
}

/// [SpliceSolver] The refinement branch does not allocate
///
/// **Given** the badly scaled system of [`ill_conditioned_system`], whose
/// residual exceeds the refinement threshold
/// **When** it is solved repeatedly with the counting allocator
/// **Then** warm solves allocate zero bytes - the residual and correction
/// reuse the `x`/`sol` workspace buffers
///
/// **Characterization**
/// - Refinement: warm error < 1e-20 proves it ran, then zero allocation.
///
/// Tags: [resource,solver,numerical]
#[test]
fn splice_solver_refinement_does_not_allocate() {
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

    let stamp = |solver: &mut SpliceSolver| {
        a.iter().enumerate().for_each(|(i, row)| {
            row.iter()
                .enumerate()
                .filter(|(_, v)| **v != 0.0)
                .for_each(|(j, v)| solver.insert_a(&(i, j, *v)));
        });
        b.iter()
            .enumerate()
            .for_each(|(i, v)| solver.insert_b(&(i, *v)));
    };

    // Warm-up: any internal capacity grows once.
    stamp(&mut solver);
    let warm = solver.solve().expect("warm solve").to_vec();

    // The warm solve really ran the refinement: it beats the raw 9.44e-16.
    let error = warm
        .iter()
        .zip(&x_exact)
        .map(|(actual, expected)| (actual - expected) * (actual - expected))
        .sum::<Numeric>()
        .sqrt()
        / x_exact.iter().map(|v| v * v).sum::<Numeric>().sqrt();
    assert!(error < 1e-20, "warm solve did not refine: {error:e}");

    // Measured solve: must not allocate.
    stamp(&mut solver);
    let stats = measure_allocations(|| {
        solver.solve().expect("solve");
    });
    assert_eq!(
        (stats.count, stats.bytes),
        (0, 0),
        "warm solve with refinement must not allocate: {stats:?}"
    );
}
