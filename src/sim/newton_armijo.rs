use super::newton_profiling::Timer;
use crate::sim::Simulator;
use crate::sim::SimulatorError;
use crate::solver::Solver;
use crate::solver::system::LinearSystem;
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
use crate::spot::UT;
use num::{One, Zero};
use std::ops::ControlFlow;
use std::time::Instant;

/// Mutable counters accumulated during one Newton solve.
#[derive(Default)]
struct NewtonStats {
    iterations: usize,
    armijo_steps: usize,
    difficulty_count: usize,
    jacobian_time: f64,
    solve_time: f64,
    residual_time: f64,
}

/// Parameters for a single Newton iteration.
struct NewtonIterationParams {
    iter: usize,
    total_start: Instant,
}

/// Junction-style limiting of node-voltage changes (cf. SPICE `pnjlim`).
///
/// For a proposed change `delta` at a voltage variable, the accepted magnitude
/// is at most `UT * ln(1 + |delta| / UT)`. This keeps exponential device
/// characteristics from being evaluated at wildly out-of-range voltages while
/// still allowing logarithmic climb toward the operating point.
fn limit_voltage_changes(
    x_old: &[Numeric],
    x_new: &[Numeric],
    voltage_mask: &[bool],
    out: &mut Vec<Numeric>,
) {
    out.clear();
    out.extend(
        x_new
            .iter()
            .zip(x_old.iter())
            .enumerate()
            .map(|(idx, (&new, &old))| limited_change(idx, new, old, voltage_mask)),
    );
}

/// Junction-limited change of one solution entry.
fn limited_change(idx: usize, new: Numeric, old: Numeric, voltage_mask: &[bool]) -> Numeric {
    let limit_threshold = 2.0 * UT;
    let delta = new - old;
    if voltage_mask.get(idx).copied().unwrap_or(false) && delta.abs() > limit_threshold {
        let limited = UT * (Numeric::one() + delta.abs() / UT).ln();
        old + limited.copysign(delta)
    } else {
        new
    }
}

/// Reusable buffers for the Newton iteration.
///
/// Keeping them across iterations makes the hot loop allocation-free: the
/// assembled system, the residual accumulators and every iterate buffer are
/// reused by clearing (capacity is retained).
struct NewtonWorkspace {
    /// Assembled linear system.
    system: LinearSystem,
    /// Residual accumulators for the merit function.
    residual: Vec<Numeric>,
    /// Latest solved iterate.
    x_new: Vec<Numeric>,
    /// Newton direction.
    delta: Vec<Numeric>,
    /// Next iterate (swapped with the current one).
    x_next: Vec<Numeric>,
    /// Which variables are node voltages (junction-style limiting).
    voltage_mask: Vec<bool>,
}

impl NewtonWorkspace {
    /// Create empty buffers for `vars` unknowns.
    fn new(vars: usize) -> Self {
        Self {
            system: LinearSystem::new(vars),
            residual: vec![Numeric::zero(); vars],
            x_new: Vec::with_capacity(vars),
            delta: Vec::with_capacity(vars),
            x_next: Vec::with_capacity(vars),
            voltage_mask: Vec::new(),
        }
    }
}

/// Inputs for one Armijo line search.
struct ArmijoSearch<'a> {
    /// Current point.
    x: &'a [Numeric],
    /// Newton direction.
    d: &'a [Numeric],
    /// Which variables are node voltages.
    voltage_mask: &'a [bool],
    /// `‖F(x)‖` at the current point.
    residual_norm: Numeric,
}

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
    /// * `simulator` - The simulator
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
        // Use the standard operating-point assembly strategy
        self.solve_with_strategy(simulator, x, tolerance, |sim, x, system| {
            sim.assemble_op_into(x, system);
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
        F: Fn(&Simulator<SO>, &[Numeric], &mut LinearSystem),
    {
        let mut x = x;
        let mut stats = NewtonStats::default();
        let mut workspace = NewtonWorkspace::new(simulator.vars.len());
        workspace.voltage_mask = simulator.voltage_var_mask();

        // Profiling: reset counters for this solve and start timing
        super::newton_profiling::start_profile();
        let total_start = Instant::now();

        // Main Newton iteration: stops on convergence or a linear-solve failure.
        let outcome = (0..simulator.settings.maxiter).try_for_each(|iter| {
            let params = NewtonIterationParams { iter, total_start };
            self.newton_step(
                simulator,
                &mut x,
                &mut workspace,
                params,
                &mut stats,
                &build_matrices,
            )
        });

        if let ControlFlow::Break(result) = outcome {
            return result;
        }

        // Reached the iteration cap without converging.
        let total_time = total_start.elapsed().as_secs_f64() * 1000.0;
        build_matrices(simulator, &x, &mut workspace.system);
        let final_residual = workspace
            .system
            .residual_norm_with_scratch(&x, &mut workspace.residual);
        Self::update_profile(&stats, total_time, final_residual, false);

        Err(SimulatorError::NonConvergentMaxIter {
            max_iter: simulator.settings.maxiter,
            tol: tolerance,
        })
    }

    /// Run one Newton iteration.
    ///
    /// Returns `Break` with the converged solution, or with the solver error
    /// that stopped the iteration; `Continue` means another iteration is needed.
    fn newton_step<SO: Solver, F>(
        &self,
        simulator: &mut Simulator<SO>,
        x: &mut Vec<Numeric>,
        workspace: &mut NewtonWorkspace,
        params: NewtonIterationParams,
        stats: &mut NewtonStats,
        build_matrices: &F,
    ) -> ControlFlow<Result<Vec<Numeric>, SimulatorError>>
    where
        F: Fn(&Simulator<SO>, &[Numeric], &mut LinearSystem),
    {
        stats.iterations = params.iter + 1;

        // Build the linear system at the current point (pure assembly,
        // reusing the workspace buffer).
        let jacobian_start = Timer::start();
        build_matrices(simulator, x, &mut workspace.system);
        stats.jacobian_time += jacobian_start.elapsed_ms();

        // Compute the merit function ‖F(x)‖ from the assembled system.
        let residual_start = Timer::start();
        let residual_norm = workspace
            .system
            .residual_norm_with_scratch(x, &mut workspace.residual);
        stats.residual_time += residual_start.elapsed_ms();

        // Solve the assembled system for the new solution. The solution is
        // copied out immediately so the solver borrow ends here.
        let solve_start = Timer::start();
        match simulator.solver.solve(&workspace.system) {
            Ok(solution) => {
                workspace.x_new.clear();
                workspace.x_new.extend_from_slice(solution);
            }
            Err(error) => return ControlFlow::Break(Err(error.into())),
        }
        stats.solve_time += solve_start.elapsed_ms();

        // Check convergence: step size AND residual must both be small.
        // The step-size test alone accepts stalled iterations, so require
        // the residual to be within the absolute tolerance as well.
        build_matrices(simulator, &workspace.x_new, &mut workspace.system);
        let final_residual = workspace
            .system
            .residual_norm_with_scratch(&workspace.x_new, &mut workspace.residual);
        if simulator.has_converged(x, &workspace.x_new)
            && final_residual <= simulator.settings.abstol
        {
            let total_time = params.total_start.elapsed().as_secs_f64() * 1000.0;
            Self::update_profile(stats, total_time, final_residual, true);
            return ControlFlow::Break(Ok(std::mem::take(&mut workspace.x_new)));
        }

        // Compute Newton direction: d = x_new - x
        workspace.delta.clear();
        workspace.delta.extend(
            workspace
                .x_new
                .iter()
                .zip(x.iter())
                .map(|(&new, &old)| new - old),
        );

        // Track difficulty and apply Armijo backtracking for difficult cases
        stats.difficulty_count += 1;
        let backtracks = self.next_iterate(
            simulator,
            x,
            stats.difficulty_count > 2,
            residual_norm,
            build_matrices,
            workspace,
        );
        stats.armijo_steps += backtracks;
        ControlFlow::Continue(())
    }

    /// Send the accumulated Newton statistics to the profiling counters.
    fn update_profile(
        stats: &NewtonStats,
        total_time: f64,
        final_residual: Numeric,
        converged: bool,
    ) {
        super::newton_profiling::update_profile(
            stats.iterations,
            stats.armijo_steps,
            stats.jacobian_time,
            stats.solve_time,
            stats.residual_time,
            total_time,
            final_residual,
            converged,
        );
    }

    /// Compute the next iterate, applying Armijo backtracking if the step was difficult.
    /// Returns the new iterate and the number of rejected trial steps.
    #[allow(clippy::too_many_arguments)]
    fn next_iterate<SO: Solver, F>(
        &self,
        simulator: &Simulator<SO>,
        x: &mut Vec<Numeric>,
        use_backtrack: bool,
        residual_norm: Numeric,
        build_matrices: &F,
        workspace: &mut NewtonWorkspace,
    ) -> usize
    where
        F: Fn(&Simulator<SO>, &[Numeric], &mut LinearSystem),
    {
        if use_backtrack {
            let search = ArmijoSearch {
                x,
                d: &workspace.delta,
                voltage_mask: &workspace.voltage_mask,
                residual_norm,
            };
            let (x_next, backtracks) =
                self.armijo_backtrack(simulator, search, build_matrices, &mut workspace.system);
            *x = x_next;
            backtracks
        } else {
            // Apply junction limiting to the full step as well
            limit_voltage_changes(
                x,
                &workspace.x_new,
                &workspace.voltage_mask,
                &mut workspace.x_next,
            );
            std::mem::swap(x, &mut workspace.x_next);
            0
        }
    }

    /// Perform Armijo backtracking line search
    ///
    /// Finds step size α satisfying the Armijo condition:
    /// ||F(x + αd)||² ≤ (1 - 2β*α) * ||F(x)||²
    ///
    /// # Arguments
    /// * `simulator` - The simulator
    /// * `search` - Line-search inputs (current point, direction, mask, merit)
    /// * `build_matrices` - Pure assembly closure for a trial point
    /// * `system` - Reused linear system buffer
    fn armijo_backtrack<SO: Solver, F>(
        &self,
        simulator: &Simulator<SO>,
        search: ArmijoSearch<'_>,
        build_matrices: &F,
        system: &mut LinearSystem,
    ) -> (Vec<Numeric>, usize)
    where
        F: Fn(&Simulator<SO>, &[Numeric], &mut LinearSystem),
    {
        let ArmijoSearch {
            x,
            d,
            voltage_mask,
            residual_norm,
        } = search;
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
            let raw: Vec<Numeric> = x
                .iter()
                .zip(d.iter())
                .map(|(&xi, &di)| Numeric::mul_add(alpha, di, xi))
                .collect();
            let mut limited = Vec::new();
            limit_voltage_changes(x, &raw, voltage_mask, &mut limited);
            limited
        };

        // Try each alpha value until convergence or Armijo condition is met.
        // NOTE: no matrix build here - the solver state must not be stamped
        // outside of the main iteration, and the residual is computed directly
        // from the device models.
        let backtracks = std::cell::Cell::new(0usize);
        let result = alpha_sequence.into_iter().find_map(|alpha| {
            let x_new = compute_step(alpha);

            // Check if converged
            if simulator.has_converged(x, &x_new) {
                return Some(x_new);
            }

            // Assemble the system at the trial point and compute its residual
            build_matrices(simulator, &x_new, system);
            let new_residual_norm = system.residual_norm(&x_new);

            // Armijo condition: ||F(x_new)|| ≤ (1 - β*α) * ||F(x)||
            // Accept any decrease as well: with strongly nonlinear devices the
            // Newton direction often only gives linear decrease.
            let armijo_threshold =
                beta.mul_add(-alpha, Numeric::one()).max(Numeric::zero()) * residual_norm;

            if new_residual_norm < residual_norm || new_residual_norm <= armijo_threshold {
                Some(x_new)
            } else {
                backtracks.set(backtracks.get() + 1);
                None
            }
        });

        // Return the accepted step or the fallback with alpha_min
        (
            result.unwrap_or_else(|| compute_step(alpha_min)),
            backtracks.get(),
        )
    }
}

impl Default for NewtonArmijo {
    fn default() -> Self {
        Self::new()
    }
}
