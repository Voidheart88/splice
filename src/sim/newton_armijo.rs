use crate::sim::SimulatorError;
use crate::sim::{MAXITER, Simulator};
use crate::solver::Solver;
/// Newton-Raphson method with Armijo step size control for global convergence
///
/// This module provides a globally convergent Newton-Raphson implementation
/// using Armijo backtracking line search. The Armijo condition ensures that
/// each Newton step sufficiently reduces the residual norm, preventing divergence
/// when the initial guess is far from the solution.
///
/// # Algorithm
///
/// 1. Compute Newton direction: `J(x_k)` * Δx = -`F(x_k)`
/// 2. Start with full step α = 1.0
/// 3. Check Armijo condition: ||`F(x_k` + α*Δx)|| ≤ (1 - β*α) * ||`F(x_k)`||
/// 4. If condition fails, reduce α (backtracking): α ← ρ * α
/// 5. Repeat until condition satisfied or α becomes too small
///
/// # Parameters
///
/// - β (beta): Armijo parameter (typically 0.1 to 0.5), controls sufficient decrease
/// - ρ (rho): Reduction factor (typically 0.5 to 0.8), controls step size reduction
/// - `α_min`: Minimum step size before giving up
use crate::spot::Numeric;
use num::{One, Zero};

/// Armijo line search parameters
pub struct ArmijoParameters {
    /// Armijo parameter (0 < beta < 0.5), typically 0.1 to 0.3
    /// Controls the required decrease in residual norm
    pub beta: Numeric,

    /// Reduction factor (0 < rho < 1), typically 0.5 to 0.7
    /// Controls how quickly step size is reduced during backtracking
    pub rho: Numeric,

    /// Minimum step size before giving up
    pub alpha_min: Numeric,

    /// Maximum number of backtracking iterations
    pub max_backtrack: usize,
}

impl Default for ArmijoParameters {
    fn default() -> Self {
        Self {
            beta: 0.2,         // Require 20% of linear decrease
            rho: 0.6,          // Reduce step by 40% each backtrack
            alpha_min: 1e-8,   // Minimum step size
            max_backtrack: 20, // Maximum backtracking iterations
        }
    }
}

/// Trait for computing residual norm ||F(x)||₂
/// Used for convergence checking in Newton-Armijo method
pub trait ResidualNorm {
    /// Computes the L2 norm of the residual vector: ||F(x)||₂
    /// where F(x) = A(x)*x - b(x)
    fn compute_residual_norm(&self, x: &[Numeric]) -> Numeric;
}

impl<SO: Solver> ResidualNorm for Simulator<SO> {
    fn compute_residual_norm(&self, x: &[Numeric]) -> Numeric {
        // Compute ||F(x)||₂ = sqrt(sum(F_i(x)^2))
        // F(x) = A(x)*x - b(x), the residual of the nonlinear system
        // We compute this by evaluating the residual at each node
        let residual_sq: Numeric = (0..x.len()).map(|i| self.row_residual_sq(x, i)).sum();

        residual_sq.sqrt()
    }
}

impl<SO: Solver> Simulator<SO> {
    /// Compute the squared residual contribution of all elements to `row`.
    fn row_residual_sq(&self, x: &[Numeric], row: usize) -> Numeric {
        self.elements
            .iter()
            .map(|element| element_residual_sq(element, x, row))
            .sum()
    }
}

/// Compute the squared residual contribution of one element to `row`.
fn element_residual_sq(element: &crate::models::Element, x: &[Numeric], row: usize) -> Numeric {
    let mut sum = 0.0;
    if let Some(triples) = element.get_nonlinear_triples(x) {
        triples.iter().for_each(|&(r, col, val)| {
            if r == row {
                // Contribution to row i: A[i,col] * x[col]
                sum += (val * x[col]).powi(2);
            }
        });
    }
    if let Some(pairs) = element.get_nonlinear_pairs(x) {
        pairs.iter().for_each(|&(r, val)| {
            if r == row {
                // Contribution to row i: -b[i]
                sum += val.powi(2);
            }
        });
    }
    sum
}

/// Newton-Raphson with Armijo step size control
pub struct NewtonArmijo {
    parameters: ArmijoParameters,
}

impl NewtonArmijo {
    /// Create a new Newton-Armijo solver with default parameters
    pub fn new() -> Self {
        Self {
            parameters: ArmijoParameters::default(),
        }
    }

    /// Create a new Newton-Armijo solver with custom parameters
    pub const fn with_parameters(params: ArmijoParameters) -> Self {
        Self { parameters: params }
    }

    /// Returns a reference to the Armijo parameters
    pub const fn parameters(&self) -> &ArmijoParameters {
        &self.parameters
    }

    /// Perform Newton-Raphson iteration with Armijo backtracking
    ///
    /// # Arguments
    /// * `simulator` - The simulator with built matrices
    /// * `x_initial` - Initial guess
    /// * `tolerance` - Convergence tolerance
    ///
    /// # Returns
    /// * `Ok(Vec<Numeric>)` - Converged solution
    /// * `Err(SimulatorError)` - Failed to converge
    pub fn solve<SO: Solver>(
        &self,
        simulator: &mut Simulator<SO>,
        x: Vec<Numeric>,
        tolerance: Numeric,
    ) -> Result<Vec<Numeric>, SimulatorError> {
        // Use the standard matrix building strategy
        self.solve_with_strategy(simulator, x, tolerance, |sim, x| {
            sim.build_constant_a_mat();
            sim.build_constant_b_vec();
            sim.build_nonlinear_a_mat(x);
            sim.build_nonlinear_b_vec(x);
        })
    }

    /// Perform Newton-Raphson iteration with step damping for difficult cases
    ///
    /// # Arguments
    /// * `simulator` - The simulator
    /// * `x_initial` - Initial guess
    /// * `tolerance` - Convergence tolerance
    /// * `build_matrices` - Closure to build system matrices at current x
    ///
    /// # Returns
    /// * `Ok(Vec<Numeric>)` - Converged solution
    /// * `Err(SimulatorError)` - Failed to converge
    pub fn solve_with_strategy<SO: Solver, F>(
        &self,
        simulator: &mut Simulator<SO>,
        x: Vec<Numeric>,
        tolerance: Numeric,
        build_matrices: F,
    ) -> Result<Vec<Numeric>, SimulatorError>
    where
        F: Fn(&mut Simulator<SO>, &[Numeric]),
    {
        let mut x = x;
        let mut difficulty_count = 0;

        // Main Newton iteration loop - requires early return for convergence/error handling
        // FIXME: This can easily be written as an iterator
        for _ in 0..MAXITER {
            // Build system matrices at current x using the provided strategy
            build_matrices(simulator, &x);

            // Compute current residual norm ||F(x)||
            let residual_norm = simulator.compute_residual_norm(&x);

            // Solve: the solver returns the new solution x_new
            let x_new = Self::solve_linear(simulator, tolerance)?;

            // Check convergence using has_converged method
            if simulator.has_converged(&x, &x_new, tolerance) {
                return Ok(x_new);
            }

            // Compute Newton direction: d = x_new - x
            let delta: Vec<Numeric> = x_new
                .iter()
                .zip(x.iter())
                .map(|(&new, &old)| new - old)
                .collect();

            // Track difficulty
            difficulty_count += 1;

            // Apply Armijo backtracking for difficult cases or when residual doesn't decrease
            x = self.next_iterate(
                simulator,
                x_new,
                difficulty_count > 2,
                x,
                delta,
                residual_norm,
                tolerance,
                &build_matrices,
            );
        }

        Err(SimulatorError::NonConvergentMaxIter {
            max_iter: MAXITER,
            tol: tolerance,
        })
    }

    /// Compute the next iterate, applying Armijo backtracking if the step was difficult.
    #[allow(clippy::too_many_arguments)]
    fn next_iterate<SO: Solver, F>(
        &self,
        simulator: &mut Simulator<SO>,
        x_new: Vec<Numeric>,
        use_backtrack: bool,
        x: Vec<Numeric>,
        delta: Vec<Numeric>,
        residual_norm: Numeric,
        tolerance: Numeric,
        build_matrices: &F,
    ) -> Vec<Numeric>
    where
        F: Fn(&mut Simulator<SO>, &[Numeric]),
    {
        if use_backtrack {
            self.armijo_backtrack(
                simulator,
                &x,
                &delta,
                residual_norm,
                tolerance,
                build_matrices,
            )
        } else {
            x_new
        }
    }

    /// Solve the linearized system, mapping solver failure to a convergence error.
    fn solve_linear<SO: Solver>(
        simulator: &mut Simulator<SO>,
        tolerance: Numeric,
    ) -> Result<Vec<Numeric>, SimulatorError> {
        simulator
            .solver
            .solve()
            .cloned()
            .map_err(|_| SimulatorError::NonConvergentMaxIter {
                max_iter: MAXITER,
                tol: tolerance,
            })
    }

    /// Perform Armijo backtracking line search
    ///
    /// Finds step size α satisfying the Armijo condition:
    /// ||F(x + αd)||² ≤ (1 - 2β*α) * ||F(x)||²
    ///
    /// # Arguments
    /// * `simulator` - The simulator
    /// * `x` - Current point
    /// * `d` - Newton direction
    /// * `residual_norm` - ||F(x)|| at current point
    /// * `tolerance` - Convergence tolerance
    /// * `build_matrices` - Closure to build system matrices
    fn armijo_backtrack<SO: Solver, F>(
        &self,
        simulator: &mut Simulator<SO>,
        x: &[Numeric],
        d: &[Numeric],
        residual_norm: Numeric,
        tolerance: Numeric,
        build_matrices: &F,
    ) -> Vec<Numeric>
    where
        F: Fn(&mut Simulator<SO>, &[Numeric]),
    {
        let params = self.parameters();
        let beta = params.beta;
        let rho = params.rho;
        let alpha_min = params.alpha_min;
        let max_backtrack = params.max_backtrack;

        // Generate backtracking sequence: 1.0, rho, rho^2, ... until alpha_min
        let alpha_sequence = std::iter::successors(Some(1.0), |&alpha| {
            let next = alpha * rho;
            if next >= alpha_min { Some(next) } else { None }
        })
        .take(max_backtrack);

        // Helper to compute x_new for a given alpha
        let compute_step = |alpha: Numeric| -> Vec<Numeric> {
            x.iter()
                .zip(d.iter())
                .map(|(&xi, &di)| Numeric::mul_add(alpha, di, xi))
                .collect()
        };

        // Try each alpha value until convergence or Armijo condition is met
        let result = alpha_sequence.into_iter().find_map(|alpha| {
            let x_new = compute_step(alpha);

            // Check if converged
            if simulator.has_converged(x, &x_new, tolerance) {
                return Some(x_new);
            }

            // Build matrices at x_new and compute new residual
            build_matrices(simulator, &x_new);
            let new_residual_norm = simulator.compute_residual_norm(&x_new);

            // Check Armijo condition: ||F(x_new)|| ≤ (1 - β*α) * ||F(x)||
            let armijo_threshold =
                beta.mul_add(-alpha, Numeric::one()).max(Numeric::zero()) * residual_norm;

            if new_residual_norm <= armijo_threshold {
                Some(x_new)
            } else {
                None
            }
        });

        // Return the accepted step or the fallback with alpha_min
        result.unwrap_or_else(|| compute_step(alpha_min))
    }
}

impl Default for NewtonArmijo {
    fn default() -> Self {
        Self::new()
    }
}
