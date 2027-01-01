//! AC small-signal analysis.
//!
//! Solves the operating point, extracts the small-signal parameters of
//! every nonlinear device from the store, sweeps the linearized circuit over
//! frequency and restores the nonlinear operating mode. The
//! frequency-independent system is assembled once; each sweep point stamps
//! only its reactive entries on top (`mark`/`truncate`).

use std::collections::HashMap;
use std::sync::Arc;

use log::info;
use num::Zero;

use crate::Simulator;
use crate::models::{Unit, Variable};
use crate::sim::SimulatorError;
use crate::sim::commands::{ACMode, AcSweep};
use crate::sim::simulation_result::Sim;
use crate::solver::{LinearSystem, Solver};
use crate::spot::*;

/// One AC frequency point: frequency and index-keyed complex values.
type AcSweepResult = Vec<(Numeric, Vec<(usize, ComplexNumeric)>)>;

pub(super) trait AcSimulation<SO: Solver> {
    fn run_ac(&mut self, sweep: &AcSweep) -> Result<Sim, SimulatorError>;
}

impl<SO: Solver> AcSimulation<SO> for Simulator<SO> {
    fn run_ac(&mut self, sweep: &AcSweep) -> Result<Sim, SimulatorError> {
        if self.has_active_thermal() {
            log::warn!(
                "thermal network is active; electro-thermal coupling is ignored for AC/noise analysis"
            );
        }
        info!("Run ac analysis");
        info!("Find operating point");

        // Run DC operating point analysis first
        let op_result = self
            .find_op()
            .map_err(|e| e.with_phase("ac analysis (dc operating point)"))?;

        // Extract operating point voltages
        let op_voltages = extract_op_voltages_from_op_result(&op_result, &self.vars)?;

        // The store extracts the small-signal parameters straight from the
        // operating point: the node voltages keyed by variable index (the
        // name-keyed map resolves once per variable), the raw solution for
        // the switches' control branch currents.
        let op_voltages_by_idx: Vec<Numeric> = self
            .vars
            .iter()
            .map(|var| get_node_voltage(&op_voltages, Some(var.name())))
            .collect();
        let mut op_solution_by_idx = vec![Numeric::zero(); self.vars.len()];
        op_result
            .iter()
            .rev()
            .for_each(|&(idx, value)| op_solution_by_idx[idx] = value);
        self.store
            .extract_ac_modes(&op_voltages_by_idx, &op_solution_by_idx, self.settings.temp);

        // The AC pass leaves the store linearized; restore the nonlinear
        // operating mode afterwards - even on error - so later analyses in
        // the same run still see the nonlinear devices.
        let ac_result = self.sweep_ac(sweep);
        self.store.clear_ac_modes();
        ac_result.map(Sim::Ac)
    }
}

impl<SO: Solver> Simulator<SO> {
    /// Sweep the linearized circuit over the AC frequencies.
    fn sweep_ac(&mut self, sweep: &AcSweep) -> Result<AcSweepResult, SimulatorError> {
        let freqs = generate_frequencies(sweep);

        info!("Run AC analysis on linearized circuit");

        // Reuse one linear system across all frequency points: the
        // frequency-independent base is assembled once, only the reactive
        // entries are stamped per point.
        let mut system = LinearSystem::new(self.vars.len());
        self.assemble_ac_into(&mut system);
        let base = system.mark();
        freqs
            .into_iter()
            .map(|freq| {
                self.stamp_ac_reactive(freq, &mut system);
                let solved = self.solver.solve_cplx(&system);
                let solved = solved.map_err(|e| SimulatorError::solver_failure("ac analysis", e));
                let ctx = format!("frequency={freq} Hz");
                let x_new = solved.map_err(|e| e.with_context(ctx))?.to_vec();
                system.truncate(base);
                Ok((freq, Self::add_complex_var_name(x_new)))
            })
            .collect()
    }
}

/// Extract operating point voltages from OP result
fn extract_op_voltages_from_op_result(
    op_data: &[(usize, Numeric)],
    variables: &[Variable],
) -> Result<HashMap<Arc<str>, Numeric>, SimulatorError> {
    Ok(op_data
        .iter()
        .filter_map(|&(idx, value)| {
            let var = variables.get(idx)?;
            (var.unit() == Unit::Volt).then(|| (var.name(), value))
        })
        .collect())
}

/// Get voltage for a node, treating None as ground (0V)
fn get_node_voltage(op_voltages: &HashMap<Arc<str>, Numeric>, node: Option<Arc<str>>) -> Numeric {
    node.and_then(|n| op_voltages.get(&n).copied())
        .unwrap_or(0.0)
}

fn generate_frequencies(sweep: &AcSweep) -> Vec<Numeric> {
    let (fstart, fend, steps, ac_option) = (sweep.fstart, sweep.fend, sweep.steps, &sweep.mode);
    match ac_option {
        ACMode::Lin => {
            let step_size = (fend - fstart) / (steps as Numeric);
            (0..=steps)
                .map(|i| (i as Numeric).mul_add(step_size, fstart))
                .collect()
        }
        ACMode::Dec => {
            let log_fstart = fstart.log10();
            let log_fend = fend.log10();
            let step_size = (log_fend - log_fstart) / (steps as Numeric);
            (0..=steps)
                .map(|i| NUMERIC_TEN.powf((i as Numeric).mul_add(step_size, log_fstart)))
                .collect()
        }
        ACMode::Oct => {
            let oct_fstart = fstart.log2();
            let oct_fend = fend.log2();
            let step_size = (oct_fend - oct_fstart) / (steps as Numeric);
            (0..=steps)
                .map(|i| (i as Numeric).mul_add(step_size, oct_fstart).exp2())
                .collect()
        }
    }
}

#[cfg(test)]
mod tests;
