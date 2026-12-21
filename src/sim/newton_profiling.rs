//! Profiling instrumentation for the Newton-Raphson solver.
//!
//! Detailed timing and iteration counting to track where time is spent in
//! nonlinear simulation.
//!
//! Compiled only with the `profiling` feature (`cargo build --features
//! profiling`): without it every helper is a zero-cost no-op, so no timing
//! code runs in the hot loop and none is kept in the binary. With the feature
//! enabled, every Newton iteration prints its residual norm and keeps it in
//! [`residual_history`].

#[cfg(feature = "profiling")]
use crate::models::Unit;
use crate::models::Variable;
use crate::spot::Numeric;
#[cfg(feature = "profiling")]
use std::time::Instant;

/// Profiling statistics for Newton-Raphson solver
#[cfg(feature = "profiling")]
#[derive(Debug, Clone, Default)]
pub struct NewtonProfile {
    /// Total Newton iterations
    pub iterations: usize,
    /// Total Armijo backtracking steps
    pub armijo_steps: usize,
    /// Time spent building Jacobian matrices
    pub jacobian_time_ms: f64,
    /// Time spent in linear solver
    pub solve_time_ms: f64,
    /// Time spent computing residuals
    pub residual_time_ms: f64,
    /// Total time
    pub total_time_ms: f64,
    /// Final residual norm
    pub final_residual: f64,
    /// Whether converged
    pub converged: bool,
}

#[cfg(feature = "profiling")]
impl NewtonProfile {
    pub const fn new() -> Self {
        Self {
            iterations: 0,
            armijo_steps: 0,
            jacobian_time_ms: 0.0,
            solve_time_ms: 0.0,
            residual_time_ms: 0.0,
            total_time_ms: 0.0,
            final_residual: 0.0,
            converged: false,
        }
    }

    /// Print profiling results to stderr
    pub fn print_report(&self, circuit_name: &str) {
        eprintln!("\n{}", "=".repeat(80));
        eprintln!("NEWTON-RAPHSON PROFILING REPORT");
        eprintln!("Circuit: {circuit_name}");
        eprintln!("{}=", "=".repeat(80));
        eprintln!("Newton iterations:      {}", self.iterations);
        eprintln!("Armijo backtracks:      {}", self.armijo_steps);
        if self.iterations > 0 {
            eprintln!(
                "Backtracks/iteration:   {:.2}",
                self.armijo_steps as f64 / self.iterations as f64
            );
        }
        eprintln!();
        eprintln!("Time breakdown:");
        eprintln!(
            "  Jacobian build:       {:8.2} ms ({:5.1}%)",
            self.jacobian_time_ms,
            self.jacobian_time_ms / self.total_time_ms * 100.0
        );
        eprintln!(
            "  Linear solve:         {:8.2} ms ({:5.1}%)",
            self.solve_time_ms,
            self.solve_time_ms / self.total_time_ms * 100.0
        );
        eprintln!(
            "  Residual compute:     {:8.2} ms ({:5.1}%)",
            self.residual_time_ms,
            self.residual_time_ms / self.total_time_ms * 100.0
        );
        eprintln!("  Total:                {:8.2} ms", self.total_time_ms);
        eprintln!();
        eprintln!("Per-iteration averages:");
        if self.iterations > 0 {
            eprintln!(
                "  Jacobian:             {:8.2} ms/iter",
                self.jacobian_time_ms / self.iterations as f64
            );
            eprintln!(
                "  Solve:                {:8.2} ms/iter",
                self.solve_time_ms / self.iterations as f64
            );
            eprintln!(
                "  Residual:             {:8.2} ms/iter",
                self.residual_time_ms / self.iterations as f64
            );
        }
        eprintln!();
        eprintln!("Convergence:");
        eprintln!("  Final residual:       {:.6e}", self.final_residual);
        eprintln!(
            "  Converged:            {}",
            if self.converged { "YES ✓" } else { "NO ✗" }
        );
        let history = residual_history();
        if let (Some(first), Some(min), Some(last)) = (
            history.first(),
            history.iter().copied().reduce(f64::min),
            history.last(),
        ) {
            eprintln!("  Residual history:     {} iterations recorded", history.len());
            eprintln!("    First / min / last: {first:.3e} / {min:.3e} / {last:.3e}");
        }
        eprintln!("{}\n", "=".repeat(80));
    }
}

// Thread-local storage for current profiling data
#[cfg(feature = "profiling")]
thread_local! {
    static CURRENT_PROFILE: std::cell::RefCell<NewtonProfile> =
        const { std::cell::RefCell::new(NewtonProfile::new()) };
    static RESIDUAL_HISTORY: std::cell::RefCell<Vec<f64>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Start profiling a Newton-Raphson solve
#[cfg(feature = "profiling")]
pub fn start_profile() {
    CURRENT_PROFILE.with(|p| {
        *p.borrow_mut() = NewtonProfile::new();
    });
    RESIDUAL_HISTORY.with(|history| history.borrow_mut().clear());
}

/// Record one Newton iteration: print its residual norm together with the
/// largest residual component (variable name and unit), and keep the norm for
/// [`residual_history`].
#[cfg(feature = "profiling")]
pub fn record_residual(
    iteration: usize,
    residual: Numeric,
    residual_vector: &[Numeric],
    variables: &[Variable],
) {
    // Argmax of |r|: one pass, no allocation.
    let (idx, magnitude) = residual_vector
        .iter()
        .copied()
        .enumerate()
        .fold((0, 0.0), |(best_idx, largest), (idx, value)| {
            let magnitude = value.abs();
            if magnitude > largest {
                (idx, magnitude)
            } else {
                (best_idx, largest)
            }
        });
    let variable = variables.get(idx);
    let name = variable.map(Variable::name);
    let unit = variable.map_or(Unit::None, Variable::unit);
    eprintln!(
        "newton iteration {iteration:>5}: residual {residual:.6e} argmax |r| {magnitude:.6e} at [{idx}] {} ({unit})",
        name.as_deref().unwrap_or("?")
    );
    RESIDUAL_HISTORY.with(|history| history.borrow_mut().push(residual));
}

/// Record the accepted step of one Newton iteration: its norm, the accepted
/// line-search factor, whether the `alpha_min` fallback was used and how
/// accurately the linear solve satisfied the system (`‖A·x_new - b‖` against
/// the residual norm at the step start).
#[cfg(feature = "profiling")]
pub fn record_step(
    iteration: usize,
    x_old: &[Numeric],
    x_new: &[Numeric],
    alpha: f64,
    fallback: bool,
    linear_residual: f64,
    residual: f64,
) {
    let step_norm = x_new
        .iter()
        .zip(x_old)
        .map(|(&new, &old)| (new - old) * (new - old))
        .sum::<Numeric>()
        .sqrt();
    eprintln!(
        "newton step    {iteration:>5}: |dx| {step_norm:.6e} alpha {alpha:.3e}{} lin_res {linear_residual:.3e} ({:.1e} of F)",
        if fallback { " (fallback)" } else { "" },
        linear_residual / residual.max(f64::MIN_POSITIVE),
    );
}

/// No-op without the `profiling` feature.
#[cfg(not(feature = "profiling"))]
pub const fn record_step(_: usize, _: &[Numeric], _: &[Numeric], _: f64, _: bool, _: f64, _: f64) {}

/// Compare the residual at `x + eps·d` against the Jacobian's prediction
/// `‖F(x) + eps·A·d‖`.
#[cfg(feature = "profiling")]
pub fn record_jacobian_check(eps: f64, base: f64, predicted: f64, actual: f64) {
    eprintln!(
        "newton jacobian  : eps {eps:.0e} ‖F‖ {base:.6e} predicted {predicted:.6e} actual {actual:.6e} actual/predicted {:.3e}",
        actual / predicted.max(f64::MIN_POSITIVE)
    );
}

/// No-op without the `profiling` feature.
#[cfg(not(feature = "profiling"))]
pub const fn record_jacobian_check(_: f64, _: f64, _: f64, _: f64) {}

/// The residual norms recorded by the last Newton solve, in iteration order.
#[cfg(feature = "profiling")]
pub fn residual_history() -> Vec<f64> {
    RESIDUAL_HISTORY.with(|history| history.borrow().clone())
}

/// No-op without the `profiling` feature.
#[cfg(not(feature = "profiling"))]
pub const fn record_residual(
    _: usize,
    _: Numeric,
    _: &[Numeric],
    _: &[Variable],
) {
}

/// No-op without the `profiling` feature.
#[cfg(not(feature = "profiling"))]
pub const fn start_profile() {}

/// Get current profile (for reading, not modification)
#[cfg(feature = "profiling")]
pub fn get_profile() -> NewtonProfile {
    CURRENT_PROFILE.with(|p| p.borrow().clone())
}

/// Overwrite the current profile with the collected iteration data.
#[cfg(feature = "profiling")]
pub fn set_profile(profile: NewtonProfile) {
    CURRENT_PROFILE.with(|p| {
        *p.borrow_mut() = profile;
    });
}

/// Timing helper for measuring code blocks
#[cfg(feature = "profiling")]
pub struct Timer {
    start: Instant,
}

#[cfg(feature = "profiling")]
impl Timer {
    pub fn start() -> Self {
        Self {
            start: Instant::now(),
        }
    }

    pub fn elapsed_ms(&self) -> f64 {
        self.start.elapsed().as_secs_f64() * 1000.0
    }
}

/// Zero-cost timing placeholder without the `profiling` feature.
#[cfg(not(feature = "profiling"))]
pub struct Timer;

#[cfg(not(feature = "profiling"))]
impl Timer {
    /// No-op: no clock is read.
    pub const fn start() -> Self {
        Self
    }

    /// No-op: always zero.
    pub const fn elapsed_ms(&self) -> f64 {
        0.0
    }
}
