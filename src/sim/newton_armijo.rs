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
//! 5. Repeat until a trial improves the residual or α becomes too small
//! 6. If no trial improved, the step fails: `alpha_min` is only the lower
//!    bound of the sequence, never an unconditional fallback, so a
//!    non-descent direction is never applied to the iterate
//! 7. A failed direction is retried with Levenberg-Marquardt damping:
//!    `(J + λ·max_diag·I)` * Δx = -`F(x_k)`, λ = 1e-3, 1e-2, 1e-1, 1. The
//!    shift is stamped on the assembled diagonal of every variable, which
//!    regularizes ill-conditioned solves; as λ grows the direction tends to
//!    the steepest-descent direction -`F` (the large-λ limit), a guaranteed
//!    descent direction for 0.5‖F‖². The first retry that survives the line
//!    search is applied; when all fail, the iteration fails as before. A
//!    solver error is never retried: a genuinely singular circuit still
//!    reports `MatrixNonInvertible` and falls back to gmin stepping.

#[cfg(feature = "profiling")]
use super::newton_profiling::NewtonProfile;
use super::newton_profiling::Timer;
use crate::sim::Simulator;
use crate::sim::SimulatorError;
use crate::sim::integration::CompanionCoeffs;
use crate::solver::Solver;
use crate::solver::system::LinearSystem;
use crate::spot::{ELE_CHRG, KB, Numeric};

use num::{One, Zero};
use std::ops::ControlFlow;
use std::time::Instant;

/// Initial Levenberg-Marquardt damping of a retried Newton direction.
const DAMPING_INITIAL: Numeric = 1e-3;

/// Factor the damping grows by on every retry.
const DAMPING_FACTOR: Numeric = 10.0;

/// Damped retries after a failed plain Newton attempt.
const MAX_DAMPING_RETRIES: usize = 4;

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

/// Terminal outcome of a Newton iteration.
type StepFlow = ControlFlow<Result<Vec<Numeric>, SimulatorError>>;

/// Outcome of one damping attempt of a Newton step.
enum AttemptOutcome {
    /// The direction failed; retry with a larger damping.
    Retry,
    /// The attempt ended the Newton iteration.
    Done(StepFlow),
}

impl AttemptOutcome {
    /// The terminal flow of the iteration, or `None` when it should retry
    /// with a larger damping.
    fn finish(self) -> Option<StepFlow> {
        match self {
            Self::Retry => None,
            Self::Done(flow) => Some(flow),
        }
    }
}

/// Data shared by the damping attempts of one Newton iteration.
struct AttemptContext<'a> {
    /// Merit function ‖F(x)‖ at the current iterate.
    residual_norm: Numeric,
    /// Whether the line search backtracks from its first trial.
    use_backtrack: bool,
    /// Index of the outer Newton iteration (trace).
    iteration: usize,
    /// Start of the solve (profiling timing).
    total_start: Instant,
    /// Absolute residual tolerance of the simulation.
    abstol: Numeric,
    /// Largest absolute diagonal entry of the assembled system.
    damping_scale: Numeric,
    /// Damping of the current attempt (0 for the plain Newton direction).
    lambda: Numeric,
    /// Linear-solve accuracy of the current attempt.
    linear_residual: Numeric,
    /// Counters updated by an accepted attempt.
    stats: &'a mut NewtonStats,
}

/// Outcome of the line search for one Newton step.
#[derive(Clone, Copy)]
enum LineSearchOutcome {
    /// A trial step was accepted; holds the number of rejected trials.
    Accepted(usize),
    /// No trial step improved the residual; the step must not be applied.
    Failed,
}

/// Best rejected line-search trial (lowest residual), tracked as scalars so
/// the Newton loop stays allocation-free.
struct BestTrial {
    /// Step size of the best rejected trial.
    alpha: Numeric,
    /// Residual norm of the best rejected trial.
    residual: Numeric,
}

impl BestTrial {
    /// Start with no trial considered: `alpha_min` and an infinite residual.
    const fn new(alpha_min: Numeric) -> Self {
        Self {
            alpha: alpha_min,
            residual: Numeric::INFINITY,
        }
    }

    /// Keep `alpha` when its residual is lower than the best so far.
    fn consider(&mut self, alpha: Numeric, residual: Numeric) {
        if residual < self.residual {
            self.alpha = alpha;
            self.residual = residual;
        }
    }
}

/// Outcome of the backtracking sequence of one line search.
struct BacktrackTrials {
    /// Accepted `(alpha, rejected trials before it)`, if any.
    accepted: Option<(Numeric, usize)>,
    /// Best rejected trial (lowest residual).
    best: BestTrial,
    /// Number of rejected trials.
    rejected: usize,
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
    /// Assembled system at the current iterate, before damping (source of
    /// every retry).
    undamped: LinearSystem,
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
            undamped: LinearSystem::new(vars),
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
            phase: "newton solve",
            max_iter: simulator.settings.maxiter,
            tol: simulator.settings.abstol,
            context: String::new(),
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
    ) -> StepFlow
    where
        F: Fn(&Simulator<SO>, &[Numeric], &[Numeric], &mut LinearSystem),
    {
        stats.iterations = params.iter + 1;

        // The previous iterate is the `v_old` of junction limiting: every
        // evaluation of this step (full step and Armijo trials) is limited
        // against it.
        workspace.previous_iterate.clear();
        workspace.previous_iterate.extend_from_slice(x);

        let (residual_norm, damping_scale) =
            Self::assemble_step(simulator, x, workspace, params.iter, stats, build_matrices);

        // Track difficulty: from the third iteration on, the line search
        // backtracks instead of accepting the full step unconditionally.
        stats.difficulty_count += 1;
        let mut context = AttemptContext {
            residual_norm,
            use_backtrack: stats.difficulty_count > 2,
            iteration: params.iter,
            total_start: params.total_start,
            abstol: simulator.settings.abstol,
            damping_scale,
            lambda: Numeric::zero(),
            linear_residual: Numeric::zero(),
            stats,
        };

        // First the plain Newton direction, then Levenberg-Marquardt damped
        // retries with growing λ.
        let run_attempt = |attempt: usize| {
            self.damped_attempt(
                simulator,
                x,
                workspace,
                &mut context,
                attempt,
                build_matrices,
            )
            .finish()
        };
        (0..=MAX_DAMPING_RETRIES)
            .find_map(run_attempt)
            .unwrap_or(ControlFlow::Continue(()))
    }

    /// Assemble the system at `x`, keep the undamped copy for the retries and
    /// record the residual trace.
    ///
    /// Returns the merit function ‖F(x)‖ and the largest absolute diagonal
    /// entry of the assembled system (the damping scale).
    fn assemble_step<SO: Solver, F>(
        simulator: &Simulator<SO>,
        x: &[Numeric],
        workspace: &mut NewtonWorkspace,
        iteration: usize,
        stats: &mut NewtonStats,
        build_matrices: &F,
    ) -> (Numeric, Numeric)
    where
        F: Fn(&Simulator<SO>, &[Numeric], &[Numeric], &mut LinearSystem),
    {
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
        // Keep the undamped system: retries copy it instead of re-assembling.
        workspace.undamped.copy_from(&workspace.system);

        // Compute the merit function ‖F(x)‖ from the assembled system.
        let residual_start = Timer::start();
        let residual_norm = workspace
            .system
            .residual_norm_with_scratch(x, &mut workspace.residual);
        stats.residual_time += residual_start.elapsed_ms();
        // Profiling: one trace line per iteration (feature-gated, no-op otherwise).
        super::newton_profiling::record_residual(
            iteration,
            residual_norm,
            &workspace.residual,
            &simulator.vars,
        );
        let damping_scale = diagonal_scale(&workspace.undamped);
        (residual_norm, damping_scale)
    }

    /// Restore the undamped system and stamp the damping of the current
    /// attempt on it.
    fn damped_system(workspace: &mut NewtonWorkspace, x: &[Numeric], context: &AttemptContext<'_>) {
        workspace.system.copy_from(&workspace.undamped);
        stamp_damping(
            &mut workspace.system,
            x,
            context.damping_scale,
            context.lambda,
        );
    }

    /// Run one damping attempt: solve the (possibly damped) system, then run
    /// the line search on its direction.
    ///
    /// Returns [`AttemptOutcome::Retry`] when the direction failed and a
    /// larger damping may repair it; otherwise the attempt ended the iteration.
    fn damped_attempt<SO: Solver, F>(
        &self,
        simulator: &mut Simulator<SO>,
        x: &mut Vec<Numeric>,
        workspace: &mut NewtonWorkspace,
        context: &mut AttemptContext<'_>,
        attempt: usize,
        build_matrices: &F,
    ) -> AttemptOutcome
    where
        F: Fn(&Simulator<SO>, &[Numeric], &[Numeric], &mut LinearSystem),
    {
        context.lambda = damping(attempt);
        Self::damped_system(workspace, x, context);
        let solve_start = Timer::start();
        if let Err(error) = Self::solve_direction(simulator, x, workspace) {
            return AttemptOutcome::Done(ControlFlow::Break(Err(error)));
        }
        context.stats.solve_time += solve_start.elapsed_ms();
        // Linear-solve accuracy: how well x_new satisfies the solved system.
        context.linear_residual = workspace
            .system
            .residual_norm_with_scratch(&workspace.x_new, &mut workspace.residual);

        // Zero direction: the solve returned x. Without a direction the line
        // search can only re-evaluate x, so treat it as a failed attempt and
        // retry with more damping, which can move an ill-conditioned solve.
        // (A hard solver error is not retried - see `solve_direction`.)
        if workspace.delta.iter().all(|&d| d == Numeric::zero()) {
            return self.zero_direction(x, workspace, context, attempt);
        }

        let line_search = self.next_iterate(
            simulator,
            x,
            context.use_backtrack,
            context.residual_norm,
            build_matrices,
            workspace,
        );
        if let LineSearchOutcome::Accepted(backtracks) = line_search {
            context.stats.armijo_steps += backtracks;
        } else if attempt < MAX_DAMPING_RETRIES {
            return AttemptOutcome::Retry;
        }
        self.complete_attempt(
            simulator,
            x,
            workspace,
            context,
            line_search,
            build_matrices,
        )
    }

    /// Record the attempt that ended the iteration and route its outcome: a
    /// failed line search never writes the trial into `x`.
    fn complete_attempt<SO: Solver, F>(
        &self,
        simulator: &Simulator<SO>,
        x: &mut Vec<Numeric>,
        workspace: &mut NewtonWorkspace,
        context: &AttemptContext<'_>,
        line_search: LineSearchOutcome,
        build_matrices: &F,
    ) -> AttemptOutcome
    where
        F: Fn(&Simulator<SO>, &[Numeric], &[Numeric], &mut LinearSystem),
    {
        Self::record_attempt(x, workspace, context);
        // The Jacobian check compares the undamped system with the direction
        // it produced: a damped direction would mix the two, so skip it.
        if workspace.last_fallback && context.lambda <= Numeric::zero() {
            #[cfg(feature = "profiling")]
            self.check_jacobian(
                simulator,
                x,
                workspace,
                build_matrices,
                context.residual_norm,
            );
        }
        // A failed line search must never be written into x: the best
        // rejected trial stays in x_next for the trace only.
        if matches!(line_search, LineSearchOutcome::Failed) {
            return AttemptOutcome::Done(Self::failed_step(
                x,
                context.residual_norm,
                context.abstol,
                context.stats.iterations,
            ));
        }
        self.finish_accepted(simulator, x, workspace, context, build_matrices)
    }

    /// Solve the current system and write the Newton direction `x_new - x`
    /// into `workspace.delta`.
    ///
    /// A solver error is returned as-is: it is never retried with more
    /// damping, so a genuinely singular circuit still reports
    /// `MatrixNonInvertible`.
    fn solve_direction<SO: Solver>(
        simulator: &mut Simulator<SO>,
        x: &[Numeric],
        workspace: &mut NewtonWorkspace,
    ) -> Result<(), SimulatorError> {
        let solution = simulator
            .solver
            .solve(&workspace.system)
            .map_err(SimulatorError::from)?;
        workspace.x_new.clear();
        workspace.x_new.extend_from_slice(solution);
        workspace.delta.clear();
        workspace.delta.extend(
            workspace
                .x_new
                .iter()
                .zip(x.iter())
                .map(|(&new, &old)| new - old),
        );
        Ok(())
    }

    /// Finish a zero-direction attempt: accept a converged point, retry while
    /// damping remains, otherwise record the step and report the failure.
    fn zero_direction(
        &self,
        x: &mut Vec<Numeric>,
        workspace: &mut NewtonWorkspace,
        context: &AttemptContext<'_>,
        attempt: usize,
    ) -> AttemptOutcome {
        if context.residual_norm <= context.abstol {
            let total_time = context.total_start.elapsed().as_secs_f64() * 1000.0;
            Self::update_profile(context.stats, total_time, context.residual_norm, true);
            return AttemptOutcome::Done(ControlFlow::Break(Ok(std::mem::take(x))));
        }
        if attempt < MAX_DAMPING_RETRIES {
            return AttemptOutcome::Retry;
        }
        workspace.x_next.clear();
        workspace.x_next.extend_from_slice(x);
        workspace.last_alpha = self.parameters.alpha_min;
        workspace.last_fallback = true;
        Self::record_attempt(x, workspace, context);
        AttemptOutcome::Done(Self::failed_step(
            x,
            context.residual_norm,
            context.abstol,
            context.stats.iterations,
        ))
    }

    /// Record the attempt that ended the iteration in the profiling trace.
    fn record_attempt(x: &[Numeric], workspace: &NewtonWorkspace, context: &AttemptContext<'_>) {
        super::newton_profiling::record_step(
            context.iteration,
            step_norm(x, &workspace.x_next),
            workspace.last_alpha,
            workspace.last_fallback,
            context.lambda,
            context.linear_residual,
            context.residual_norm,
        );
    }

    /// Finish an accepted attempt: convergence check on the accepted iterate,
    /// then swap it into `x`.
    fn finish_accepted<SO: Solver, F>(
        &self,
        simulator: &Simulator<SO>,
        x: &mut Vec<Numeric>,
        workspace: &mut NewtonWorkspace,
        context: &AttemptContext<'_>,
        build_matrices: &F,
    ) -> AttemptOutcome
    where
        F: Fn(&Simulator<SO>, &[Numeric], &[Numeric], &mut LinearSystem),
    {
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
            let total_time = context.total_start.elapsed().as_secs_f64() * 1000.0;
            Self::update_profile(context.stats, total_time, accepted_residual, true);
            std::mem::swap(x, &mut workspace.x_next);
            return AttemptOutcome::Done(ControlFlow::Break(Ok(std::mem::take(x))));
        }
        std::mem::swap(x, &mut workspace.x_next);
        AttemptOutcome::Done(ControlFlow::Continue(()))
    }

    /// Terminal outcome of a failed Newton step.
    ///
    /// The iterate is returned when it already satisfies the residual
    /// tolerance (the step test was the only failing criterion); otherwise the
    /// iteration is reported as non-convergent so the caller can fall back to
    /// gmin stepping or a shorter transient timestep.
    fn failed_step(
        x: &mut Vec<Numeric>,
        residual_norm: Numeric,
        abstol: Numeric,
        iterations: usize,
    ) -> ControlFlow<Result<Vec<Numeric>, SimulatorError>> {
        if residual_norm <= abstol {
            ControlFlow::Break(Ok(std::mem::take(x)))
        } else {
            ControlFlow::Break(Err(SimulatorError::NonConvergentMaxIter {
                phase: "newton solve",
                max_iter: iterations,
                tol: abstol,
                context: String::new(),
            }))
        }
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
            super::newton_profiling::record_jacobian_check(eps, residual_norm, predicted, actual);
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
    ///
    /// Returns the line-search outcome; `Accepted` carries the number of
    /// rejected trial steps.
    fn next_iterate<SO: Solver, F>(
        &self,
        simulator: &Simulator<SO>,
        x: &[Numeric],
        use_backtrack: bool,
        residual_norm: Numeric,
        build_matrices: &F,
        workspace: &mut NewtonWorkspace,
    ) -> LineSearchOutcome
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
            LineSearchOutcome::Accepted(0)
        }
    }

    /// Perform Armijo backtracking line search
    ///
    /// Tries the step sizes α = 1, ρ, ρ², … down to `alpha_min`, accepting the
    /// first trial that satisfies the Armijo condition, strictly lowers the
    /// residual or is step-converged with a residual within tolerance.
    ///
    /// The `alpha_min` fallback is not unconditional: after the sequence it is
    /// evaluated once more and accepted only under the same improvement tests.
    /// If nothing improves, the search fails - the best rejected trial is kept
    /// in `workspace.x_next` for the trace and is never applied to `x`.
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
    ) -> LineSearchOutcome
    where
        F: Fn(&Simulator<SO>, &[Numeric], &[Numeric], &mut LinearSystem),
    {
        let mut trials =
            self.backtrack_trials(simulator, x, residual_norm, build_matrices, workspace);
        if let Some((alpha, rejected)) = trials.accepted {
            Self::record_trial(alpha, false, workspace);
            return LineSearchOutcome::Accepted(rejected);
        }

        // Honest fallback: alpha_min is the lower bound of the sequence, not
        // an unconditional acceptance.
        if self.fallback_trial(
            simulator,
            x,
            residual_norm,
            build_matrices,
            workspace,
            &mut trials.best,
        ) {
            LineSearchOutcome::Accepted(trials.rejected)
        } else {
            LineSearchOutcome::Failed
        }
    }

    /// Run the backtracking sequence α = 1, ρ, ρ², … down to `alpha_min`.
    ///
    /// Stops at the first accepted trial. The best rejected trial is tracked
    /// as scalars only (allocation-free): its step is rebuilt on the terminal
    /// failure path.
    fn backtrack_trials<SO: Solver, F>(
        &self,
        simulator: &Simulator<SO>,
        x: &[Numeric],
        residual_norm: Numeric,
        build_matrices: &F,
        workspace: &mut NewtonWorkspace,
    ) -> BacktrackTrials
    where
        F: Fn(&Simulator<SO>, &[Numeric], &[Numeric], &mut LinearSystem),
    {
        let params = self.parameters();
        // Backtracking sequence: 1.0, rho, rho^2, ... down to alpha_min.
        let alpha_sequence = std::iter::successors(Some(Numeric::one()), |&alpha| {
            let next = alpha * params.rho;
            if next >= params.alpha_min {
                Some(next)
            } else {
                None
            }
        })
        .take(params.max_backtrack);

        let mut best = BestTrial::new(params.alpha_min);
        let mut rejected = 0usize;
        let accepted = alpha_sequence.into_iter().find_map(|alpha| {
            let new_residual = Self::trial_residual(simulator, x, alpha, build_matrices, workspace);
            if self.accepts_trial(
                simulator,
                x,
                &workspace.trial,
                new_residual,
                residual_norm,
                alpha,
            ) {
                Some((alpha, rejected))
            } else {
                rejected += 1;
                best.consider(alpha, new_residual);
                None
            }
        });
        BacktrackTrials {
            accepted,
            best,
            rejected,
        }
    }

    /// Evaluate the `alpha_min` fallback once after every regular trial was
    /// rejected.
    ///
    /// Accepts only a step that strictly lowers the residual or is
    /// step-converged. Otherwise the best rejected trial is rebuilt into
    /// `workspace.trial`/`x_next` for the trace and `false` is returned - the
    /// step must not be applied.
    fn fallback_trial<SO: Solver, F>(
        &self,
        simulator: &Simulator<SO>,
        x: &[Numeric],
        residual_norm: Numeric,
        build_matrices: &F,
        workspace: &mut NewtonWorkspace,
        best: &mut BestTrial,
    ) -> bool
    where
        F: Fn(&Simulator<SO>, &[Numeric], &[Numeric], &mut LinearSystem),
    {
        let alpha_min = self.parameters.alpha_min;
        let residual = Self::trial_residual(simulator, x, alpha_min, build_matrices, workspace);
        let step_converged =
            simulator.has_converged(x, &workspace.trial) && residual <= simulator.settings.abstol;
        if residual < residual_norm || step_converged {
            Self::record_trial(alpha_min, true, workspace);
            return true;
        }
        best.consider(alpha_min, residual);
        Self::compute_step(best.alpha, x, workspace, simulator.settings.temp);
        Self::record_trial(best.alpha, true, workspace);
        false
    }

    /// Evaluate one line-search trial: writes the junction-limited step for
    /// `alpha` into `workspace.trial`, assembles the system at that point and
    /// returns the residual norm of the trial.
    fn trial_residual<SO: Solver, F>(
        simulator: &Simulator<SO>,
        x: &[Numeric],
        alpha: Numeric,
        build_matrices: &F,
        workspace: &mut NewtonWorkspace,
    ) -> Numeric
    where
        F: Fn(&Simulator<SO>, &[Numeric], &[Numeric], &mut LinearSystem),
    {
        Self::compute_step(alpha, x, workspace, simulator.settings.temp);
        build_matrices(
            simulator,
            &workspace.trial,
            &workspace.previous_iterate,
            &mut workspace.system,
        );
        workspace
            .system
            .residual_norm_with_scratch(&workspace.trial, &mut workspace.residual)
    }

    /// Whether a trial step is acceptable: step-converged with a residual
    /// within tolerance, a strict residual decrease, or the Armijo threshold.
    fn accepts_trial<SO: Solver>(
        &self,
        simulator: &Simulator<SO>,
        x: &[Numeric],
        trial: &[Numeric],
        new_residual: Numeric,
        residual_norm: Numeric,
        alpha: Numeric,
    ) -> bool {
        // A step within the step tolerance is only accepted when its residual
        // also qualifies - otherwise the iterate ping-pongs between two points
        // that are close but not a solution.
        let step_converged =
            simulator.has_converged(x, trial) && new_residual <= simulator.settings.abstol;
        // Armijo condition: ||F(x_new)|| ≤ (1 - β*α) * ||F(x)||.
        // Accept any decrease as well: with strongly nonlinear devices the
        // Newton direction often only gives linear decrease.
        let armijo_threshold = self
            .parameters
            .beta
            .mul_add(-alpha, Numeric::one())
            .max(Numeric::zero())
            * residual_norm;
        step_converged || new_residual < residual_norm || new_residual <= armijo_threshold
    }

    /// Record the current trial step for the trace: its `alpha`, whether it is
    /// the `alpha_min` fallback, and the step itself in `x_next`.
    fn record_trial(alpha: Numeric, fallback: bool, workspace: &mut NewtonWorkspace) {
        workspace.last_alpha = alpha;
        workspace.last_fallback = fallback;
        workspace.x_next.clear();
        workspace.x_next.extend_from_slice(&workspace.trial);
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

/// Euclidean norm of the step `x_new - x_old`.
#[cfg(feature = "profiling")]
fn step_norm(x_old: &[Numeric], x_new: &[Numeric]) -> Numeric {
    x_new
        .iter()
        .zip(x_old)
        .map(|(&new, &old)| (new - old) * (new - old))
        .sum::<Numeric>()
        .sqrt()
}

/// No-op without the `profiling` feature: the norm is not computed.
#[cfg(not(feature = "profiling"))]
const fn step_norm(_: &[Numeric], _: &[Numeric]) -> Numeric {
    0.0
}

/// Damping of retry `attempt`: zero for the plain Newton direction, then
/// `DAMPING_INITIAL * DAMPING_FACTOR^(attempt - 1)`.
fn damping(attempt: usize) -> Numeric {
    match attempt {
        0 => Numeric::zero(),
        _ => (1..attempt).fold(DAMPING_INITIAL, |lambda, _| lambda * DAMPING_FACTOR),
    }
}

/// Largest absolute diagonal entry of the assembled system.
///
/// The solver pattern contains every diagonal, so this scale covers every
/// variable of the damping shift.
fn diagonal_scale(system: &LinearSystem) -> Numeric {
    system
        .a()
        .iter()
        .fold(Numeric::zero(), |scale, &(row, col, value)| {
            if row == col {
                scale.max(value.abs())
            } else {
                scale
            }
        })
}

/// Stamp the Levenberg-Marquardt shift `λ·max_diag` on the diagonal of every
/// variable.
///
/// The shifted system is `(A + λD)·x_new = b + λD·x`, i.e. the direction
/// `d = x_new - x` solves `(A + λD)·d = -F`: as λ grows it tends to the
/// steepest-descent direction `-F`, and the shift regularizes ill-conditioned
/// solves. A zero scale falls back to a unit shift. A hard solver error is
/// still reported, never retried: a genuinely singular circuit must not be
/// papered over (gmin stepping is its fallback).
fn stamp_damping(system: &mut LinearSystem, x: &[Numeric], scale: Numeric, lambda: Numeric) {
    if lambda <= Numeric::zero() {
        return;
    }
    let scale = if scale > Numeric::zero() {
        scale
    } else {
        Numeric::one()
    };
    let damping = lambda * scale;
    (0..system.vars()).for_each(|idx| {
        system.stamp_a((idx, idx, damping));
        system.stamp_b((idx, damping * x[idx]));
    });
}

impl Default for NewtonArmijo {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
