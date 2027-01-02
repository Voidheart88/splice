//! Transient analysis.
//!
//! Steps the circuit through time with the selected integration method
//! (Backward Euler, Trapezoidal, BDF): the constant stamps form a base
//! assembled once per run, each timestep appends its time-variant companion
//! stamps and solves the Newton loop for the new time point.

use log::info;

use crate::Simulator;
use crate::sim::SimulatorError;
use crate::sim::integration::CompanionCoeffs;
use crate::sim::newton_armijo::{ArmijoParameters, NewtonArmijo, NewtonWorkspace};
use crate::sim::simulation_result::Sim;
use crate::solver::system::SystemMark;
use crate::solver::{LinearSystem, Solver};
use crate::spot::*;
use num::Zero;

/// Reused buffers across transient timesteps.
struct TranWorkspace {
    /// Base linear system: constant stamps once, time-variant stamps per step.
    base: LinearSystem,
    /// Mark after the constant stamps, so a step only appends its own.
    constant_mark: SystemMark,
    /// Newton iteration buffers.
    newton: NewtonWorkspace,
}

impl TranWorkspace {
    /// Create empty buffers for `vars` unknowns.
    fn new(vars: usize) -> Self {
        Self {
            base: LinearSystem::new(vars),
            constant_mark: (0, 0, 0, 0),
            newton: NewtonWorkspace::new(vars),
        }
    }
}

pub(super) trait TranSimulation<SO: Solver> {
    fn run_tran(
        &mut self,
        tstep: &Numeric,
        tstop: &Numeric,
        uic: bool,
    ) -> Result<Sim, SimulatorError>;
}

impl<SO: Solver> TranSimulation<SO> for Simulator<SO> {
    fn run_tran(
        &mut self,
        tstep: &Numeric,
        tstop: &Numeric,
        uic: bool,
    ) -> Result<Sim, SimulatorError> {
        info!("Run transient analysis");

        // Get initial operating point (or zeros when UIC is requested / ICs present).
        let use_uic = uic || !self.initial_conditions.is_empty();
        let mut x_op: Vec<Numeric> = if use_uic {
            vec![0.0; self.vars.len()]
        } else {
            self.find_op()?.iter().map(|op| op.1).collect()
        };
        // ICs provide explicit initial node voltages / branch currents.
        self.initial_conditions.iter().for_each(|ic| {
            if let Ok(Some(idx)) = self.resolve_initial_condition(ic)
                && let Some(slot) = x_op.get_mut(idx)
            {
                *slot = ic.value;
            }
        });

        // The requested timestep is the initial step. A very small tstep
        // signals adaptive mode: the step may then grow (or shrink) from the
        // error estimate between consecutive solutions, up to the adaptive
        // limit. Without adaptive mode the requested step is kept.
        let use_adaptive = *tstep <= ADAPTIVE_INITIAL_TIMESTEP;
        let tstop_val = *tstop;
        let mut timestep = (*tstep).min(tstop_val).max(ADAPTIVE_MIN_TIMESTEP);

        // Initialize capacitor voltages and inductor currents from the OP solution.
        // This preserves DC operating-point initial conditions (ngspice default behavior).
        let init_coeffs = CompanionCoeffs::for_method(&self.settings.integration, timestep);
        self.update_capacitor_voltages(&x_op, &CompanionCoeffs::dc());
        self.update_inductor_currents(&x_op, &init_coeffs);

        // Store the initial condition (t=0).
        let mut x_prev = x_op;
        let mut results = vec![(Numeric::zero(), Self::add_var_name(x_prev.clone()))];

        let mut workspace = TranWorkspace::new(self.vars.len());
        // The constant part of the system never changes: assemble it once and
        // append only time-variant stamps per timestep.
        self.assemble_constant_into(&mut workspace.base);
        workspace.constant_mark = workspace.base.mark();

        let mut time = Numeric::zero();
        loop {
            let remaining = tstop_val - time;
            if remaining <= Numeric::zero() || remaining < ADAPTIVE_MIN_TIMESTEP {
                break;
            }
            // Never step past the stop time.
            let mut step = timestep.min(remaining);

            // A failed Newton at this step is retried with a shorter step.
            let x_current = tran_step_with_retry(self, &x_prev, time, &mut step, &mut workspace)?;
            time += step;
            results.push((time, Self::add_var_name(x_current.clone())));

            if use_adaptive {
                timestep = self.adjust_timestep(&x_prev, &x_current, step);
            }
            x_prev = x_current;
        }

        Ok(Sim::Tran(results))
    }
}

const fn timestep_too_small(
    time: Numeric,
    timestep: Numeric,
    max_iter: usize,
    tol: Numeric,
) -> SimulatorError {
    SimulatorError::TimestepTooSmall {
        phase: "transient analysis",
        time,
        timestep,
        min_timestep: ADAPTIVE_MIN_TIMESTEP,
        max_iter,
        tol,
    }
}
/// Advance one timestep, shrinking the step when Newton fails.
///
/// A failed nonlinear solve is much easier on a shorter interval, so the
/// step is halved (up to [`TRAN_STEP_RETRIES`] times, not below
/// [`ADAPTIVE_MIN_TIMESTEP`]) before giving up. `step` is updated to the
/// step that succeeded.
fn tran_step_with_retry<SO: Solver>(
    simulator: &mut Simulator<SO>,
    x_prev: &[Numeric],
    time: Numeric,
    step: &mut Numeric,
    workspace: &mut TranWorkspace,
) -> Result<Vec<Numeric>, SimulatorError> {
    let mut retries = 0;
    loop {
        match simulator.tran_step(x_prev, time + *step, *step, workspace) {
            Ok(x_current) => return Ok(x_current),
            Err(error @ SimulatorError::NonConvergentMaxIter { .. })
                if retries < TRAN_STEP_RETRIES && *step > ADAPTIVE_MIN_TIMESTEP =>
            {
                retries += 1;
                *step *= TRAN_STEP_SHRINK;
                info!("tran step failed ({error}) - retrying with dt={step:e}");
            }
            Err(SimulatorError::NonConvergentMaxIter { max_iter, tol, .. }) => {
                return Err(timestep_too_small(time + *step, *step, max_iter, tol));
            }
            Err(error) => return Err(error.with_phase("transient analysis")),
        }
    }
}

impl<SO: Solver> Simulator<SO> {
    /// Advance the transient simulation by one timestep of length `timestep`
    /// ending at time `t`.
    fn tran_step(
        &mut self,
        x_prev: &[Numeric],
        t: Numeric,
        timestep: Numeric,
        workspace: &mut TranWorkspace,
    ) -> Result<Vec<Numeric>, SimulatorError> {
        // Get integration method once per timestep
        let integration_method = self.settings.integration.clone();
        // Precompute companion-model coefficients once per timestep; they
        // must match the actual time advance.
        let coeffs = CompanionCoeffs::for_method(&integration_method, timestep);

        // Base system for this timestep: reuse the constant stamps and append
        // the time-variant ones.
        workspace.base.truncate(workspace.constant_mark);
        self.stamp_time_variant(&coeffs, &t, &mut workspace.base);
        let mark = workspace.base.mark();

        let x_current = if self.has_nonlinear_elements() {
            // Newton-Raphson iteration within each time step with Armijo backtracking
            let armijo_solver = NewtonArmijo::with_parameters(ArmijoParameters::default());
            let base = &workspace.base;
            let build = |sim: &Self, x: &[Numeric], _: &[Numeric], system: &mut LinearSystem| {
                system.copy_from(base);
                system.truncate(mark);
                sim.stamp_nonlinear(x, system, &coeffs, x_prev);
            };
            let solved = armijo_solver.solve_with_strategy(
                &mut *self,
                x_prev.to_vec(),
                &mut workspace.newton,
                build,
            );
            let ctx = format!("t={t} s, dt={timestep} s");
            solved.map_err(|e| e.with_phase("transient analysis").with_context(ctx))?
        } else {
            // Linear circuit: a single solve of the base system is exact.
            self.solver.solve(&workspace.base)?.to_vec()
        };

        // Update capacitor voltages and inductor currents for next time step
        self.update_capacitor_voltages(&x_current, &coeffs);
        self.update_inductor_currents(&x_current, &coeffs);

        Ok(x_current)
    }
}
