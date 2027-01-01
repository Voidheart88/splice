//! Noise analysis.
//!
//! Runs at the DC operating point (like AC), linearizes the circuit, then
//! computes output and input-referred noise spectral density over frequency.

use std::collections::HashMap;
use std::sync::Arc;

use num::Zero;

use crate::Simulator;
use crate::models::{Unit, Variable};
use crate::sim::SimulatorError;
use crate::sim::commands::{ACMode, NoiseSpec};
use crate::sim::simulation_result::{NoiseResult, Sim};
use crate::solver::{LinearSystem, Solver};
use crate::spot::{ComplexNumeric, NUMERIC_TEN, Numeric};

pub(super) trait NoiseSimulation<SO: Solver> {
    fn run_noise(&mut self, spec: &NoiseSpec) -> Result<Sim, SimulatorError>;
}

impl<SO: Solver> NoiseSimulation<SO> for Simulator<SO> {
    fn run_noise(&mut self, spec: &NoiseSpec) -> Result<Sim, SimulatorError> {
        if self.has_active_thermal() {
            log::warn!(
                "thermal network is active; electro-thermal coupling is ignored for AC/noise analysis"
            );
        }
        log::info!("Run noise analysis");
        let op_result = self
            .find_op()
            .map_err(|e| e.with_phase("noise analysis (dc operating point)"))?;

        let op_voltages = extract_op_voltages(&op_result, &self.vars);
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

        let result = self.sweep_noise(spec, &op_voltages_by_idx, &op_solution_by_idx);
        self.store.clear_ac_modes();
        result.map(Sim::Noise)
    }
}

impl<SO: Solver> Simulator<SO> {
    fn sweep_noise(
        &mut self,
        spec: &NoiseSpec,
        op_voltages: &[Numeric],
        op_solution: &[Numeric],
    ) -> Result<NoiseResult, SimulatorError> {
        let freqs = generate_frequencies(&spec.sweep);
        let out_p = self.node_index(&spec.output_node);
        let out_n = spec.output_ref.as_ref().and_then(|n| self.node_index(n));
        let src_excitation = self
            .source_excitation(&spec.src)
            .ok_or_else(|| noise_source_error(&spec.src))?;

        let t_k = self.settings.temp;
        let mut system = LinearSystem::new(self.vars.len());
        // Assemble AC matrix without source excitations; we inject named source ourselves.
        let mut triplets = Vec::new();
        self.store.ac_constant_triplets(&mut triplets);
        system.stamp_cplx_a_entries(&triplets);
        self.add_ac_rshunt(&mut system);
        let base = system.mark();
        let mut points = Vec::with_capacity(freqs.len());
        let mut noise_sources = Vec::new();

        freqs.into_iter().try_for_each(|freq| {
            self.stamp_ac_reactive(freq, &mut system);
            let rhs_mark = system.mark();

            stamp_excitation(&mut system, &src_excitation, ComplexNumeric::new(1.0, 0.0));
            let gain = self.solve_noise_gain(&system, freq, out_p, out_n)?;
            let gain2 = gain.norm_sqr().max(1e-30);

            self.store.collect_noise_contributions(
                t_k,
                freq,
                op_voltages,
                op_solution,
                &mut noise_sources,
            );
            let onoise = noise_sources.iter().try_fold(0.0, |acc, c| {
                system.truncate(rhs_mark);
                stamp_noise_current(&mut system, c.p, c.n);
                let h = self.solve_noise_transfer(&system, freq, out_p, out_n)?;
                Ok::<Numeric, SimulatorError>(h.norm_sqr().mul_add(c.si, acc))
            })?;

            let inoise = onoise / gain2;
            system.truncate(base);
            points.push((freq, onoise.sqrt(), inoise.sqrt()));
            Ok::<(), SimulatorError>(())
        })?;

        Ok(NoiseResult {
            output_node: spec.output_node.clone(),
            output_ref: spec.output_ref.clone(),
            src: spec.src.clone(),
            points,
        })
    }

    fn solve_noise_gain(
        &mut self,
        system: &LinearSystem,
        freq: Numeric,
        out_p: Option<usize>,
        out_n: Option<usize>,
    ) -> Result<ComplexNumeric, SimulatorError> {
        let solved = self
            .solver
            .solve_cplx(system)
            .map_err(|e| SimulatorError::solver_failure("noise analysis", e));
        let x = solved
            .map_err(|e| e.with_context(format!("frequency={freq} Hz (gain solve)")))?
            .to_vec();
        Ok(output_voltage(&x, out_p, out_n))
    }

    fn solve_noise_transfer(
        &mut self,
        system: &LinearSystem,
        freq: Numeric,
        out_p: Option<usize>,
        out_n: Option<usize>,
    ) -> Result<ComplexNumeric, SimulatorError> {
        let solved = self
            .solver
            .solve_cplx(system)
            .map_err(|e| SimulatorError::solver_failure("noise analysis", e));
        let y = solved
            .map_err(|e| e.with_context(format!("frequency={freq} Hz (noise solve)")))?
            .to_vec();
        Ok(output_voltage(&y, out_p, out_n))
    }

    fn node_index(&self, name: &str) -> Option<usize> {
        let lname = name.to_ascii_lowercase();
        if lname == "0" || lname == "gnd" {
            return None;
        }
        self.vars
            .iter()
            .find(|v| v.unit() == Unit::Volt && v.name().eq_ignore_ascii_case(name))
            .map(Variable::idx)
    }

    fn source_excitation(&self, name: &str) -> Option<SourceExcitation> {
        if let Some(idx) = self
            .store
            .vsources
            .index_of_name(name)
            .or_else(|| self.store.vsources.index_of_name_ignore_case(name))
        {
            let branch = self.store.vsources.branch_index(idx);
            return Some(SourceExcitation::Voltage { branch });
        }
        if let Some(idx) = self
            .store
            .isources
            .index_of_name(name)
            .or_else(|| self.store.isources.index_of_name_ignore_case(name))
        {
            let (p, n) = self.store.isources.node_indices(idx);
            return Some(SourceExcitation::Current { p, n });
        }
        None
    }
}

#[derive(Clone, Copy)]
pub(super) enum SourceExcitation {
    Voltage { branch: usize },
    Current { p: Option<usize>, n: Option<usize> },
}

fn stamp_excitation(system: &mut LinearSystem, src: &SourceExcitation, value: ComplexNumeric) {
    match *src {
        SourceExcitation::Voltage { branch } => system.stamp_cplx_b((branch, value)),
        SourceExcitation::Current { p, n } => {
            if let Some(p) = p {
                system.stamp_cplx_b((p, -value));
            }
            if let Some(n) = n {
                system.stamp_cplx_b((n, value));
            }
        }
    }
}

fn stamp_noise_current(system: &mut LinearSystem, p: Option<usize>, n: Option<usize>) {
    let one = ComplexNumeric::new(1.0, 0.0);
    if let Some(p) = p {
        system.stamp_cplx_b((p, -one));
    }
    if let Some(n) = n {
        system.stamp_cplx_b((n, one));
    }
}

fn output_voltage(x: &[ComplexNumeric], p: Option<usize>, n: Option<usize>) -> ComplexNumeric {
    let vp = p.map_or_else(ComplexNumeric::zero, |i| x[i]);
    let vn = n.map_or_else(ComplexNumeric::zero, |i| x[i]);
    vp - vn
}

fn noise_source_error(src: &std::sync::Arc<str>) -> SimulatorError {
    SimulatorError::CircuitError {
        phase: "noise",
        message: format!("noise input source '{}' not found", src),
    }
}

fn generate_frequencies(sweep: &crate::sim::commands::AcSweep) -> Vec<Numeric> {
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

fn extract_op_voltages(
    op_data: &[(usize, Numeric)],
    variables: &[Variable],
) -> HashMap<Arc<str>, Numeric> {
    op_data
        .iter()
        .filter_map(|&(idx, value)| {
            let var = variables.get(idx)?;
            (var.unit() == Unit::Volt).then(|| (var.name(), value))
        })
        .collect()
}

fn get_node_voltage(op_voltages: &HashMap<Arc<str>, Numeric>, node: Option<Arc<str>>) -> Numeric {
    node.and_then(|n| op_voltages.get(&n).copied())
        .unwrap_or(0.0)
}
