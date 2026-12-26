mod consistency;
mod error_cases;
mod faer;
mod faer_sparse;
mod matrix_analysis;
mod monte_carlo_bench;
mod monte_carlo_common;
mod monte_carlo_generate;
mod nalgebra;
mod pipeline;
mod rsparse;
mod selector;
mod solver_stability_analysis;
mod splice_klu_alloc;
mod splice_klu_amd;
mod splice_klu_bench;
mod splice_klu_btf;
mod splice_klu_numeric;
mod splice_klu_symbolic;
mod splice_solver;
mod splice_solver_alloc;
mod system;

use std::collections::HashMap;

use num::{One, Zero};
use rand::prelude::*;
use rand::rngs::StdRng;

use crate::solver::FaerSolver;
use crate::solver::NalgebraSolver;
use crate::solver::RSparseSolver;
use crate::solver::Solver;
use crate::spot::*;

/// Shared seed of the random-system tests.
///
/// Every backend test draws the same system, so all solvers are compared on
/// identical input and a failure reproduces by re-running the suite (the
/// former `SPLICE_TEST_SEED` env var is gone; tests that want a different
/// system call [`generate_solvable_system_seeded`] with their own seed).
const RANDOM_SYSTEM_SEED: u64 = 0x5CEED;

/// Generate a solvable linear system Ax = b from the shared test seed.
pub fn generate_solvable_system(
    n: usize,
    density: Numeric,
) -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) {
    generate_solvable_system_seeded(n, density, RANDOM_SYSTEM_SEED)
}

/// Generate a solvable linear system with a specific seed for reproducibility
pub fn generate_solvable_system_seeded(
    n: usize,
    density: Numeric,
    seed: u64,
) -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) {
    // Helper closure to generate system with any RNG
    fn generate_with_rng<R: Rng>(
        mut rng: R,
        n: usize,
        density: Numeric,
    ) -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) {
        let mut l_entries: HashMap<(usize, usize), Numeric> = HashMap::new();
        (0..n).for_each(|i| {
            l_entries.insert((i, i), rng.random_range(0.5..2.0));
            let range = -Numeric::one()..Numeric::one();
            let row: Vec<((usize, usize), Numeric)> = (0..i)
                .map(|j| (j, rng.random::<Numeric>(), rng.random_range(range.clone())))
                .filter(|(_, draw, _)| *draw < density)
                .map(|(j, _, val)| ((i, j), val))
                .collect();
            l_entries.extend(row);
        });

        let mut l = vec![vec![Numeric::zero(); n]; n];
        l_entries.iter().for_each(|(&(i, j), &val)| {
            l[i][j] = val;
        });

        let a: Vec<Vec<Numeric>> = mat_self_product(&l);

        let x_true: Vec<Numeric> = (0..n).map(|_| rng.random_range(-5.0..5.0)).collect();

        let mut b = vec![Numeric::zero(); n];
        (0..n).for_each(|i| {
            b[i] = (0..n).map(|j| a[i][j] * x_true[j]).sum();
        });

        (a, b, x_true)
    }

    // Deterministic RNG from the seed
    generate_with_rng(StdRng::seed_from_u64(seed), n, density)
}

/// Validates a solver solution against the exact expected vector.
///
/// Relaxed tolerances avoid failures from numerical precision: a component
/// passes if EITHER the absolute (1e-12) or the relative (1e-10) tolerance
/// is satisfied.
///
/// The systems are generated from [`RANDOM_SYSTEM_SEED`], so a failure
/// reproduces by re-running the test - no failure capture needed.
pub fn validate_solver_result(expected: &[Numeric], actual: &[Numeric]) -> Result<(), String> {
    const ABS_TOLERANCE: Numeric = 1e-12;
    const REL_TOLERANCE: Numeric = 1e-10;

    // Find first failing index (if any)
    let failure = actual
        .iter()
        .zip(expected.iter())
        .enumerate()
        .find(|(_, (sol, exp))| {
            let abs_error = (**sol - **exp).abs();
            let rel_error = abs_error / exp.abs().max(1e-15);
            !(abs_error < ABS_TOLERANCE || rel_error < REL_TOLERANCE)
        });

    failure.map_or(Ok(()), |(idx, (sol, exp))| {
        let abs_error = (*sol - *exp).abs();
        let rel_error = abs_error / exp.abs().max(1e-15);
        Err(format!(
            "Index {}: expected {:.15e}, got {:.15e}, abs_error: {:.15e}, rel_error: {:.2e} (tolerances: abs={:.15e}, rel={:.15e})",
            idx, exp, sol, abs_error, rel_error, ABS_TOLERANCE, REL_TOLERANCE
        ))
    })
}

/// Deterministic badly scaled system that exercises iterative refinement.
///
/// The 7x7 matrix entries span ~44 orders of magnitude (5e-25 to 2e19), so
/// the raw sparse LU solve's residual exceeds
/// `NUMERIC_EPSILON * max(‖b‖, 1)` and [`SpliceSolver`]'s refinement step
/// runs. Returns `(A, b, exact solution)`; the exact solution is the rational
/// solution of the f64 system rounded once, so it is independent of the
/// solver under test.
///
/// [`SpliceSolver`]: crate::solver::SpliceSolver
pub fn ill_conditioned_system() -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) {
    let a = vec![
        vec![
            5578.052114853332,
            0.04402727460828936,
            -3.3406674230556405e-19,
            12338.032172006244,
            -2.3362592459734864e-07,
            1.4702323577764203e-07,
            -1.2776691216037048e-14,
        ],
        vec![
            16985555.420557525,
            46.15603480133448,
            2.200196654172845e-14,
            -25811937.254541017,
            -0.001489633805536811,
            -0.0015147338289923733,
            5.339959788245842e-11,
        ],
        vec![
            -1.0417632689478442e18,
            -589918017781.819,
            4.424960171444164e-05,
            -2.6469316482022982e17,
            -23154802.69337208,
            67916168.40381297,
            -0.8095145315903227,
        ],
        vec![
            -3.1545606584213407e18,
            6925146634899.24,
            0.0006181278132758185,
            2.07389902051548e19,
            284725356.8123841,
            -88630116.20379905,
            -17.553854486020647,
        ],
        vec![
            127714453342145.14,
            -527012089.89515066,
            3.548841118355556e-09,
            -310301417636074.56,
            -550.9886065285494,
            2306.587099456465,
            -0.00037450500426360907,
        ],
        vec![
            -15231422.771567006,
            155.9280650378809,
            5.179682198375088e-16,
            -309434731.4154831,
            0.000956096370447865,
            -0.00026275477219783055,
            -2.6370608876501677e-11,
        ],
        vec![
            -0.007198394345971042,
            -8.12391168435432e-09,
            -5.492484802149015e-25,
            -0.0043491609738781035,
            -3.7247627129764087e-13,
            -7.671685880715842e-13,
            -1.61415065934112e-20,
        ],
    ];
    let b = vec![
        0.025155559525370363,
        -0.377287403213126,
        -6.091348340232976,
        0.5017523361900462,
        -0.6532490696738387,
        1.6104646405527474,
        -0.2198883557391339,
    ];
    let x_exact = vec![
        4.289870638941656,
        296932.45371477446,
        1.1102958941789068e22,
        0.15617338571029007,
        144663511852.98743,
        130271485114.19221,
        1.61041342072868e18,
    ];
    (a, b, x_exact)
}

fn calculate_f(x: &[Numeric]) -> Vec<Numeric> {
    let x0 = x[0];
    let x1 = x[1];

    let f0 = x0.mul_add(x0, x1.mul_add(x1, -4.0));
    let f1 = (-x1).mul_add(x1, x0 - 1.0);

    vec![f0, f1]
}

fn calculate_jacobian(x: &[Numeric]) -> HashMap<(usize, usize), Numeric> {
    let x0 = x[0];
    let x1 = x[1];

    let mut jacobian = HashMap::new();
    jacobian.insert((0, 0), 2.0 * x0);
    jacobian.insert((0, 1), 2.0 * x1);
    jacobian.insert((1, 0), 1.0);
    jacobian.insert((1, 1), -2.0 * x1);

    jacobian
}

fn norm(vec: &[Numeric]) -> Numeric {
    Numeric::sqrt(vec.iter().map(|val| val * val).sum())
}

/// Multiply a matrix by itself using the Frobenius inner product per entry.
fn mat_self_product(l: &[Vec<Numeric>]) -> Vec<Vec<Numeric>> {
    let n = l.len();
    (0..n)
        .map(|i| (0..n).map(|j| row_dot(l, i, j)).collect::<Vec<_>>())
        .collect()
}

/// Frobenius inner product of rows `i` and `j`.
fn row_dot(l: &[Vec<Numeric>], i: usize, j: usize) -> Numeric {
    l[i].iter()
        .zip(l[j].iter())
        .fold(Numeric::zero(), |acc, (&lik, &ljk)| lik.mul_add(ljk, acc))
}

fn test_solver_reset<SolverT>() -> Result<(), String>
where
    SolverT: Solver + std::fmt::Debug,
{
    // Tests that the solver can be reset and reused for multiple solves.
    //
    // This test verifies that the solver correctly resets its internal state
    // between solves, ensuring that old values do not affect new calculations.
    //
    // # Steps
    //
    // 1. Insert values into the solver and solve the system.
    // 2. Insert new values into the solver and solve the system again.
    // 3. Verify that the results are correct for both solves.
    let mut solver = SolverT::new(2).map_err(|e| e.to_string())?;
    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(1, 1, 1.0));
    solver.insert_b(&(0, 1.0));
    solver.insert_b(&(1, 1.0));

    let res1 = solver.solve().map_err(|e| e.to_string())?;
    assert_eq!(res1[0], 1.0);
    assert_eq!(res1[1], 1.0);

    solver.insert_a(&(0, 0, 3.0));
    solver.insert_a(&(1, 1, 3.0));
    solver.insert_b(&(0, 6.0));
    solver.insert_b(&(1, 6.0));

    let res2 = solver.solve().map_err(|e| e.to_string())?;
    assert_eq!(res2[0], 2.0);
    assert_eq!(res2[1], 2.0);

    Ok(())
}

/// FaerSolver Reset Test
///
/// **Given** a FaerSolver initialized with a 2x2 identity system (solution [1, 1])
/// **When** solver runs, then values are updated to 3x identity (solution [2, 2]), and runs again
/// **Then** both solutions are correct, verifying state reset between solves
///
/// **Characterization**
/// - Identity then scaled identity: both solutions exact, verifying reset between solves.
///
/// Tags: [contract,solver]
#[test]
fn faer_solver_resets() {
    // Given: FaerSolver with 2x2 identity system
    test_solver_reset::<FaerSolver>().expect("solver reset");
}

/// NalgebraSolver Reset Test
///
/// **Given** a NalgebraSolver initialized with a 2x2 identity system (solution [1, 1])
/// **When** solver runs, then values are updated to 3x identity (solution [2, 2]), and runs again
/// **Then** both solutions are correct, verifying state reset between solves
///
/// **Characterization**
/// - Identity then scaled identity: both solutions exact, verifying reset between solves.
///
/// Tags: [contract,solver]
#[test]
fn nalgebra_solver_resets() {
    // Given: NalgebraSolver with 2x2 identity system
    test_solver_reset::<NalgebraSolver>().expect("solver reset");
}

/// RSparseSolver Reset Test
///
/// **Given** a RSparseSolver initialized with a 2x2 identity system (solution [1, 1])
/// **When** solver runs, then values are updated to 3x identity (solution [2, 2]), and runs again
/// **Then** both solutions are correct, verifying state reset between solves
///
/// **Characterization**
/// - Identity then scaled identity: both solutions exact, verifying reset between solves.
///
/// Tags: [contract,solver]
#[test]
fn rsparse_solver_resets() {
    // Given: RSparseSolver with 2x2 identity system
    test_solver_reset::<RSparseSolver>().expect("solver reset");
}
