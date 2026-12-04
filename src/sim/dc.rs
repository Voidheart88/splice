use std::sync::Arc;

use crate::Simulator;
use crate::models::Element;
use crate::sim::SimulatorError;
use crate::sim::get_vsource_value;
use crate::sim::is_vsource_with_name;
use crate::sim::simulation_result::Sim;
use crate::solver::Solver;
use crate::spot::*;

pub(super) trait DcSimulation<SO: Solver> {
    fn run_dc(
        &mut self,
        srcnam: &Arc<str>,
        vstart: &Numeric,
        vstop: &Numeric,
        vstep: &Numeric,
        _optional: &Option<(Arc<str>, Numeric, Numeric, Numeric)>,
    ) -> Result<Sim, SimulatorError>;
}

impl<SO: Solver> DcSimulation<SO> for Simulator<SO> {
    fn run_dc(
        &mut self,
        srcnam: &Arc<str>,
        vstart: &Numeric,
        vstop: &Numeric,
        vstep: &Numeric,
        _optional: &Option<(Arc<str>, Numeric, Numeric, Numeric)>,
    ) -> Result<Sim, SimulatorError> {
        let vsource1_idx = self
            .elements
            .iter()
            .enumerate()
            .find(|&(_, element)| is_vsource_with_name(element, srcnam))
            .map(|(index, _)| index)
            .ok_or_else(|| SimulatorError::VoltageSourceNotFound(srcnam.to_string()))?;

        let voltage_0 = self
            .elements
            .get_mut(vsource1_idx)
            .and_then(get_vsource_value)
            .expect("Element should be a VSource");

        // Generate sweep values using iterator chain
        let steps = ((*vstop - *vstart) / *vstep).floor() as usize;
        let sweep_values = (0..=steps).map(|i| (i as Numeric).mul_add(*vstep, *vstart));

        // Perform DC sweep: set voltage and solve operating point for each value
        let dc_results: Vec<_> = sweep_values
            .map(|voltage| {
                if let Element::VSource(source) = &mut self.elements[vsource1_idx] {
                    source.set_voltage(voltage);
                }
                self.find_op()
            })
            .collect::<Result<_, _>>()?;

        // Reset source voltage after sweep
        if let Element::VSource(source) = &mut self.elements[vsource1_idx] {
            source.set_voltage(voltage_0);
        }

        Ok(Sim::Dc(dc_results))
    }
}
