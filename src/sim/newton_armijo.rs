//! Newton-Raphson with Armijo step-size control.
//!
//! Globally convergent Newton iteration for nonlinear circuits: each
//! iteration solves the linearized system, then a backtracking line search
//! (Armijo condition) and junction-style voltage limiting decide the
//! accepted step. The constant base is assembled once per solve; only the
//! nonlinear deltas are re-stamped.
//!
//! # Algorithm
//!
//! 1. Compute Newton direction: `J(x_k)` * Δx = -`F(x_k)`
//! 2. Start with full step α = 1.0
//! 3. Check Armijo condition: ||`F(x_k` + α*Δx)|| ≤ (1 - β*α) * ||`F(x_k)`||
//! 4. If condition fails, reduce α (backtracking): α ← ρ * α
//! 5. Repeat until condition satisfied or α becomes too small

#[cfg(feature = "profiling")]
use super::newton_profiling::NewtonProfile;
use super::newton_profiling::Timer;
use crate::sim::Simulator;
use crate::sim::SimulatorError;
use crate::solver::Solver;
use crate::sim::integration::CompanionCoeffs;
use crate::solver::system::LinearSystem;
use crate::spot::{ELE_CHRG, KB, Numeric};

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
/// is at most `UT * ln(1 + |delta| / UT)` with `UT = k·T/q` at the circuit
/// temperature. This keeps exponential device characteristics from being
/// evaluated at wildly out-of-range voltages while still allowing
/// logarithmic climb toward the operating point.
fn limit_voltage_changes(
    x_old: &[Numeric],
    x_new: &[Numeric],
    voltage_mask: &[bool],
    temp: Numeric,
    out: &mut Vec<Numeric>,
) {
    let ut = KB * temp / ELE_CHRG;
    out.clear();
    out.extend(
        x_new
            .iter()
            .zip(x_old.iter())
            .enumerate()
            .map(|(idx, (&new, &old))| limited_change(idx, new, old, voltage_mask, ut)),
    );
}

/// Junction-limited change of one solution entry (`ut` is the thermal
/// voltage of the circuit temperature).
fn limited_change(
    idx: usize,
    new: Numeric,
    old: Numeric,
    voltage_mask: &[bool],
    ut: Numeric,
) -> Numeric {
    let limit_threshold = 2.0 * ut;
    let delta = new - old;
    if voltage_mask.get(idx).copied().unwrap_or(false) && delta.abs() > limit_threshold {
        let limited = ut * (Numeric::one() + delta.abs() / ut).ln();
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
pub(super) struct NewtonWorkspace {
    /// Assembled linear system.
    pub(super) system: LinearSystem,
    /// Residual accumulators for the merit function.
    residual: Vec<Numeric>,
    /// Latest solved iterate.
    x_new: Vec<Numeric>,
    /// Newton direction.
    delta: Vec<Numeric>,
    /// Next iterate (swapped with the current one).
    x_next: Vec<Numeric>,
    /// Raw trial step of the line search.
    raw: Vec<Numeric>,
    /// Junction-limited trial step of the line search.
    trial: Vec<Numeric>,
    /// Which variables are node voltages (junction-style limiting).
    voltage_mask: Vec<bool>,
    /// Previous Newton iterate - the `v_old` of junction limiting.
    previous_iterate: Vec<Numeric>,
    /// Line-search factor accepted by the last step (profiling trace).
    last_alpha: Numeric,
    /// Whether the last step used the `alpha_min` fallback (profiling trace).
    last_fallback: bool,
}

impl NewtonWorkspace {
    /// Create empty buffers for `vars` unknowns.
    pub(super) fn new(vars: usize) -> Self {
        Self {
            system: LinearSystem::new(vars),
            residual: vec![Numeric::zero(); vars],
            x_new: Vec::with_capacity(vars),
            delta: Vec::with_capacity(vars),
            x_next: Vec::with_capacity(vars),
            raw: Vec::with_capacity(vars),
            trial: Vec::with_capacity(vars),
            voltage_mask: Vec::new(),
            previous_iterate: Vec::with_capacity(vars),
            last_alpha: Numeric::one(),
            last_fallback: false,
        }
    }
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
    ///
    /// # Returns
    /// * `Ok(Vec<Numeric>)` - Converged solution
    /// * `Err(SimulatorError)` - Failed to converge
    pub fn solve<SO: Solver>(
        &self,
        simulator: &mut Simulator<SO>,
        x: Vec<Numeric>,
    ) -> Result<Vec<Numeric>, SimulatorError> {
        // Base system (constant + DC reactive stamps) assembled once: the
        // Newton loop only re-stamps the nonlinear delta on top of it.
        let mut base = LinearSystem::new(simulator.vars.len());
        simulator.assemble_dc_into(&mut base);
        let mark = base.mark();

        let mut workspace = NewtonWorkspace::new(simulator.vars.len());
        self.solve_with_strategy(simulator, x, &mut workspace, |sim, x, previous, system| {
            system.copy_from(&base);
            system.truncate(mark);
            sim.stamp_nonlinear(x, system, &CompanionCoeffs::dc(), previous);
        })
    }

    /// Perform Newton-Raphson iteration with step damping for difficult cases
    ///
    /// # Arguments
    /// * `simulator` - The simulator
    /// * `x_initial` - Initial guess
    /// * `workspace` - Reusable iteration buffers (owned by the caller so
    ///   they survive across timesteps)
    /// * `build_matrices` - Closure to build system matrices at the evaluated
    ///   point; the third argument is the previous iterate (junction
    ///   limiting and reactive history)
    ///
    /// # Returns
    /// * `Ok(Vec<Numeric>)` - Converged solution
    /// * `Err(SimulatorError)` - Failed to converge
    pub(super) fn solve_with_strategy<SO: Solver, F>(
        &self,
        simulator: &mut Simulator<SO>,
        x: Vec<Numeric>,
        workspace: &mut NewtonWorkspace,
        build_matrices: F,
    ) -> Result<Vec<Numeric>, SimulatorError>
    where
        F: Fn(&Simulator<SO>, &[Numeric], &[Numeric], &mut LinearSystem),
    {
        let mut x = x;
        let mut stats = NewtonStats::default();
        simulator.fill_voltage_mask(&mut workspace.voltage_mask);

        // Profiling: reset counters for this solve and start timing
        super::newton_profiling::start_profile();
        let total_start = Instant::now();

        // Main Newton iteration: stops on convergence or a linear-solve failure.
        let outcome = (0..simulator.settings.maxiter).try_for_each(|iter| {
            let params = NewtonIterationParams { iter, total_start };
            self.newton_step(
                simulator,
                &mut x,
                workspace,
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
        build_matrices(
            simulator,
            &x,
            &workspace.previous_iterate,
            &mut workspace.system,
        );
        let final_residual = workspace
            .system
            .residual_norm_with_scratch(&x, &mut workspace.residual);
        Self::update_profile(&stats, total_time, final_residual, false);

        Err(SimulatorError::NonConvergentMaxIter {
            max_iter: simulator.settings.maxiter,
            tol: simulator.settings.abstol,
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
        F: Fn(&Simulator<SO>, &[Numeric], &[Numeric], &mut LinearSystem),
    {
        stats.iterations = params.iter + 1;

        // The previous iterate is the `v_old` of junction limiting: every
        // evaluation of this step (full step and Armijo trials) is limited
        // against it.
        workspace.previous_iterate.clear();
        workspace.previous_iterate.extend_from_slice(x);

        // Build the linear system at the current point (pure assembly,
        // reusing the workspace buffer).
        let jacobian_start = Timer::start();
        build_matrices(
            simulator,
            x,
            &workspace.previous_iterate,
            &mut workspace.system,
        );
        stats.jacobian_time += jacobian_start.elapsed_ms();

        // Compute the merit function ‖F(x)‖ from the assembled system.
        let residual_start = Timer::start();
        let residual_norm = workspace
            .system
            .residual_norm_with_scratch(x, &mut workspace.residual);
        stats.residual_time += residual_start.elapsed_ms();
        // Profiling: one trace line per iteration (feature-gated, no-op otherwise).
        super::newton_profiling::record_residual(
            params.iter,
            residual_norm,
            &workspace.residual,
            &simulator.vars,
        );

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
        // Linear-solve accuracy: how well x_new satisfies the assembled system.
        let linear_residual = workspace
            .system
            .residual_norm_with_scratch(&workspace.x_new, &mut workspace.residual);
        super::newton_profiling::record_step(
            params.iter,
            x,
            &workspace.x_next,
            workspace.last_alpha,
            workspace.last_fallback,
            linear_residual,
            residual_norm,
        );
        if workspace.last_fallback {
            #[cfg(feature = "profiling")]
            self.check_jacobian(simulator, x, workspace, build_matrices, residual_norm);
        }

        // Check convergence on the accepted iterate: the raw Newton step may
        // keep oscillating while the limited iterate already sits at the
        // solution. The residual must be small as well - the step-size test
        // alone accepts stalled iterations.
        build_matrices(
            simulator,
            &workspace.x_next,
            &workspace.previous_iterate,
            &mut workspace.system,
        );
        let accepted_residual = workspace
            .system
            .residual_norm_with_scratch(&workspace.x_next, &mut workspace.residual);
        if simulator.has_converged(x, &workspace.x_next)
            && accepted_residual <= simulator.settings.abstol
        {
            let total_time = params.total_start.elapsed().as_secs_f64() * 1000.0;
            Self::update_profile(stats, total_time, accepted_residual, true);
            std::mem::swap(x, &mut workspace.x_next);
            return ControlFlow::Break(Ok(std::mem::take(x)));
        }
        std::mem::swap(x, &mut workspace.x_next);
        ControlFlow::Continue(())
    }

    /// Profiling: finite-difference check of the assembled Jacobian along the
    /// Newton direction when the line search fell back to `alpha_min`.
    ///
    /// Compares the residual at `x + eps·d` with the Jacobian's prediction
    /// `‖F(x) + eps·A·d‖` at two scales below the junction limiter threshold.
    #[cfg(feature = "profiling")]
    fn check_jacobian<SO: Solver, F>(
        &self,
        simulator: &Simulator<SO>,
        x: &[Numeric],
        workspace: &mut NewtonWorkspace,
        build_matrices: &F,
        residual_norm: Numeric,
    ) where
        F: Fn(&Simulator<SO>, &[Numeric], &[Numeric], &mut LinearSystem),
    {
        [1e-6, 1e-4].iter().for_each(|&eps| {
            let trial: Vec<Numeric> = x
                .iter()
                .zip(workspace.delta.iter())
                .map(|(&xi, &di)| Numeric::mul_add(eps, di, xi))
                .collect();
            workspace.trial.clear();
            workspace.trial.extend(trial);
            // Predicted by the Jacobian assembled at x.
            build_matrices(simulator, x, x, &mut workspace.system);
            let predicted = workspace
                .system
                .residual_norm_with_scratch(&workspace.trial, &mut workspace.residual);
            // Actual residual at the perturbed point.
            build_matrices(simulator, &workspace.trial, x, &mut workspace.system);
            let actual = workspace
                .system
                .residual_norm_with_scratch(&workspace.trial, &mut workspace.residual);
            super::newton_profiling::record_jacobian_check(
                eps,
                residual_norm,
                predicted,
                actual,
            );
        });
    }

    /// Send the accumulated Newton statistics to the profiling counters.
    #[cfg(feature = "profiling")]
    fn update_profile(
        stats: &NewtonStats,
        total_time: f64,
        final_residual: Numeric,
        converged: bool,
    ) {
        super::newton_profiling::set_profile(NewtonProfile {
            iterations: stats.iterations,
            armijo_steps: stats.armijo_steps,
            jacobian_time_ms: stats.jacobian_time,
            solve_time_ms: stats.solve_time,
            residual_time_ms: stats.residual_time,
            total_time_ms: total_time,
            final_residual,
            converged,
        });
    }

    /// No-op without the `profiling` feature.
    #[cfg(not(feature = "profiling"))]
    const fn update_profile(_: &NewtonStats, _: f64, _: Numeric, _: bool) {}

    /// Compute the next iterate, applying Armijo backtracking if the step was difficult.
    /// Returns the number of rejected trial steps.
    fn next_iterate<SO: Solver, F>(
        &self,
        simulator: &Simulator<SO>,
        x: &[Numeric],
        use_backtrack: bool,
        residual_norm: Numeric,
        build_matrices: &F,
        workspace: &mut NewtonWorkspace,
    ) -> usize
    where
        F: Fn(&Simulator<SO>, &[Numeric], &[Numeric], &mut LinearSystem),
    {
        if use_backtrack {
            self.armijo_backtrack(simulator, x, residual_norm, build_matrices, workspace)
        } else {
            // Apply junction limiting to the full step as well
            limit_voltage_changes(
                x,
                &workspace.x_new,
                &workspace.voltage_mask,
                simulator.settings.temp,
                &mut workspace.x_next,
            );
            workspace.last_alpha = Numeric::one();
            workspace.last_fallback = false;
            0
        }
    }

    /// Perform Armijo backtracking line search
    ///
    /// Finds step size α satisfying the Armijo condition:
    /// ||F(x + αd)||² ≤ (1 - 2β*α) * ||F(x)||²
    ///
    /// The accepted step is written to `workspace.x_next`; returns the
    /// number of rejected trial steps.
    ///
    /// # Arguments
    /// * `simulator` - The simulator
    /// * `x` - Current point
    /// * `residual_norm` - ||F(x)|| at current point
    /// * `build_matrices` - Pure assembly closure for a trial point
    /// * `workspace` - Reused buffers (direction, mask, system, trials)
    fn armijo_backtrack<SO: Solver, F>(
        &self,
        simulator: &Simulator<SO>,
        x: &[Numeric],
        residual_norm: Numeric,
        build_matrices: &F,
        workspace: &mut NewtonWorkspace,
    ) -> usize
    where
        F: Fn(&Simulator<SO>, &[Numeric], &[Numeric], &mut LinearSystem),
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

        // Try each alpha value until convergence or Armijo condition is met.
        // NOTE: no matrix build here - the solver state must not be stamped
        // outside of the main iteration, and the residual is computed directly
        // from the device models.
        let backtracks = std::cell::Cell::new(0usize);
        let accepted_alpha = std::cell::Cell::new(alpha_min);
        let accepted = alpha_sequence.into_iter().find_map(|alpha| {
            Self::compute_step(alpha, x, workspace, simulator.settings.temp);

            // Assemble the system at the trial point and compute its residual
            build_matrices(
                simulator,
                &workspace.trial,
                &workspace.previous_iterate,
                &mut workspace.system,
            );
            let new_residual_norm = workspace
                .system
                .residual_norm_with_scratch(&workspace.trial, &mut workspace.residual);

            // A step within the step tolerance is only accepted when its
            // residual also qualifies - otherwise the iterate ping-pongs
            // between two points that are close but not a solution.
            let step_converged = simulator.has_converged(x, &workspace.trial)
                && new_residual_norm <= simulator.settings.abstol;

            // Armijo condition: ||F(x_new)|| ≤ (1 - β*α) * ||F(x)||
            // Accept any decrease as well: with strongly nonlinear devices the
            // Newton direction often only gives linear decrease.
            let armijo_threshold =
                beta.mul_add(-alpha, Numeric::one()).max(Numeric::zero()) * residual_norm;

            if step_converged
                || new_residual_norm < residual_norm
                || new_residual_norm <= armijo_threshold
            {
                accepted_alpha.set(alpha);
                Some(())
            } else {
                backtracks.set(backtracks.get() + 1);
                None
            }
        });

        // Fall back to the smallest step if nothing was accepted.
        if accepted.is_none() {
            Self::compute_step(alpha_min, x, workspace, simulator.settings.temp);
        }

        workspace.last_alpha = accepted_alpha.get();
        workspace.last_fallback = accepted.is_none();

        workspace.x_next.clear();
        workspace.x_next.extend_from_slice(&workspace.trial);
        backtracks.get()
    }

    /// Writes the junction-limited trial step `x + alpha·d` into
    /// `workspace.trial`.
    fn compute_step(alpha: Numeric, x: &[Numeric], workspace: &mut NewtonWorkspace, temp: Numeric) {
        workspace.raw.clear();
        workspace.raw.extend(
            x.iter()
                .zip(workspace.delta.iter())
                .map(|(&xi, &di)| Numeric::mul_add(alpha, di, xi)),
        );
        limit_voltage_changes(
            x,
            &workspace.raw,
            &workspace.voltage_mask,
            temp,
            &mut workspace.trial,
        );
    }
}

impl Default for NewtonArmijo {
    fn default() -> Self {
        Self::new()
    }
}
