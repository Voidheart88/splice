//! Manual benchmark: `splice-klu` against `SpliceSolver` over a sparsity sweep.
//!
//! Both solvers are interleaved round by round and the per-solver minimum is
//! reported, together with the structural stats of the KLU symbolic analysis
//! (supernode count and mean panel width) - the quantities that decide when
//! the supernodal path pays off.
//!
//! Run with `cargo test --release --lib splice_klu_bench -- --ignored --nocapture`.

use std::time::Instant;

use crate::solver::splice_klu::{amd, btf, symbolic};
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

/// Keeps an edge with the given density (deterministic hash, no RNG state).
fn keep_edge(a: usize, b: usize, density: f64) -> bool {
    let hash = a.wrapping_mul(2_654_435_761) ^ b.wrapping_mul(40_503);
    (hash % 1000) as f64 / 1000.0 < density
}

/// Compares both solvers on one system and prints the ratio plus the KLU
/// structural stats.
fn compare(label: &str, n: usize, edges: &[(usize, usize)], density: f64, rounds: usize) {
    // Symmetric MNA-style pattern with a diagonally dominant value set.
    let mut pattern: Vec<(usize, usize)> = Vec::new();
    let mut degree = vec![0usize; n];
    edges
        .iter()
        .filter(|&&(a, b)| keep_edge(a, b, density))
        .for_each(|&(a, b)| {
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

    // Structural stats of the KLU analysis for this pattern.
    let mut columns = vec![Vec::new(); n];
    pattern
        .iter()
        .for_each(|&(row, col)| columns[col].push(row));
    let btf = btf::block_triangular_form(n, &columns);
    let orderings = amd::block_orderings(&btf, &columns);
    let analysis = symbolic::analyze(n, &columns, &btf, &orderings);
    let panels = analysis.supernodes.len();
    let mean_width = n as f64 / panels.max(1) as f64;
    let mean_rows = analysis.nnz() as f64 / n as f64;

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
        "{label:<14} density {density:>4.2}  panels {panels:>5}  mean width {mean_width:>6.2}  \
         nnz/col {mean_rows:>5.2}  splice {splice_best:>8.4} ms  klu {klu_best:>8.4} ms  \
         ratio {:>5.2}x",
        splice_best / klu_best
    );
}

/// [Bench] splice vs splice-klu over a sparsity sweep
///
/// **Given** a sparse ladder and a 2D mesh thinned to several densities
/// **When** both solvers run interleaved warm solves
/// **Then** the ratio and the KLU panel statistics are printed - the
/// crossover between "panel overhead dominates" and "dense panels win"
///
/// **Characterization**
/// - Ignored benchmark: prints solver ratios and KLU panel stats; no assertion.
///
/// Tags: [resource,solver,needs-oracle]
#[test]
#[ignore = "manual benchmark - run with --release --ignored --nocapture"]
fn splice_klu_bench() {
    // Sparse ladder: a tridiagonal chain of 1000 nodes.
    let ladder: Vec<(usize, usize)> = (0..999).map(|i| (i, i + 1)).collect();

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

    [1.0, 0.5, 0.2, 0.05].iter().for_each(|&density| {
        compare("ladder", 1000, &ladder, density, 50);
    });
    [1.0, 0.5, 0.2, 0.05].iter().for_each(|&density| {
        compare("mesh", side * side, &mesh, density, 10);
    });
}
