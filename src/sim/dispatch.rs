use crate::solver::Solver;

use super::ac::AcSimulation;
use super::dc::DcSimulation;
use super::noise::NoiseSimulation;
use super::op::OpSimulation;
use super::tran::TranSimulation;
use super::{Sim, SimulationCommand, Simulator, SimulatorError};

impl<SO: Solver> Simulator<SO> {
    pub(super) fn execute_command(
        &mut self,
        comm: &SimulationCommand,
    ) -> Result<Sim, SimulatorError> {
        self.validate_initial_conditions()?;
        self.apply_initial_conditions_to_store();
        let res = match comm {
            SimulationCommand::Op => self.run_op()?,
            SimulationCommand::Tran(tstep, tstop, uic) => self.run_tran(tstep, tstop, *uic)?,
            SimulationCommand::Ac(sweep) => self.run_ac(sweep)?,
            SimulationCommand::Dc(vs, vstart, vstop, vstep, optional) => {
                self.run_dc(vs, vstart, vstop, vstep, optional)?
            }
            SimulationCommand::Noise(spec) => self.run_noise(spec)?,
        };
        Ok(res)
    }
}
