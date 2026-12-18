//! Operating-point analysis.
//!
//! Runs the Newton solve once and wraps the solution as [`Sim::Op`].

use log::info;

use crate::Simulator;
use crate::sim::SimulatorError;
use crate::sim::simulation_result::Sim;
use crate::solver::Solver;

pub(super) trait OpSimulation<SO: Solver> {
    fn run_op(&mut self) -> Result<Sim, SimulatorError>;
}

impl<SO: Solver> OpSimulation<SO> for Simulator<SO> {
    fn run_op(&mut self) -> Result<Sim, SimulatorError> {
        info!("Run operating point analysis");

        let res = self.find_op()?;
        Ok(Sim::Op(res))
    }
}
