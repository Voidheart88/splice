use log::info;
use std::iter::successors;

use crate::Simulator;
use crate::models::{Element, Variable};
use crate::sim::SimulatorError;
use crate::sim::newton_armijo::{ArmijoParameters, NewtonArmijo};
use crate::sim::options::IntegrationMethodEnum;
use crate::sim::simulation_result::Sim;
use crate::solver::Solver;
use crate::spot::*;
use num::Zero;

/// Result of advancing the transient solver by one time step:
/// the new solution vector plus the recorded history.
type TranStepResult = (Vec<Numeric>, Vec<(Numeric, Vec<(Variable, Numeric)>)>);

pub(super) trait TranSimulation<SO: Solver> {
    fn run_tran(&mut self, tstep: &Numeric, tstop: &Numeric) -> Result<Sim, SimulatorError>;
}

impl<SO: Solver> TranSimulation<SO> for Simulator<SO> {
    fn run_tran(&mut self, tstep: &Numeric, tstop: &Numeric) -> Result<Sim, SimulatorError> {
        info!("Run transient analysis");

        // Get initial operating point
        let x_op: Vec<Numeric> = self.find_op()?.iter().map(|op| op.1).collect();

        // Initialize capacitor voltages and inductor currents for transient analysis
        self.elements.iter_mut().for_each(|element| match element {
            Element::Capacitor(cap) => cap.update_previous_voltage(Numeric::zero()),
            Element::Inductor(ind) => {
                ind.update_previous_current(Numeric::zero());
                ind.set_previous_voltage(Numeric::zero());
            }
            _ => {}
        });

        // Use adaptive timestep if the provided tstep is very small (indication for adaptive mode)
        let use_adaptive = *tstep <= ADAPTIVE_INITIAL_TIMESTEP;
        let initial_timestep = if use_adaptive {
            ADAPTIVE_INITIAL_TIMESTEP
        } else {
            *tstep
        };

        // Store the initial condition (t=0)
        let initial_result = (Numeric::zero(), self.add_var_name(x_op.clone()));

        // Process each time point using try_fold for error handling
        let tstop_val = *tstop;
        let final_state = successors(Some(Numeric::zero()), |&t| {
            let next = t + initial_timestep;
            if next <= tstop_val { Some(next) } else { None }
        })
        .try_fold((x_op, vec![initial_result]), |(x_prev, results), t| {
            self.tran_step(x_prev, results, t, use_adaptive, initial_timestep)
        })?;

        let tran_results = final_state.1;

        Ok(Sim::Tran(tran_results))
    }
}

impl<SO: Solver> Simulator<SO> {
    /// Advance the transient simulation by one timestep.
    #[allow(clippy::too_many_arguments)]
    fn tran_step(
        &mut self,
        x_prev: Vec<Numeric>,
        mut results: Vec<(Numeric, Vec<(Variable, Numeric)>)>,
        t: Numeric,
        use_adaptive: bool,
        initial_timestep: Numeric,
    ) -> Result<TranStepResult, SimulatorError> {
        // Get integration method once per timestep
        let integration_method = self.get_integration_method();
        // Determine current timestep (adaptive or fixed)
        let current_timestep = self.timestep_for(&x_prev, use_adaptive, initial_timestep);

        // Newton-Raphson iteration within each time step with Armijo backtracking
        let armijo_solver = NewtonArmijo::with_parameters(ArmijoParameters::default());
        let x_current =
            armijo_solver.solve_with_strategy(&mut *self, x_prev, VECTOL, |sim, x| {
                // Reset solver and build matrices
                sim.solver.reset();
                sim.build_constant_a_mat();
                sim.build_constant_b_vec();
                Self::build_time_variant_a(sim, &integration_method, &current_timestep);
                Self::build_time_variant_b(sim, &integration_method, &t, &current_timestep);
                // Build nonlinear matrices at current x
                sim.build_nonlinear_a_mat(x);
                sim.build_nonlinear_b_vec(x);
            })?;

        // Store results
        results.push((t, self.add_var_name(x_current.clone())));

        // Update capacitor voltages and inductor currents for next time step
        self.update_capacitor_voltages(&x_current);
        self.update_inductor_currents(&x_current, &current_timestep);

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

    /// Build the time-variant A matrix for the chosen integration method.
    fn build_time_variant_a(sim: &mut Self, method: &IntegrationMethodEnum, dt: &Numeric) {
        match method {
            IntegrationMethodEnum::Trapezoidal => sim.build_time_variant_a_mat_trapezoidal(dt),
            IntegrationMethodEnum::BackwardEuler
            | IntegrationMethodEnum::ForwardEuler
            | IntegrationMethodEnum::GearBdf { order: _ } => sim.build_time_variant_a_mat(dt),
        }
    }

    /// Build the time-variant B vector for the chosen integration method.
    fn build_time_variant_b(
        sim: &mut Self,
        method: &IntegrationMethodEnum,
        t: &Numeric,
        dt: &Numeric,
    ) {
        match method {
            IntegrationMethodEnum::Trapezoidal => {
                sim.build_time_variant_b_vec_trapezoidal(t, dt);
            }
            IntegrationMethodEnum::BackwardEuler | IntegrationMethodEnum::ForwardEuler => {
                sim.build_time_variant_b_vec(t, dt);
            }
            IntegrationMethodEnum::GearBdf { order: _ } => {
                sim.build_time_variant_b_vec_bdf(t, dt);
            }
        }
    }
}
