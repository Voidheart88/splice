//! Transient analysis.
//!
//! Steps the circuit through time with the selected integration method
//! (Backward Euler, Trapezoidal, BDF): the constant stamps form a base
//! assembled once per run, each timestep appends its time-variant companion
//! stamps and solves the Newton loop for the new time point.

use log::info;
use std::iter::successors;

use crate::Simulator;
use crate::sim::SimulatorError;
use crate::sim::integration::CompanionCoeffs;
use crate::sim::newton_armijo::{ArmijoParameters, NewtonArmijo, NewtonWorkspace};
use crate::sim::simulation_result::Sim;
use crate::solver::system::SystemMark;
use crate::solver::{LinearSystem, Solver};
use crate::spot::*;
use num::Zero;

/// Result of advancing the transient solver by one time step:
/// the new solution vector plus the recorded history.
type TranStepResult = (Vec<Numeric>, Vec<(Numeric, Vec<(usize, Numeric)>)>);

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
    fn run_tran(&mut self, tstep: &Numeric, tstop: &Numeric) -> Result<Sim, SimulatorError>;
}

impl<SO: Solver> TranSimulation<SO> for Simulator<SO> {
    fn run_tran(&mut self, tstep: &Numeric, tstop: &Numeric) -> Result<Sim, SimulatorError> {
        info!("Run transient analysis");

        // Get initial operating point
        let x_op: Vec<Numeric> = self.find_op()?.iter().map(|op| op.1).collect();

        // Use adaptive timestep if the provided tstep is very small (indication for adaptive mode)
        let use_adaptive = *tstep <= ADAPTIVE_INITIAL_TIMESTEP;
        let initial_timestep = if use_adaptive {
            ADAPTIVE_INITIAL_TIMESTEP
        } else {
            *tstep
        };

        // Initialize capacitor voltages and inductor currents from the OP solution.
        // This preserves DC operating-point initial conditions (ngspice default behavior).
        let init_coeffs = CompanionCoeffs::for_method(&self.settings.integration, initial_timestep);
        self.update_capacitor_voltages(&x_op, &CompanionCoeffs::dc());
        self.update_inductor_currents(&x_op, &init_coeffs);

        // Store the initial condition (t=0)
        let initial_result = (Numeric::zero(), Self::add_var_name(x_op.clone()));

        // Process each time point using try_fold for error handling.
        // Start at the first timestep (t=0 is already stored as the OP initial condition).
        let tstop_val = *tstop;
        let mut workspace = TranWorkspace::new(self.vars.len());
        // The constant part of the system never changes: assemble it once and
        // append only time-variant stamps per timestep.
        self.assemble_constant_into(&mut workspace.base);
        workspace.constant_mark = workspace.base.mark();
        let final_state = successors(Some(initial_timestep), |&t| {
            let next = t + initial_timestep;
            if next <= tstop_val { Some(next) } else { None }
        })
        .try_fold((x_op, vec![initial_result]), |(x_prev, results), t| {
            self.tran_step(
                x_prev,
                results,
                t,
                use_adaptive,
                initial_timestep,
                &mut workspace,
            )
        })?;

        let tran_results = final_state.1;

        Ok(Sim::Tran(tran_results))
    }
}

impl<SO: Solver> Simulator<SO> {
    /// Advance the transient simulation by one timestep.
    fn tran_step(
        &mut self,
        x_prev: Vec<Numeric>,
        mut results: Vec<(Numeric, Vec<(usize, Numeric)>)>,
        t: Numeric,
        use_adaptive: bool,
        initial_timestep: Numeric,
        workspace: &mut TranWorkspace,
    ) -> Result<TranStepResult, SimulatorError> {
        // Get integration method once per timestep
        let integration_method = self.settings.integration.clone();
        // Determine current timestep (adaptive or fixed)
        let current_timestep = self.timestep_for(&x_prev, use_adaptive, initial_timestep);
        // Precompute companion-model coefficients once per timestep
        let coeffs = CompanionCoeffs::for_method(&integration_method, current_timestep);

        // Base system for this timestep: reuse the constant stamps and append
        // the time-variant ones.
        workspace.base.truncate(workspace.constant_mark);
        self.stamp_time_variant(&coeffs, &t, &mut workspace.base);
        let mark = workspace.base.mark();

        let x_current = if self.has_nonlinear_elements() {
            // Newton-Raphson iteration within each time step with Armijo backtracking
            let armijo_solver = NewtonArmijo::with_parameters(ArmijoParameters::default());
            let base = &workspace.base;
            let build = |sim: &Self, x: &[Numeric], system: &mut LinearSystem| {
                system.copy_from(base);
                system.truncate(mark);
                sim.stamp_nonlinear(x, system);
            };
            armijo_solver.solve_with_strategy(&mut *self, x_prev, &mut workspace.newton, build)?
        } else {
            // Linear circuit: a single solve of the base system is exact.
            self.solver.solve(&workspace.base)?.to_vec()
        };

        // Store results
        results.push((t, Self::add_var_name(x_current.clone())));

        // Update capacitor voltages and inductor currents for next time step
        self.update_capacitor_voltages(&x_current, &coeffs);
        self.update_inductor_currents(&x_current, &coeffs);

        Ok((x_current, results))
    }

    /// Pick the current timestep, honouring adaptive mode.
    fn timestep_for(&self, x_prev: &[Numeric], use_adaptive: bool, initial: Numeric) -> Numeric {
        if use_adaptive {
            self.adjust_timestep(x_prev, x_prev, initial)
        } else {
            initial
        }
    }
}
