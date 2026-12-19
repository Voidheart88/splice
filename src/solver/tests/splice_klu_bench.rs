//! Manual benchmark: `splice-klu` against the reference `SpliceSolver`.
//!
//! The two solvers are interleaved round by round and the per-solver minimum
//! is reported, so machine drift and load spikes do not bias the ratio.
//!
//! Run with `cargo test --release --lib splice_klu_bench -- --ignored --nocapture`.

use std::time::Instant;

use crate::solver::{Solver, SpliceKluSolver, SpliceSolver};
use crate::spot::Numeric;

/// One warm assemble-and-solve round, timed in milliseconds.
fn time_one<S: Solver>(
    solver: &mut S,
    entries: &[(usize, usize, Numeric)],
    rhs: &[(usize, Numeric)],
) -> f64 {
    let start = Instant::now();
    entries.iter().for_each(|&entry| solver.insert_a(&entry));
    rhs.iter().for_each(|&entry| solver.insert_b(&entry));
    solver.solve().expect("solve");
    start.elapsed().as_secs_f64() * 1e3
}

/// Compares both solvers on one system and prints the interleaved minimum.
fn compare(label: &str, n: usize, edges: &[(usize, usize)], rounds: usize) {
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

    let mut splice = SpliceSolver::new(n).expect("solver");
    splice
        .try_init(pattern.clone(), Vec::new())
        .expect("symbolic");
    let mut klu = SpliceKluSolver::new(n).expect("solver");
    klu.try_init(pattern, Vec::new()).expect("symbolic");

    // Warm both, then interleave.
    time_one(&mut splice, &entries, &rhs);
    time_one(&mut klu, &entries, &rhs);
    let (mut splice_best, mut klu_best) = (f64::INFINITY, f64::INFINITY);
    (0..rounds).for_each(|round| {
        if round % 2 == 0 {
            splice_best = splice_best.min(time_one(&mut splice, &entries, &rhs));
            klu_best = klu_best.min(time_one(&mut klu, &entries, &rhs));
        } else {
            klu_best = klu_best.min(time_one(&mut klu, &entries, &rhs));
            splice_best = splice_best.min(time_one(&mut splice, &entries, &rhs));
        }
    });
    println!(
        "{label:<18} n={n:<5} splice {splice_best:8.4} ms   splice-klu {klu_best:8.4} ms   ratio {:.2}x",
        splice_best / klu_best
    );
}

/// [Bench] SpliceSolver vs splice-klu on ladder and mesh systems
///
/// **Given** a sparse ladder and a fill-heavy 2D mesh
/// **When** both solvers run interleaved warm solves
/// **Then** the per-solver minima are printed (no assertion - manual)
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
    compare("mesh", side * side, &mesh, 20);
}
