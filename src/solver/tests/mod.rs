mod consistency;
mod error_cases;
mod faer;
mod faer_sparse;
mod flaky_test_logger;
mod matrix_analysis;
mod nalgebra;
mod pipeline;
mod reproduced_failures;
mod rsparse;
mod selector;
mod solver_stability_analysis;

use std::collections::HashMap;

use num::{One, Zero};
use rand::prelude::*;
use rand::rng;
use rand::rngs::StdRng;

use crate::solver::FaerSolver;
use crate::solver::NalgebraSolver;
use crate::solver::RSparseSolver;
use crate::solver::Solver;
use crate::spot::*;

/// Generate a solvable linear system Ax = b with optional seed for reproducibility
pub fn generate_solvable_system(
    n: usize,
    density: Numeric,
) -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) {
    // Check for environment variable to use a specific seed
    let seed = std::env::var("SPLICE_TEST_SEED")
        .ok()
        .and_then(|s| s.parse::<u64>().ok());

    generate_solvable_system_seeded(n, density, seed)
}

/// Generate a solvable linear system with a specific seed for reproducibility
pub fn generate_solvable_system_seeded(
    n: usize,
    density: Numeric,
    seed: Option<u64>,
) -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) {
    // Helper closure to generate system with any RNG
    fn generate_with_rng<R: Rng>(
        mut rng: R,
        n: usize,
        density: Numeric,
    ) -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) {
        let mut l_entries: HashMap<(usize, usize), Numeric> = HashMap::new();
        (0..n).for_each(|i| {
            let diag_val = rng.random_range(0.5..2.0);
            l_entries.insert((i, i), diag_val);

            (0..i).for_each(|j| {
                if rng.random::<Numeric>() < density {
                    let val = rng.random_range(-Numeric::one()..Numeric::one());
                    l_entries.insert((i, j), val);
                }
            });
        });

        let mut l = vec![vec![Numeric::zero(); n]; n];
        l_entries.iter().for_each(|(&(i, j), &val)| {
            l[i][j] = val;
        });

        let a: Vec<Vec<Numeric>> = (0..n)
            .map(|i| {
                (0..n)
                    .map(|j| {
                        l[i].iter()
                            .zip(l[j].iter())
                            .fold(Numeric::zero(), |acc, (&lik, &ljk)| lik.mul_add(ljk, acc))
                    })
                    .collect()
            })
            .collect();

        let x_true: Vec<Numeric> = (0..n).map(|_| rng.random_range(-5.0..5.0)).collect();

        let mut b = vec![Numeric::zero(); n];
        (0..n).for_each(|i| {
            b[i] = (0..n).map(|j| a[i][j] * x_true[j]).sum();
        });

        (a, b, x_true)
    }

    // Use seeded or random RNG
    seed.map_or_else(
        || generate_with_rng(rng(), n, density),
        |seed_val| generate_with_rng(StdRng::seed_from_u64(seed_val), n, density),
    )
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
#[test]
fn faer_solver_resets() {
    // Given: FaerSolver with 2x2 identity system
    test_solver_reset::<FaerSolver>().unwrap();
}

/// NalgebraSolver Reset Test
///
/// **Given** a NalgebraSolver initialized with a 2x2 identity system (solution [1, 1])
/// **When** solver runs, then values are updated to 3x identity (solution [2, 2]), and runs again
/// **Then** both solutions are correct, verifying state reset between solves
#[test]
fn nalgebra_solver_resets() {
    // Given: NalgebraSolver with 2x2 identity system
    test_solver_reset::<NalgebraSolver>().unwrap();
}

/// RSparseSolver Reset Test
///
/// **Given** a RSparseSolver initialized with a 2x2 identity system (solution [1, 1])
/// **When** solver runs, then values are updated to 3x identity (solution [2, 2]), and runs again
/// **Then** both solutions are correct, verifying state reset between solves
#[test]
fn rsparse_solver_resets() {
    // Given: RSparseSolver with 2x2 identity system
    test_solver_reset::<RSparseSolver>().unwrap();
}
