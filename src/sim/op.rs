use log::info;

use crate::Simulator;
use crate::sim::SimulatorError;
use crate::sim::newton_armijo::{ArmijoParameters, NewtonArmijo};
use crate::sim::simulation_result::Sim;
use crate::solver::Solver;
use crate::spot::*;

pub(super) trait OpSimulation<SO: Solver> {
    fn run_op(&mut self) -> Result<Sim, SimulatorError>;
}

impl<SO: Solver> OpSimulation<SO> for Simulator<SO> {
    fn run_op(&mut self) -> Result<Sim, SimulatorError> {
        info!("Run operating point analysis");

        if !self.has_nonlinear_elements() {
            self.build_constant_a_mat();
            self.build_constant_b_vec();
            let x_vec = self.solver.solve()?.clone();
            let res = self.add_var_name(x_vec);
            return Ok(Sim::Op(res));
        }

        // Use Newton-Raphson with Armijo step size control for global convergence
        let armijo_solver = NewtonArmijo::with_parameters(ArmijoParameters::default());
        let x = self.generate_initial_guess();
        let solve_result = armijo_solver.solve(&mut *self, x, VECTOL);

        // Profiling: report Newton-Raphson statistics when requested
        if std::env::var("SPLICE_PROFILE_NEWTON").is_ok() {
            crate::sim::newton_profiling::get_profile().print_report("OP Analysis (run_op)");
        }

        let x_current = solve_result?;

        let res = self.add_var_name(x_current);
        Ok(Sim::Op(res))
    }
}
