//! Manual benchmark: `splice-klu` against the reference `SpliceSolver`.
//!
//! Both solvers factor the same circuit-like systems through the `Solver`
//! trait; the numbers are the warm assemble-and-solve time.
//!
//! Run with `cargo test --release --lib splice_klu_bench -- --ignored --nocapture`.

use std::time::Instant;

use crate::solver::{Solver, SpliceKluSolver, SpliceSolver};
use crate::spot::Numeric;

/// Times `repeats` warm assemble-and-solve rounds of one system.
fn time_solver<S: Solver>(
    n: usize,
    pattern: &[(usize, usize)],
    entries: &[(usize, usize, Numeric)],
    rhs: &[(usize, Numeric)],
    repeats: usize,
) -> f64 {
    let mut solver = S::new(n).expect("solver");
    solver
        .try_init(pattern.to_vec(), Vec::new())
        .expect("symbolic");
    let round = |solver: &mut S| {
        entries.iter().for_each(|&entry| solver.insert_a(&entry));
        rhs.iter().for_each(|&entry| solver.insert_b(&entry));
        solver.solve().expect("solve");
    };
    round(&mut solver); // warm-up
    let start = Instant::now();
    (0..repeats).for_each(|_| round(&mut solver));
    start.elapsed().as_secs_f64() * 1e3 / repeats as Numeric
}

/// Compares both solvers on one system and prints the timings.
fn compare(label: &str, n: usize, edges: &[(usize, usize)], repeats: usize) {
    // Symmetric MNA-style pattern with a diagonally dominant value set.
    let mut pattern: Vec<(usize, usize)> = Vec::new();
    let mut degree = vec![0usize; n];
    edges.iter().for_each(|&(a, b)| {
        pattern.push((a, b));
        pattern.push((b, a));
        degree[a] += 1;
        degree[b] += 1;
    });
    (0..n).for_each(|i| pattern.push((i, i)));
    pattern.sort_unstable();
    pattern.dedup();

    let entries: Vec<(usize, usize, Numeric)> = pattern
        .iter()
        .map(|&(row, col)| {
            let value = if row == col {
                (degree[row] + 1) as Numeric
            } else {
                -1.0
            };
            (row, col, value)
        })
        .collect();
    let rhs: Vec<(usize, Numeric)> = (0..n).map(|i| (i, 1.0)).collect();

    let splice = time_solver::<SpliceSolver>(n, &pattern, &entries, &rhs, repeats);
    let klu = time_solver::<SpliceKluSolver>(n, &pattern, &entries, &rhs, repeats);
    println!(
        "{label:<18} n={n:<5} splice {splice:8.3} ms   splice-klu {klu:8.3} ms   ratio {:.2}x",
        splice / klu
    );
}

/// [Bench] SpliceSolver vs splice-klu on ladder and mesh systems
///
/// **Given** a sparse ladder and a fill-heavy 2D mesh
/// **When** both solvers run warm repeated solves
/// **Then** the timings are printed (no assertion - run manually)
#[test]
#[ignore = "manual benchmark - run with --release --ignored --nocapture"]
fn splice_klu_bench() {
    // Sparse ladder: a tridiagonal chain of 1000 nodes.
    let ladder: Vec<(usize, usize)> = (0..999).map(|i| (i, i + 1)).collect();
    compare("ladder", 1000, &ladder, 200);

    // Fill-heavy mesh: a 30x30 grid with four-neighbour connectivity.
    let side = 30;
    let mut mesh = Vec::new();
    (0..side).for_each(|row| {
        (0..side).for_each(|col| {
            let node = row * side + col;
            if col + 1 < side {
                mesh.push((node, node + 1));
            }
            if row + 1 < side {
                mesh.push((node, node + side));
            }
        });
    });
    compare("mesh", side * side, &mesh, 10);
}
