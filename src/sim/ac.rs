//! AC small-signal analysis.
//!
//! Solves the operating point, linearizes every nonlinear device at that
//! bias and sweeps the linear circuit over frequency. The
//! frequency-independent system is assembled once; each sweep point stamps
//! only its reactive entries on top (`mark`/`truncate`).

use std::collections::HashMap;
use std::sync::Arc;

use log::info;
use num::Zero;

use crate::Simulator;
use crate::models::{
    Bjt0Bundle, Bjt1Bundle, DiodeBundle, Element, Jfet0Bundle, Mos0Bundle, Unit, Variable,
};
use crate::sim::SimulatorError;
use crate::sim::SmallSignalParams;
use crate::sim::commands::ACMode;
use crate::sim::simulation_result::Sim;
use crate::solver::{LinearSystem, Solver};
use crate::spot::*;

/// One AC frequency point: frequency and index-keyed complex values.
type AcSweepResult = Vec<(Numeric, Vec<(usize, ComplexNumeric)>)>;

pub(super) trait AcSimulation<SO: Solver> {
    fn run_ac(
        &mut self,
        fstart: &Numeric,
        fend: &Numeric,
        steps: &usize,
        ac_option: &ACMode,
    ) -> Result<Sim, SimulatorError>;
}

impl<SO: Solver> AcSimulation<SO> for Simulator<SO> {
    fn run_ac(
        &mut self,
        fstart: &Numeric,
        fend: &Numeric,
        steps: &usize,
        ac_option: &ACMode,
    ) -> Result<Sim, SimulatorError> {
        info!("Run ac analysis");
        info!("Find operating point");

        // Run DC operating point analysis first
        let op_result = self.find_op()?;

        // Extract operating point voltages
        let op_voltages = extract_op_voltages_from_op_result(&op_result, &self.vars)?;

        // Extract small-signal parameters from nonlinear devices
        let params = extract_small_signal_parameters(self, &op_voltages)?;

        // Linearization mutates the elements (AC mode). Restore the original
        // elements afterwards - even on error - so later analyses in the same
        // run still see the nonlinear devices.
        let original_elements = self.elements.clone();
        let ac_result = self.sweep_ac(&params, *fstart, *fend, *steps, ac_option);
        self.elements = original_elements;
        ac_result.map(Sim::Ac)
    }
}

impl<SO: Solver> Simulator<SO> {
    /// Linearize the circuit and sweep the AC frequencies.
    fn sweep_ac(
        &mut self,
        params: &SmallSignalParams,
        fstart: Numeric,
        fend: Numeric,
        steps: usize,
        ac_option: &ACMode,
    ) -> Result<AcSweepResult, SimulatorError> {
        // Linearize the circuit by replacing nonlinear devices with small-signal models
        linearize_circuit_for_ac(self, params);

        let freqs = generate_frequencies(fstart, fend, steps, ac_option);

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
                let x_new = self.solver.solve_cplx(&system)?.to_vec();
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

/// Extract small-signal parameters from all nonlinear devices at their operating point
fn extract_small_signal_parameters<SO: Solver>(
    simulation: &Simulator<SO>,
    op_voltages: &HashMap<Arc<str>, Numeric>,
) -> Result<SmallSignalParams, SimulatorError> {
    let mut params = SmallSignalParams::new();

    simulation
        .elements
        .iter()
        .enumerate()
        .for_each(|(idx, element)| {
            process_element_for_small_signal(
                element,
                op_voltages,
                &mut params,
                idx,
                simulation.settings.temp,
            )
        });

    Ok(params)
}

/// Process a single element for small-signal parameter extraction
fn process_element_for_small_signal(
    element: &Element,
    op_voltages: &HashMap<Arc<str>, Numeric>,
    params: &mut SmallSignalParams,
    idx: usize,
    temp: Numeric,
) {
    match element {
        Element::Diode(diode) => {
            let Some(v_d) = diode_voltage(diode, op_voltages) else {
                return;
            };
            let (g_d, c_d) = diode.ac_params(v_d, temp);
            params.extend_to_capacity(idx);
            params.diode_g[idx] = g_d;
            params.diode_c[idx] = c_d;
        }

        Element::Bjt0(bjt) => {
            let Some((v_be, v_ce)) = bjt_bias(bjt, op_voltages) else {
                return;
            };
            let ac_params = bjt.ac_params(v_be, v_ce, temp);
            params.extend_to_capacity(idx);
            params.bjt_params[idx] = ac_params;
        }

        Element::Bjt1(bjt) => {
            let Some((v_be, v_bc)) = bjt1_bias(bjt, op_voltages) else {
                return;
            };
            let vt = KB * temp / ELE_CHRG;
            params.extend_to_capacity(idx);
            params.bjt_params[idx] = bjt.ac_params(v_be, v_bc, vt);
        }

        Element::Mos0(mos) => {
            let Some((v_gs, v_ds)) = mos_bias(mos, op_voltages) else {
                return;
            };
            let v_bs = Numeric::zero(); // Assume body connected to source
            let ac_params = mos.ac_params(v_gs, v_ds, v_bs);
            params.extend_to_capacity(idx);
            params.mos_params[idx] = ac_params;
        }

        Element::Jfet0(jfet) => {
            let Some((v_g, v_d, v_s)) = jfet_bias(jfet, op_voltages) else {
                return;
            };
            params.extend_to_capacity(idx);
            params.jfet_params[idx] = jfet.ac_params(v_g, v_d, v_s, temp);
        }

        _ => {} // Linear devices don't need linearization
    }
}

/// Voltage across a diode, or `None` when both terminals are grounded.
fn diode_voltage(diode: &DiodeBundle, op_voltages: &HashMap<Arc<str>, Numeric>) -> Option<Numeric> {
    let anode = diode.anode().map(|v| v.name());
    let cathode = diode.cathode().map(|v| v.name());
    if anode.is_none() && cathode.is_none() {
        return None;
    }
    Some(get_node_voltage(op_voltages, anode) - get_node_voltage(op_voltages, cathode))
}

/// Base-emitter and collector-emitter bias of a BJT, or `None` when grounded.
fn bjt_bias(
    bjt: &Bjt0Bundle,
    op_voltages: &HashMap<Arc<str>, Numeric>,
) -> Option<(Numeric, Numeric)> {
    let base = bjt.base().map(|v| v.name());
    let collector = bjt.collector().map(|v| v.name());
    let emitter = bjt.emitter().map(|v| v.name());
    if base.is_none() && collector.is_none() && emitter.is_none() {
        return None;
    }
    let v_base = get_node_voltage(op_voltages, base);
    let v_collector = get_node_voltage(op_voltages, collector);
    let v_emitter = get_node_voltage(op_voltages, emitter);
    Some((v_base - v_emitter, v_collector - v_emitter))
}

/// Base-emitter and base-collector bias of a BJT1, or `None` when grounded.
fn bjt1_bias(
    bjt: &Bjt1Bundle,
    op_voltages: &HashMap<Arc<str>, Numeric>,
) -> Option<(Numeric, Numeric)> {
    let base = bjt.base().map(|v| v.name());
    let collector = bjt.collector().map(|v| v.name());
    let emitter = bjt.emitter().map(|v| v.name());
    if base.is_none() && collector.is_none() && emitter.is_none() {
        return None;
    }
    let v_base = get_node_voltage(op_voltages, base);
    let v_collector = get_node_voltage(op_voltages, collector);
    let v_emitter = get_node_voltage(op_voltages, emitter);
    Some((v_base - v_emitter, v_base - v_collector))
}

/// Gate-source and drain-source bias of a MOSFET, or `None` when grounded.
fn mos_bias(
    mos: &Mos0Bundle,
    op_voltages: &HashMap<Arc<str>, Numeric>,
) -> Option<(Numeric, Numeric)> {
    let gate = mos.gate().map(|v| v.name());
    let drain = mos.drain().map(|v| v.name());
    let source = mos.source().map(|v| v.name());
    if gate.is_none() && drain.is_none() && source.is_none() {
        return None;
    }
    let v_gate = get_node_voltage(op_voltages, gate);
    let v_drain = get_node_voltage(op_voltages, drain);
    let v_source = get_node_voltage(op_voltages, source);
    Some((v_gate - v_source, v_drain - v_source))
}

/// Gate, drain and source voltages of a JFET, or `None` when all grounded.
fn jfet_bias(
    jfet: &Jfet0Bundle,
    op_voltages: &HashMap<Arc<str>, Numeric>,
) -> Option<(Numeric, Numeric, Numeric)> {
    let gate = jfet.gate.as_ref().map(|v| v.name());
    let drain = jfet.drain.as_ref().map(|v| v.name());
    let source = jfet.source.as_ref().map(|v| v.name());
    if gate.is_none() && drain.is_none() && source.is_none() {
        return None;
    }
    Some((
        get_node_voltage(op_voltages, gate),
        get_node_voltage(op_voltages, drain),
        get_node_voltage(op_voltages, source),
    ))
}

/// Linearize circuit for AC analysis
fn linearize_circuit_for_ac<SO: Solver>(
    simulation: &mut Simulator<SO>,
    params: &SmallSignalParams,
) {
    simulation
        .elements
        .iter_mut()
        .enumerate()
        .for_each(|(idx, element)| linearize_element_for_ac(element, params, idx));
}

/// Linearize a single element for AC analysis
fn linearize_element_for_ac(element: &mut Element, params: &SmallSignalParams, idx: usize) {
    match element {
        Element::Diode(diode) => {
            let g = params.get_diode_g(idx);
            let c = params.get_diode_c(idx);
            diode.set_ac_mode(g, c);
        }

        Element::Bjt0(bjt) => {
            if let Some(p) = params.get_bjt_params(idx) {
                bjt.set_ac_mode(p.clone());
            }
        }

        Element::Bjt1(bjt) => {
            if let Some(p) = params.get_bjt_params(idx) {
                bjt.set_ac_mode(p.clone());
            }
        }

        Element::Mos0(mos) => {
            if let Some(p) = params.get_mos_params(idx) {
                mos.set_ac_mode(p.clone());
            }
        }

        Element::Jfet0(jfet) => {
            if let Some(p) = params.get_jfet_params(idx) {
                jfet.set_ac_mode(p.clone());
            }
        }

        _ => {} // Linear devices unchanged
    }
}

fn generate_frequencies(
    fstart: Numeric,
    fend: Numeric,
    steps: usize,
    ac_option: &ACMode,
) -> Vec<Numeric> {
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
