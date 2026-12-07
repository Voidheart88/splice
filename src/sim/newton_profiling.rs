//! Profiling instrumentation for Newton-Raphson solver
//!
//! This module adds detailed timing and iteration counting to track
//! where time is spent in nonlinear simulation.

use std::time::Instant;

/// Profiling statistics for Newton-Raphson solver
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

impl NewtonProfile {
    pub fn new() -> Self {
        Self::default()
    }

    /// Print profiling results to stderr
    pub fn print_report(&self, circuit_name: &str) {
        eprintln!("\n{}", "=".repeat(80));
        eprintln!("NEWTON-RAPHSON PROFILING REPORT");
        eprintln!("Circuit: {}", circuit_name);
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
        eprintln!("{}\n", "=".repeat(80));
    }
}

// Thread-local storage for current profiling data
thread_local! {
    static CURRENT_PROFILE: std::cell::RefCell<NewtonProfile> = std::cell::RefCell::new(NewtonProfile::new());
}

/// Start profiling a Newton-Raphson solve
pub fn start_profile() {
    CURRENT_PROFILE.with(|p| {
        *p.borrow_mut() = NewtonProfile::new();
    });
}

/// Get current profile (for reading, not modification)
pub fn get_profile() -> NewtonProfile {
    CURRENT_PROFILE.with(|p| p.borrow().clone())
}

/// Update profile with iteration data
#[allow(clippy::too_many_arguments)]
pub fn update_profile(
    iterations: usize,
    armijo_steps: usize,
    jacobian_time: f64,
    solve_time: f64,
    residual_time: f64,
    total_time: f64,
    final_residual: f64,
    converged: bool,
) {
    CURRENT_PROFILE.with(|p| {
        let mut profile = p.borrow_mut();
        profile.iterations = iterations;
        profile.armijo_steps = armijo_steps;
        profile.jacobian_time_ms = jacobian_time;
        profile.solve_time_ms = solve_time;
        profile.residual_time_ms = residual_time;
        profile.total_time_ms = total_time;
        profile.final_residual = final_residual;
        profile.converged = converged;
    });
}

/// Timing helper for measuring code blocks
pub struct Timer {
    start: Instant,
}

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
