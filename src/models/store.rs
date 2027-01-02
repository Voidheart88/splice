//! The per-family structure-of-arrays device store.
//!
//! Goal plan: `docs/notes/aos-soa-goal-plan-2026-12-27.md`. The store is the
//! evaluation-oriented representation of the circuit: per device family, one
//! contiguous array of 32-bit node references, the packed
//! evaluation-relevant parameters, and the cold metadata (element names) in
//! separate vectors. Phase 1 grows it family by family behind the
//! `Vec<Element>` adapter; Phase 2 makes it the interchange format.
//!
//! Adapter-era invariant: a family enters the store only when its element
//! data is immutable after simulation setup (the store is built once in
//! `Simulator::try_from` and never synced). Resistors qualify - nothing
//! mutates them after setup; the DC sweep touches voltage sources and the
//! AC pass touches reactive bundles.

use std::collections::HashMap;
use std::num::NonZeroU32;
use std::sync::Arc;

use crate::frontends::spice::ModelParams;
use crate::models::Element;
use crate::models::bjt::BJTACParams;
use crate::models::bjt::Bjt0Options;
use crate::models::bjt::Bjt1Options;
use crate::models::bjt::bjt0::bjt0_resolve_model;
use crate::models::bjt::bjt0::nonlinear::nonlinear_stamps_for as bjt0_stamps;
use crate::models::bjt::bjt0::reactive::bjt0_ac_params;
use crate::models::bjt::bjt0::reactive::bjt0_ac_reactive_triplets;
use crate::models::bjt::bjt1::bjt1_resolve_model;
use crate::models::bjt::bjt1::nonlinear::ac_operating_point;
use crate::models::bjt::bjt1::nonlinear::nonlinear_stamps_for as bjt1_stamps;
use crate::models::bjt::bjt1::reactive::Bjt1AcMode;
use crate::models::bjt::bjt1::reactive::bjt1_ac_condensed_triplets;
use crate::models::bjt::bjt1::reactive::bjt1_ac_params;
use crate::models::bjt::bjt1::reactive::bjt1_ac_reactive_triplets;
use crate::models::bjt::bjt1::reactive::reactive_free as bjt1_reactive_free;
use crate::models::bjt::hybrid_pi_triples;
use crate::models::capacitor::reactive::capacitor_ac_triples;
use crate::models::capacitor::reactive::capacitor_pairs;
use crate::models::capacitor::reactive::capacitor_triples;
use crate::models::controlled_sources::cccs::constant::cccs_triples;
use crate::models::controlled_sources::ccvs::constant::ccvs_triples;
use crate::models::controlled_sources::vccs::constant::vccs_triples;
use crate::models::controlled_sources::vcvrs::constant::vcvs_triples;
use crate::models::coupled_inductors::reactive::coupled_ac_triples;
use crate::models::coupled_inductors::reactive::coupled_history_currents;
use crate::models::coupled_inductors::reactive::coupled_history_pairs;
use crate::models::coupled_inductors::reactive::coupled_stamp_entries;
use crate::models::diode::DiodeACParams;
use crate::models::diode::DiodeOptions;
use crate::models::diode::diode_apply_temperature;
use crate::models::diode::diode_resolve_model;
use crate::models::diode::nonlinear::nonlinear_stamps_for as diode_nonlinear_stamps;
use crate::models::diode::{diode_ac_admittance_triplets, diode_ac_params};
use crate::models::gain::constant::gain_triples;
use crate::models::inductor::reactive::inductor_ac_triples;
use crate::models::inductor::reactive::inductor_pairs;
use crate::models::inductor::reactive::inductor_triples;
use crate::models::integrator::reactive::integrator_ac_triples;
use crate::models::integrator::reactive::integrator_triples;
use crate::models::isource_pulse::reactive::pulse_current_value;
use crate::models::isource_sine::constant::isource_sin_ac_pairs;
use crate::models::isource_sine::reactive::sine_current_value;
use crate::models::isource_step::reactive::step_current_value;
use crate::models::jfet::ChannelType;
use crate::models::jfet::JfetOptions;
use crate::models::jfet::jfet_resolve_model;
use crate::models::jfet::jfet0::JFETACParams;
use crate::models::jfet::jfet0::nonlinear::jfet0_ac_params;
use crate::models::jfet::jfet0::nonlinear::nonlinear_stamps_for as jfet_stamps;
use crate::models::jfet::jfet0::reactive::jfet0_ac_reactive_triplets;
use crate::models::jfet::jfet0::reactive::jfet0_ac_triples;
use crate::models::jfet::jfet0::reactive::reactive_free as jfet0_reactive_free;
#[cfg(test)]
use crate::models::model_kind::ModelKind;
use crate::models::mosfet::MOSFETACParams;
use crate::models::mosfet::mos0::Mos0Options;
use crate::models::mosfet::mos0::mos0_resolve_model;
use crate::models::mosfet::mos0::nonlinear::nonlinear_stamps_for as mos_stamps;
use crate::models::mosfet::mos0::nonlinear::reactive_free as mos0_reactive_free;
use crate::models::mosfet::mos0::reactive::mos0_ac_params;
use crate::models::mosfet::mos0::reactive::mos0_ac_reactive_triplets;
use crate::models::mosfet::mos0::reactive::mos0_ac_triples;
use crate::models::mutual_inductance;
use crate::models::resolve_coupled_inductor;
use crate::models::summer::constant::summer_triples;
use crate::models::switch::SwitchOptions;
use crate::models::switch::csw_resolve_model;
use crate::models::switch::nonlinear::conductance as switch_conductance;
use crate::models::switch::nonlinear::conductance_triples as switch_conductance_triples;
use crate::models::switch::nonlinear::csw_nonlinear_stamps_for as csw_stamps;
use crate::models::switch::nonlinear::sw_nonlinear_stamps_for as sw_stamps;
use crate::models::switch::sw_resolve_model;
use crate::models::terminal_utils::isource_pairs;
use crate::models::terminal_utils::vsource_branch_triples;
use crate::models::vsource::constant::vsource_triples;
use crate::models::vsource::constant::vsource_value_pair;
use crate::models::vsource_pulse::reactive::pulse_value;
use crate::models::vsource_sine::reactive::sine_value;
use crate::models::vsource_step::reactive::step_value;
use crate::sim::integration::{COMPANION_MAX_ORDER, CompanionCoeffs};
use crate::spot::{ComplexNumeric, DIO_GUESS, ELE_CHRG, KB, Numeric};
use num::One;
use num::Zero;
use num::traits::FloatConst;

/// A node reference in the store: [`None`] is ground (node "0"), `Some(n)`
/// addresses the variable table at index `n.get() - 1`. 4 bytes (decision
/// D2 of the goal plan).
pub type NodeRef = Option<NonZeroU32>;

/// The store reference payload for a variable-table index.
const fn node_ref(idx: usize) -> NonZeroU32 {
    NonZeroU32::new(idx as u32 + 1).expect("variable index fits a 32-bit store reference")
}

/// The variable-table index of a store node reference (`None` = ground).
const fn node_index(node: NodeRef) -> Option<usize> {
    match node {
        None => None,
        Some(n) => Some(n.get() as usize - 1),
    }
}

/// Variable index of an always-present branch reference. Voltage-source and
/// controlled-source branches always resolve to a branch variable, so the
/// pattern code can unwrap instead of carrying an `Option`.
const fn branch_index(branch: NodeRef) -> usize {
    node_index(branch).expect("branch variable is always present")
}

/// Family tag recorded per pushed element so stamp patterns can be emitted in
/// deck order (slice 3b). The solver's elimination order depends on the
/// pattern's entry order, and deck order is what the AoS `get_stamp_indices`
/// walk produced - the store reproduces it so the handoff keeps pivot
/// behaviour byte-identical. Current-source families stamp only the right-hand
/// side and never appear here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PatternFamily {
    Resistor,
    ThermalResistor,
    Diode,
    Capacitor,
    Inductor,
    Jfet,
    Mos,
    Bjt0,
    Bjt1,
    Sw,
    Csw,
    VSource,
    VSourceSin,
    VSourceStep,
    VSourcePulse,
    VSourcePwl,
    Vccs,
    Cccs,
    Vcvs,
    Ccvs,
    Gain,
    Summer,
    Integrator,
    Coupled,
}

/// Resolves a controlling voltage source name to its branch variable index.
fn control_branch_index(
    source: Option<&Arc<str>>,
    branch_indices: &HashMap<Arc<str>, usize>,
) -> Option<usize> {
    let branch_name = format!("{}#branch", source?);
    branch_indices.get(branch_name.as_str()).copied()
}

/// Shared resolution context for one coupled-inductor setup pass.
struct CoupledSetup<'a> {
    inductor_map: &'a InductorRefMap,
    errors: Vec<String>,
    owned: Vec<Arc<str>>,
}

impl CoupledSetup<'_> {
    /// Resolves one K entry in place, recording the names of its owned inductors.
    fn resolve_one(
        &mut self,
        name: &Arc<str>,
        inductor1: &Arc<str>,
        inductor2: &Arc<str>,
        coupling_factor: Numeric,
        nodes: &mut [NodeRef; 4],
        inductances: &mut [Numeric; 3],
    ) {
        let Some((resolved_nodes, [l1, l2])) = resolve_coupled_inductor(
            name,
            inductor1,
            inductor2,
            coupling_factor,
            self.inductor_map,
            &mut self.errors,
        ) else {
            return;
        };
        *nodes = resolved_nodes;
        *inductances = [l1, l2, mutual_inductance(coupling_factor, l1, l2)];
        self.owned.push(inductor1.clone());
        self.owned.push(inductor2.clone());
    }
}

/// Resolves every K entry against the store's inductor map.
fn resolve_coupled_against(
    names: &[Arc<str>],
    inductor1s: &[Arc<str>],
    inductor2s: &[Arc<str>],
    coupling_factors: &[Numeric],
    nodes: &mut [[NodeRef; 4]],
    inductances: &mut [[Numeric; 3]],
    inductor_map: &InductorRefMap,
) -> (Vec<String>, Vec<Arc<str>>) {
    let mut setup = CoupledSetup {
        inductor_map,
        errors: Vec::new(),
        owned: Vec::new(),
    };
    names
        .iter()
        .zip(inductor1s)
        .zip(inductor2s)
        .zip(coupling_factors)
        .zip(nodes)
        .zip(inductances)
        .for_each(
            |(((((name, inductor1), inductor2), &k), nodes), inductances)| {
                setup.resolve_one(name, inductor1, inductor2, k, nodes, inductances);
            },
        );
    (setup.errors, setup.owned)
}

/// The resistor family: `(node0, node1)`, resistance and name per device,
/// in deck order. Purely linear - the stamps never depend on the solution,
/// the frequency or the timestep.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ResistorFamily {
    /// `(node0, node1)` per resistor.
    pub(crate) nodes: Vec<[NodeRef; 2]>,
    /// Resistance in ohms per resistor.
    pub(crate) values: Vec<Numeric>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
}

/// Thermal-coupled resistor: electrical R(Tj) + dissipated power injected into thermal node.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThermalResistorFamily {
    pub(crate) nodes: Vec<[NodeRef; 2]>,
    pub(crate) thermal: Vec<NodeRef>,
    pub(crate) r0: Vec<Numeric>,
    pub(crate) tc1: Vec<Numeric>,
    pub(crate) tc2: Vec<Numeric>,
    pub(crate) names: Vec<Arc<str>>,
}

impl ThermalResistorFamily {
    fn push(&mut self, element: &crate::models::ResistorBundle) {
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.thermal.push(element.thermal_node_idx().map(node_ref));
        self.r0.push(element.value());
        self.tc1.push(element.tc1());
        self.tc2.push(element.tc2());
        self.names.push(element.name());
    }

    pub(crate) fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        tnom: Numeric,
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes.iter().enumerate().for_each(|(i, &nodes)| {
            self.stamp_one(i, nodes, x_vec, tnom, triplets, pairs);
        });
    }

    fn stamp_one(
        &self,
        i: usize,
        nodes: [NodeRef; 2],
        x_vec: &[Numeric],
        tnom: Numeric,
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        let n0 = nodes[0].map(|n| n.get() as usize - 1);
        let n1 = nodes[1].map(|n| n.get() as usize - 1);
        let tj_idx = self.thermal[i].map(|n| n.get() as usize - 1);
        let r0 = self.r0[i];
        let tc1 = self.tc1[i];
        let tc2 = self.tc2[i];
        let v0 = n0.map_or(0.0, |idx| x_vec[idx]);
        let v1 = n1.map_or(0.0, |idx| x_vec[idx]);
        let v = v0 - v1;
        let tj_raw = tj_idx.map_or(tnom, |idx| x_vec[idx]);
        let tj = tj_raw.clamp(1.0, 1.0e9);
        let dt = tj - tnom;
        let factor_raw = tc2.mul_add(dt * dt, tc1.mul_add(dt, 1.0));
        let factor = factor_raw.max(1e-3);
        let r = (r0 * factor).max(1e-9);
        let g = 1.0 / r;
        stamp_two_node_conductance(n0, n1, g, triplets);
        let Some(tidx) = tj_idx else {
            return;
        };
        let p = v * v * g;
        let drdt = r0 * (2.0 * tc2).mul_add(dt, tc1);
        let dpdt = -(v * v) / (r * r) * drdt;
        let dpdv = 2.0 * v * g;
        pairs.push((tidx, dpdt.mul_add(-tj, dpdv.mul_add(-v, p))));
        triplets.push((tidx, tidx, -dpdt));
        n0.inspect(|&a| triplets.push((tidx, a, -dpdv)));
        n1.inspect(|&b| triplets.push((tidx, b, dpdv)));
        let didt = -v / (r * r) * drdt;
        if let Some(a) = n0 {
            triplets.push((a, tidx, didt));
            pairs.push((a, didt * tj));
        }
        if let Some(b) = n1 {
            triplets.push((b, tidx, -didt));
            pairs.push((b, -didt * tj));
        }
    }
}

fn stamp_two_node_conductance(
    n0: Option<usize>,
    n1: Option<usize>,
    g: Numeric,
    triplets: &mut Vec<(usize, usize, Numeric)>,
) {
    match (n0, n1) {
        (Some(a), Some(b)) => {
            triplets.push((a, a, g));
            triplets.push((b, b, g));
            triplets.push((a, b, -g));
            triplets.push((b, a, -g));
        }
        (Some(a), None) | (None, Some(a)) => triplets.push((a, a, g)),
        (None, None) => {}
    }
}
impl ResistorFamily {
    /// Appends one resistor from its bundle.
    fn push(&mut self, element: &crate::models::ResistorBundle) {
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.values.push(element.value());
        self.names.push(element.name());
    }

    /// Appends the constant MNA stamps of every resistor to `out`:
    /// the 4-entry conductance stamp between two nodes, the single diagonal
    /// for a grounded connection, nothing for a fully grounded device.
    ///
    /// The (row, col) pairs are recomputed from the 4-byte node references
    /// per call - cheap arithmetic; the pattern precomputation is a later
    /// phase.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.nodes
            .iter()
            .zip(&self.values)
            .for_each(|(&nodes, &value)| Self::constant_triplets_one(out, nodes, value));
    }

    /// The constant MNA stamps of one resistor.
    fn constant_triplets_one(
        out: &mut Vec<(usize, usize, Numeric)>,
        nodes: [NodeRef; 2],
        value: Numeric,
    ) {
        let conductance = 1.0 / value;
        let a = nodes[0].map(|node| node.get() as usize - 1);
        let c = nodes[1].map(|node| node.get() as usize - 1);
        match (a, c) {
            (Some(a), Some(c)) => {
                out.push((a, a, conductance));
                out.push((c, c, conductance));
                out.push((a, c, -conductance));
                out.push((c, a, -conductance));
            }
            (Some(idx), None) | (None, Some(idx)) => {
                out.push((idx, idx, conductance));
            }
            (None, None) => {}
        }
    }
}

/// The diode family: `(anode, cathode)`, the packed post-setup model
/// parameters, the name and the small-signal AC mode per device, in deck
/// order. Serves the Newton hot path (OP/DC/TRAN nonlinear stamps) and the
/// AC pass (`ac_mode` holds the operating-point small-signal parameters the
/// AC sweep freezes; `None` = not linearized).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DiodeFamily {
    /// `(anode, cathode)` per diode.
    pub(crate) nodes: Vec<[NodeRef; 2]>,
    /// Model parameters after model resolution and temperature scaling -
    /// final at store build time.
    pub(crate) options: Vec<DiodeOptions>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
    /// Model name per device (cold metadata for the setup resolve).
    pub(crate) model_names: Vec<Option<Arc<str>>>,
    /// Small-signal AC parameters per diode (`None` = not linearized).
    ac_mode: Vec<Option<DiodeACParams>>,
}

impl DiodeFamily {
    /// Appends one diode from its bundle.
    fn push(&mut self, element: &crate::models::DiodeBundle) {
        self.nodes
            .push([element.a_idx().map(node_ref), element.c_idx().map(node_ref)]);
        self.options.push(element.options().clone());
        self.names.push(element.name());
        self.model_names.push(element.model_name().cloned());
        self.ac_mode.push(None);
    }

    /// Adds each diode's initial-guess contribution to `acc`: half the diode
    /// guess on the anode and its negation on the cathode (a fully grounded
    /// diode contributes nothing; a single grounded terminal takes the full
    /// guess).
    pub(crate) fn guess_contribution(&self, acc: &mut [Numeric]) {
        let half = DIO_GUESS / (Numeric::one() + Numeric::one());
        self.nodes
            .iter()
            .for_each(|&nodes| Self::guess_one(nodes, half, acc));
    }

    /// One diode's guess contribution to `acc`.
    fn guess_one(nodes: [NodeRef; 2], half: Numeric, acc: &mut [Numeric]) {
        let a = nodes[0].map(|n| n.get() as usize - 1);
        let c = nodes[1].map(|n| n.get() as usize - 1);
        match (a, c) {
            (None, Some(c_idx)) => acc[c_idx] += -half,
            (Some(a_idx), None) => acc[a_idx] += DIO_GUESS,
            (Some(a_idx), Some(c_idx)) => {
                acc[a_idx] += half;
                acc[c_idx] += -half;
            }
            _ => {}
        }
    }

    /// Appends the Newton stamps of every diode to the flat buffers: one
    /// evaluation per device (Shockley + recombination + breakdown + the
    /// junction-capacitance companion outside DC).
    pub(crate) fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        vt: Numeric,
        coeffs: &CompanionCoeffs,
        previous: &[Numeric],
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.options)
            .for_each(|(&nodes, options)| {
                let a = nodes[0].map(|node| node.get() as usize - 1);
                let c = nodes[1].map(|node| node.get() as usize - 1);
                let stamps = diode_nonlinear_stamps(a, c, options, x_vec, vt, coeffs, previous);
                triplets.extend_from_slice(stamps.0.as_slice());
                pairs.extend_from_slice(stamps.1.as_slice());
            });
    }

    /// Appends the frequency-independent AC conductance stamps of every
    /// linearized diode to `out`.
    pub(crate) fn ac_constant_triplets(&self, out: &mut Vec<(usize, usize, ComplexNumeric)>) {
        self.nodes
            .iter()
            .zip(&self.ac_mode)
            .filter_map(|(&nodes, ac_mode)| ac_mode.as_ref().map(|params| (nodes, params)))
            .for_each(|(nodes, params)| {
                let a = nodes[0].map(|node| node.get() as usize - 1);
                let c = nodes[1].map(|node| node.get() as usize - 1);
                let y = ComplexNumeric::new(params.g, Numeric::zero());
                let triplets = diode_ac_admittance_triplets(a, c, y);
                out.extend_from_slice(triplets.as_slice());
            });
    }

    /// Appends the frequency-dependent AC susceptance stamps (`jωC`) of
    /// every linearized diode to `out`.
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        let omega = Numeric::from(2.0) * Numeric::PI() * freq;
        self.nodes
            .iter()
            .zip(&self.ac_mode)
            .filter_map(|(&nodes, ac_mode)| ac_mode.as_ref().map(|params| (nodes, params)))
            .for_each(|(nodes, params)| {
                let a = nodes[0].map(|node| node.get() as usize - 1);
                let c = nodes[1].map(|node| node.get() as usize - 1);
                let y = ComplexNumeric::new(Numeric::zero(), omega * params.c);
                let triplets = diode_ac_admittance_triplets(a, c, y);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

/// The MOSFET family: `(gate, drain, source, bulk)`, the packed post-setup
/// model parameters, the name and the small-signal AC mode per device, in
/// deck order. Serves the Newton hot path (OP/DC/TRAN nonlinear stamps) and
/// the AC pass (`ac_mode` holds the operating-point small-signal parameters
/// the AC sweep freezes; `None` = not linearized).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mos0Family {
    /// `(gate, drain, source, bulk)` per MOSFET.
    pub(crate) nodes: Vec<[NodeRef; 4]>,
    /// Model parameters after model resolution and temperature scaling -
    /// final at store build time.
    options: Vec<Mos0Options>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
    /// Model name per device (cold metadata for the setup resolve).
    pub(crate) model_names: Vec<Option<Arc<str>>>,
    /// Small-signal AC parameters per MOSFET (`None` = not linearized).
    ac_mode: Vec<Option<MOSFETACParams>>,
    /// Per-device reactive-free flag: no capacitance parameter stated, so
    /// every capacitance sub-model provably evaluates to exactly zero and
    /// the transient capacitance evaluation plus the AC susceptance
    /// stamping are dead compute (compute-savings plan O1/O2).
    reactive_free: Vec<bool>,
    /// True when every device is reactive-free - the AC reactive loop
    /// skips the family outright.
    all_reactive_free: bool,
}

impl Mos0Family {
    /// Appends one MOSFET from its bundle.
    fn push(&mut self, element: &crate::models::Mos0Bundle) {
        self.nodes.push([
            element.g_idx().map(node_ref),
            element.d_idx().map(node_ref),
            element.s_idx().map(node_ref),
            element.b_idx().map(node_ref),
        ]);
        self.options.push(element.options().clone());
        self.names.push(element.name());
        self.model_names.push(element.model_name().cloned());
        self.ac_mode.push(None);
        let reactive_free = mos0_reactive_free(element.options());
        self.reactive_free.push(reactive_free);
        self.all_reactive_free = self.all_reactive_free && reactive_free;
    }

    /// Recomputes the reactive-free flags - the model resolution replaced
    /// the options, and the flags derive from the final parameters.
    fn refresh_reactive_free(&mut self) {
        self.reactive_free = self.options.iter().map(mos0_reactive_free).collect();
        self.all_reactive_free = self.reactive_free.iter().all(|&free| free);
    }

    /// Appends the Newton stamps of every MOSFET to the flat buffers: one
    /// evaluation per device (the LEVEL-dependent channel plus the body
    /// junctions and the capacitance companions outside DC).
    pub(crate) fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        vt: Numeric,
        coeffs: &CompanionCoeffs,
        previous: &[Numeric],
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        let devices = self
            .nodes
            .iter()
            .zip(&self.options)
            .zip(&self.reactive_free);
        devices.for_each(|((&nodes, options), &reactive_free)| {
            // (gate, drain, source, bulk) variable indices.
            let terminals = nodes.map(|node| node.map(|n| n.get() as usize - 1));
            let stamps = mos_stamps(
                options,
                terminals,
                x_vec,
                vt,
                coeffs,
                previous,
                reactive_free,
            );
            triplets.extend_from_slice(stamps.0.as_slice());
            pairs.extend_from_slice(stamps.1.as_slice());
        });
    }

    /// Appends the frequency-independent AC stamps (gds, gm) of every
    /// MOSFET to `out`; an unlinearized device stamps its unbiased
    /// fallback, mirroring the bundle's AC mode fallback.
    pub(crate) fn ac_constant_triplets(&self, out: &mut Vec<(usize, usize, ComplexNumeric)>) {
        let fallback = MOSFETACParams {
            gm: 1e-6,
            gds: 1e-6,
            gmb: 1e-6,
            ..MOSFETACParams::default()
        };
        self.nodes
            .iter()
            .zip(&self.ac_mode)
            .for_each(|(&nodes, ac_mode)| {
                let [g, d, s, _] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let params = ac_mode.as_ref().map_or(&fallback, |params| params);
                let triplets = mos0_ac_triples(g, d, s, params);
                out.extend_from_slice(triplets.as_slice());
            });
    }

    /// Appends the frequency-dependent AC susceptance stamps (`jωC`) of
    /// every MOSFET to `out`. A reactive-free family skips outright, and a
    /// mixed family skips its reactive-free devices: with no capacitance
    /// parameter stated the susceptances are exactly zero, so the stamped
    /// entries are dead compute (compute-savings plan O1).
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        if self.all_reactive_free {
            return;
        }
        let default = MOSFETACParams::default();
        let devices = self
            .nodes
            .iter()
            .zip(&self.ac_mode)
            .zip(&self.reactive_free)
            .filter(|&((_, _), &reactive_free)| !reactive_free);
        devices.for_each(|((&nodes, ac_mode), _)| {
            let [g, d, s, b] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
            let params = ac_mode.as_ref().map_or(&default, |params| params);
            let triplets = mos0_ac_reactive_triplets(b, d, g, s, params, freq);
            out.extend_from_slice(triplets.as_slice());
        });
    }
}

/// The BJT0 family: `(base, collector, emitter)`, the packed post-setup
/// model parameters, the name and the small-signal AC mode per device, in
/// deck order. Serves the Newton hot path (OP/DC/TRAN nonlinear stamps) and
/// the AC pass (`ac_mode` holds the operating-point small-signal parameters
/// the AC sweep freezes; `None` = not linearized). The Newton stamps do not
/// depend on the companion coefficients (BJT0 junction capacitances are
/// stamped in the AC path only), so the family evaluates without them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bjt0Family {
    /// `(base, collector, emitter)` per BJT.
    pub(crate) nodes: Vec<[NodeRef; 3]>,
    /// Model parameters after model resolution and temperature scaling -
    /// final at store build time.
    pub(crate) options: Vec<Bjt0Options>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
    /// Model name per device (cold metadata for the setup resolve).
    pub(crate) model_names: Vec<Option<Arc<str>>>,
    /// Small-signal AC parameters per BJT (`None` = not linearized).
    ac_mode: Vec<Option<BJTACParams>>,
}

impl Bjt0Family {
    /// Appends one BJT from its bundle.
    fn push(&mut self, element: &crate::models::Bjt0Bundle) {
        self.nodes.push([
            element.b_idx().map(node_ref),
            element.c_idx().map(node_ref),
            element.e_idx().map(node_ref),
        ]);
        self.options.push(element.options().clone());
        self.names.push(element.name());
        self.model_names.push(element.model_name().cloned());
        self.ac_mode.push(None);
    }

    /// Adds each BJT's initial-guess contribution to `acc`: the diode guess
    /// on the base when the emitter is present or grounded, else its negation
    /// on the emitter (base grounded). The collector never contributes.
    pub(crate) fn guess_contribution(&self, acc: &mut [Numeric]) {
        self.nodes.iter().for_each(|&nodes| {
            let b = nodes[0].map(|n| n.get() as usize - 1);
            let e = nodes[2].map(|n| n.get() as usize - 1);
            match (b, e) {
                (Some(b_idx), _) => acc[b_idx] += DIO_GUESS,
                (None, Some(e_idx)) => acc[e_idx] += -DIO_GUESS,
                _ => {}
            }
        });
    }

    /// Appends the Newton stamps of every BJT to the flat buffers: one
    /// evaluation per device (the Ebers-Moll junctions, the leakage diodes
    /// and, outside DC, the stated junction capacitances' companions).
    pub(crate) fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        vt: Numeric,
        coeffs: &CompanionCoeffs,
        previous: &[Numeric],
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.options)
            .for_each(|(&nodes, options)| {
                // (base, collector, emitter) variable indices.
                let terminals = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let stamps = bjt0_stamps(options, terminals, x_vec, vt, coeffs, previous);
                triplets.extend_from_slice(stamps.0.as_slice());
                pairs.extend_from_slice(stamps.1.as_slice());
            });
    }

    /// Appends the frequency-independent AC stamps (the hybrid-π
    /// conductances) of every linearized BJT to `out`.
    pub(crate) fn ac_constant_triplets(&self, out: &mut Vec<(usize, usize, ComplexNumeric)>) {
        self.nodes
            .iter()
            .zip(&self.ac_mode)
            .filter_map(|(&nodes, ac_mode)| ac_mode.as_ref().map(|params| (nodes, params)))
            .for_each(|(nodes, params)| {
                // (base, collector, emitter) variable indices.
                let [b, c, e] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = hybrid_pi_triples(b, c, e, params);
                push_complex_triplets(out, triplets.as_slice());
            });
    }

    /// Appends the frequency-dependent AC susceptance stamps (`jωC` of the
    /// junction capacitances) of every linearized BJT to `out`.
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.ac_mode)
            .filter_map(|(&nodes, ac_mode)| ac_mode.as_ref().map(|params| (nodes, params)))
            .for_each(|(nodes, params)| {
                // (base, collector, emitter) variable indices.
                let [b, c, e] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = bjt0_ac_reactive_triplets(b, c, e, params, freq);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

/// The Bjt1 (Gummel-Poon) family: `(base, collector, emitter)`, the packed
/// post-setup model parameters, the name and the small-signal AC mode per
/// device, in deck order. Serves the Newton hot path and the AC pass
/// (`ac_mode` holds the operating-point small-signal parameters the AC sweep
/// freezes; `None` = not linearized). Outside DC the stated junction
/// capacitances add their companions. The spice and serde frontends both
/// produce Bjt1.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bjt1Family {
    /// `(base, collector, emitter)` per BJT.
    nodes: Vec<[NodeRef; 3]>,
    /// Model parameters after model resolution - final at store build time.
    options: Vec<Bjt1Options>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
    /// Model name per device (cold metadata for the setup resolve).
    pub(crate) model_names: Vec<Option<Arc<str>>>,
    /// Small-signal AC state per BJT (`None` = not linearized; resistive
    /// devices carry their frozen series resistances for condensation).
    ac_mode: Vec<Option<Bjt1AcMode>>,
    /// Per-device reactive-free flag: no junction capacitance parameter
    /// stated, so the capacitance model provably evaluates to exactly zero
    /// and the AC susceptance stamping plus the transient capacitance
    /// evaluation are dead compute (compute-savings plan pattern).
    reactive_free: Vec<bool>,
    /// True when every device is reactive-free - the AC reactive loop
    /// skips the family outright.
    all_reactive_free: bool,
    /// TRAN excess-phase runtime state per BJT: [cexbc_prev1, cexbc_prev2, delta_prev].
    excess_phase_state: Vec<[Numeric; 3]>,
}

impl Bjt1Family {
    /// Appends one BJT from its bundle.
    fn push(&mut self, element: &crate::models::Bjt1Bundle) {
        self.nodes.push([
            element.b_idx().map(node_ref),
            element.c_idx().map(node_ref),
            element.e_idx().map(node_ref),
        ]);
        self.options.push(element.options().clone());
        self.names.push(element.name());
        self.model_names.push(element.model_name().cloned());
        self.ac_mode.push(None);
        let reactive_free = bjt1_reactive_free(element.options());
        self.reactive_free.push(reactive_free);
        self.all_reactive_free = self.all_reactive_free && reactive_free;
        self.excess_phase_state.push([0.0; 3]);
    }

    fn refresh_reactive_flags(&mut self) {
        self.reactive_free = self.options.iter().map(bjt1_reactive_free).collect();
        self.all_reactive_free = self.reactive_free.iter().all(|v| *v);
    }

    /// Commit TRAN excess-phase runtime state after an accepted timestep.
    pub(crate) fn commit_excess_phase(&mut self, x_vec: &[Numeric], vt: Numeric, dt: Numeric) {
        self.nodes
            .iter()
            .zip(&self.options)
            .zip(self.excess_phase_state.iter_mut())
            .for_each(|((&nodes, options), state)| {
                let terminals = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let commit = crate::models::bjt::bjt1::nonlinear::commit_excess_phase;
                commit(options, terminals, x_vec, vt, dt, state);
            });
    }

    /// Appends the Newton stamps of every BJT to the flat buffers: one
    /// evaluation per device (the Gummel-Poon transport core, the leakage
    /// diodes and, outside DC, the stated junction capacitances'
    /// companions).
    pub(crate) fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        vt: Numeric,
        coeffs: &CompanionCoeffs,
        previous: &[Numeric],
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.options)
            .zip(self.excess_phase_state.iter())
            .for_each(|((&nodes, options), ep_state)| {
                let terms = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let stamps = bjt1_stamps(options, terms, x_vec, vt, coeffs, previous, ep_state);
                triplets.extend_from_slice(stamps.0.as_slice());
                pairs.extend_from_slice(stamps.1.as_slice());
            });
    }

    /// Appends the frequency-independent AC stamps (the hybrid-π
    /// conductances) of every resistance-free linearized BJT to `out`.
    /// Resistive devices stamp their full condensed real+reactive admittance
    /// per frequency in [`Self::ac_reactive_triplets`].
    pub(crate) fn ac_constant_triplets(&self, out: &mut Vec<(usize, usize, ComplexNumeric)>) {
        self.nodes
            .iter()
            .zip(&self.ac_mode)
            .for_each(|(&nodes, ac_mode)| {
                push_bjt1_ac_constant_triplets(nodes, ac_mode.as_ref(), out);
            });
    }

    /// Appends the frequency-dependent AC admittance of every linearized BJT
    /// to `out`: reactive susceptances (`jωC`) for resistance-free devices,
    /// or the full condensed `(I + Y_int·R_t)⁻¹·Y_int` for resistive ones.
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        if self.all_reactive_free
            && self
                .ac_mode
                .iter()
                .flatten()
                .all(|mode| !mode.has_resistances())
        {
            return;
        }
        self.nodes
            .iter()
            .zip(&self.ac_mode)
            .zip(&self.reactive_free)
            .for_each(|((&nodes, ac_mode), &reactive_free)| {
                push_bjt1_ac_triplets(nodes, ac_mode.as_ref(), reactive_free, freq, out);
            });
    }
}

/// Appends one resistance-free Bjt1's constant AC admittance to `out`.
fn push_bjt1_ac_constant_triplets(
    nodes: [NodeRef; 3],
    ac_mode: Option<&Bjt1AcMode>,
    out: &mut Vec<(usize, usize, ComplexNumeric)>,
) {
    let Some(mode) = ac_mode.filter(|mode| !mode.has_resistances() && mode.excess_phase_td == 0.0)
    else {
        return;
    };
    let [b, c, e] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
    push_complex_triplets(out, hybrid_pi_triples(b, c, e, &mode.params).as_slice());
}

/// Appends one Bjt1's frequency-dependent AC admittance to `out`.
fn push_bjt1_ac_triplets(
    nodes: [NodeRef; 3],
    ac_mode: Option<&Bjt1AcMode>,
    reactive_free: bool,
    freq: Numeric,
    out: &mut Vec<(usize, usize, ComplexNumeric)>,
) {
    let Some(mode) = ac_mode else {
        return;
    };
    // (base, collector, emitter) variable indices.
    let [b, c, e] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
    if mode.has_resistances() || mode.excess_phase_td != 0.0 {
        let triplets = bjt1_ac_condensed_triplets(b, c, e, mode, freq);
        out.extend_from_slice(triplets.as_slice());
    } else if !reactive_free {
        let triplets = bjt1_ac_reactive_triplets(b, c, e, &mode.params, freq);
        out.extend_from_slice(triplets.as_slice());
    }
}

/// The JFET0 family: `(drain, gate, source)`, the packed post-setup model
/// parameters, the channel polarity, the name and the small-signal AC mode
/// per device, in deck order. Serves the Newton hot path (OP/DC/TRAN
/// nonlinear stamps) and the AC pass (`ac_mode` holds the operating-point
/// small-signal parameters the AC sweep freezes; `None` = not linearized).
/// The Newton stamps ignore the companion coefficients (the gate
/// capacitances are stamped in the AC path only), so the family evaluates
/// without them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Jfet0Family {
    /// `(drain, gate, source)` per JFET.
    nodes: Vec<[NodeRef; 3]>,
    /// Model parameters after model resolution - final at store build time.
    options: Vec<JfetOptions>,
    /// Channel polarity (NJF/PJF) per device - the model resolution sets it
    /// from the model type, so it lives beside the options.
    channels: Vec<ChannelType>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
    /// Model name per device (cold metadata for the setup resolve).
    pub(crate) model_names: Vec<Option<Arc<str>>>,
    /// Small-signal AC parameters per JFET (`None` = not linearized).
    ac_mode: Vec<Option<JFETACParams>>,
    /// Per-device reactive-free flag: no gate capacitance stated, so the
    /// junction capacitance model provably evaluates to exactly zero and
    /// the AC susceptance stamping is dead compute (compute-savings plan
    /// O1; the JFET has no transient capacitance path).
    reactive_free: Vec<bool>,
    /// True when every device is reactive-free - the AC reactive loop
    /// skips the family outright.
    all_reactive_free: bool,
}

impl Jfet0Family {
    /// Appends one JFET from its bundle.
    fn push(&mut self, element: &crate::models::Jfet0Bundle) {
        self.nodes.push([
            element.d_idx().map(node_ref),
            element.g_idx().map(node_ref),
            element.s_idx().map(node_ref),
        ]);
        self.options.push(element.options.clone());
        self.channels.push(element.channel);
        self.names.push(element.name());
        self.model_names.push(element.model_name.clone());
        self.ac_mode.push(None);
        let reactive_free = jfet0_reactive_free(&element.options);
        self.reactive_free.push(reactive_free);
        self.all_reactive_free = self.all_reactive_free && reactive_free;
    }

    /// Recomputes the reactive-free flags - the model resolution replaced
    /// the options, and the flags derive from the final parameters.
    fn refresh_reactive_free(&mut self) {
        self.reactive_free = self.options.iter().map(jfet0_reactive_free).collect();
        self.all_reactive_free = self.reactive_free.iter().all(|&free| free);
    }

    /// Appends the Newton stamps of every JFET to the flat buffers: one
    /// evaluation per device (the Shichman-Hodges channel, the gate
    /// junction diodes and, outside DC, the stated gate capacitances'
    /// companions).
    pub(crate) fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        vt: Numeric,
        coeffs: &CompanionCoeffs,
        previous: &[Numeric],
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.options)
            .zip(&self.channels)
            .for_each(|((&nodes, options), &channel)| {
                // (drain, gate, source) variable indices.
                let terminals = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let stamps = jfet_stamps(options, channel, terminals, x_vec, vt, coeffs, previous);
                triplets.extend_from_slice(stamps.0.as_slice());
                pairs.extend_from_slice(stamps.1.as_slice());
            });
    }

    /// Appends the frequency-independent AC stamps (channel transconductance
    /// and gate junctions) of every JFET to `out`; an unlinearized device
    /// stamps its unbiased default, mirroring the bundle's AC mode fallback.
    pub(crate) fn ac_constant_triplets(&self, out: &mut Vec<(usize, usize, ComplexNumeric)>) {
        let default = JFETACParams::default();
        self.nodes
            .iter()
            .zip(&self.ac_mode)
            .for_each(|(&nodes, ac_mode)| {
                // (drain, gate, source) variable indices.
                let [d, g, s] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let params = ac_mode.as_ref().map_or(&default, |params| params);
                let triplets = jfet0_ac_triples(d, g, s, params);
                out.extend_from_slice(triplets.as_slice());
            });
    }

    /// Appends the frequency-dependent AC susceptance stamps (`jωC` of the
    /// gate junctions) of every JFET to `out`. A reactive-free family skips
    /// outright, and a mixed family skips its reactive-free devices: with
    /// no gate capacitance stated the susceptances are exactly zero, so the
    /// stamped entries are dead compute (compute-savings plan O1).
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        if self.all_reactive_free {
            return;
        }
        let default = JFETACParams::default();
        let devices = self
            .nodes
            .iter()
            .zip(&self.ac_mode)
            .zip(&self.reactive_free)
            .filter(|&((_, _), &reactive_free)| !reactive_free);
        devices.for_each(|((&nodes, ac_mode), _)| {
            // (drain, gate, source) variable indices.
            let [d, g, s] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
            let params = ac_mode.as_ref().map_or(&default, |params| params);
            let triplets = jfet0_ac_reactive_triplets(d, g, s, params, freq);
            out.extend_from_slice(triplets.as_slice());
        });
    }
}

/// The voltage-controlled switch family: `(node1, node2, ctrl_p, ctrl_n)`,
/// the model parameters, the name and the frozen AC conductance per device,
/// in deck order. Serves the Newton hot path and the AC pass (`ac_mode`
/// holds the operating-point conductance the AC sweep freezes; `None` = not
/// linearized). The switch is a pure conductance: the Newton stamps need
/// neither the thermal voltage nor the companion coefficients, so the family
/// evaluates with the solution vector alone.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SwFamily {
    /// `(node1, node2, ctrl_p, ctrl_n)` per switch.
    nodes: Vec<[NodeRef; 4]>,
    /// Model parameters after model resolution - final at store build time.
    options: Vec<SwitchOptions>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
    /// Model name per device (cold metadata for the setup resolve).
    pub(crate) model_names: Vec<Option<Arc<str>>>,
    /// Frozen AC conductance per switch (`None` = not linearized).
    ac_mode: Vec<Option<Numeric>>,
}

impl SwFamily {
    /// Appends one switch from its bundle.
    fn push(&mut self, element: &crate::models::SwBundle) {
        self.nodes.push([
            element.n1_idx().map(node_ref),
            element.n2_idx().map(node_ref),
            element.cp_idx().map(node_ref),
            element.cn_idx().map(node_ref),
        ]);
        self.options.push(element.options.clone());
        self.names.push(element.name());
        self.model_names.push(element.model_name.clone());
        self.ac_mode.push(None);
    }

    /// Appends the Newton stamps of every switch to the flat buffers: one
    /// evaluation per device (the control-voltage conductance law).
    pub(crate) fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.options)
            .for_each(|(&nodes, options)| {
                // (node1, node2, ctrl_p, ctrl_n) variable indices.
                let [n1, n2, cp, cn] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let stamps = sw_stamps(options, [n1, n2], [cp, cn], x_vec);
                triplets.extend_from_slice(stamps.0.as_slice());
                pairs.extend_from_slice(stamps.1.as_slice());
            });
    }

    /// Appends the frequency-independent AC conductance stamps of every
    /// switch to `out`; an unlinearized switch falls back to its
    /// zero-control conductance, mirroring the bundle's AC mode fallback.
    pub(crate) fn ac_constant_triplets(&self, out: &mut Vec<(usize, usize, ComplexNumeric)>) {
        self.nodes
            .iter()
            .zip(&self.options)
            .zip(&self.ac_mode)
            .for_each(|((&nodes, options), ac_mode)| {
                // (node1, node2) variable indices.
                let [n1, n2, _, _] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let fallback = switch_conductance(options, Numeric::zero());
                let g = ac_mode.as_ref().map_or(fallback, |g| *g);
                let triplets = switch_conductance_triples([n1, n2], g);
                push_complex_triplets(out, triplets.as_slice());
            });
    }
}

/// The current-controlled switch family: `(node1, node2, control_branch)`,
/// the model parameters, the name and the frozen AC conductance per device.
/// The control terminal is the resolved branch index of the controlling
/// voltage source. Serves the Newton hot path and the AC pass (`ac_mode`
/// holds the operating-point conductance the AC sweep freezes; `None` = not
/// linearized). Like Sw, the Newton stamps need neither the thermal voltage
/// nor the companion coefficients.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CswFamily {
    /// `(node1, node2, control_branch)` per switch.
    nodes: Vec<[NodeRef; 3]>,
    /// Model parameters after model resolution - final at store build time.
    options: Vec<SwitchOptions>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
    /// Model name per device (cold metadata for the setup resolve).
    pub(crate) model_names: Vec<Option<Arc<str>>>,
    /// The controlling voltage source per switch (cold metadata for the
    /// setup resolve of the branch index).
    control_vsources: Vec<Option<Arc<str>>>,
    /// Frozen AC conductance per switch (`None` = not linearized).
    ac_mode: Vec<Option<Numeric>>,
}

impl CswFamily {
    /// Appends one switch from its bundle.
    fn push(&mut self, element: &crate::models::CswBundle) {
        self.nodes.push([
            element.n1_idx().map(node_ref),
            element.n2_idx().map(node_ref),
            element.control_branch_idx.map(node_ref),
        ]);
        self.options.push(element.options.clone());
        self.names.push(element.name());
        self.model_names.push(element.model_name.clone());
        self.control_vsources.push(element.control_vsource.clone());
        self.ac_mode.push(None);
    }

    /// Resolves every switch's control branch index from the controlling
    /// voltage source's branch variable - the store-side twin of the
    /// bundle setup (preparation dual-writes both). `branch_indices` maps
    /// variable names to MNA indices.
    fn resolve_control_branches(&mut self, branch_indices: &HashMap<Arc<str>, usize>) {
        self.control_vsources
            .iter()
            .zip(&mut self.nodes)
            .for_each(|(source, nodes)| {
                nodes[2] = control_branch_index(source.as_ref(), branch_indices).map(node_ref);
            });
    }

    /// Appends the Newton stamps of every switch to the flat buffers: one
    /// evaluation per device (the control-current conductance law).
    pub(crate) fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.options)
            .for_each(|(&nodes, options)| {
                // (node1, node2, control_branch) variable indices.
                let [n1, n2, control] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let stamps = csw_stamps(options, [n1, n2], control, x_vec);
                triplets.extend_from_slice(stamps.0.as_slice());
                pairs.extend_from_slice(stamps.1.as_slice());
            });
    }

    /// Appends the frequency-independent AC conductance stamps of every
    /// switch to `out`; an unlinearized switch falls back to its
    /// zero-control conductance, mirroring the bundle's AC mode fallback.
    pub(crate) fn ac_constant_triplets(&self, out: &mut Vec<(usize, usize, ComplexNumeric)>) {
        self.nodes
            .iter()
            .zip(&self.options)
            .zip(&self.ac_mode)
            .for_each(|((&nodes, options), ac_mode)| {
                // (node1, node2) variable indices.
                let [n1, n2, _] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let fallback = switch_conductance(options, Numeric::zero());
                let g = ac_mode.as_ref().map_or(fallback, |g| *g);
                let triplets = switch_conductance_triples([n1, n2], g);
                push_complex_triplets(out, triplets.as_slice());
            });
    }
}

/// The sinusoidal voltage source family: the branch current variable,
/// `(node0, node1)`, the packed waveform parameters
/// `[dc_offset, amplitude, frequency, phase]`, the AC excitation and the
/// name per source, in deck order. Serves the constant branch rows, the
/// time-variant pairs (the DC offset without a time, the waveform with one)
/// and the AC excitation. The parameters are immutable after setup - the DC
/// sweep mutates plain voltage sources only.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VSourceSinFamily {
    /// The branch current variable per source (always present).
    branch: Vec<NodeRef>,
    /// `(node0, node1)` per source.
    nodes: Vec<[NodeRef; 2]>,
    /// `[dc_offset, amplitude, frequency, phase]` per source.
    parameters: Vec<[Numeric; 4]>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
    /// AC excitation per source (`None` = no AC excitation).
    ac_values: Vec<Option<Numeric>>,
}

/// The step voltage source family: the branch current variable,
/// `(node0, node1)`, the packed waveform parameters
/// `[initial_value, final_value, step_time]`, the AC excitation and the
/// name per source, in deck order. Serves the constant branch rows, the
/// time-variant pairs and the AC excitation.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VSourceStepFamily {
    /// The branch current variable per source (always present).
    branch: Vec<NodeRef>,
    /// `(node0, node1)` per source.
    nodes: Vec<[NodeRef; 2]>,
    /// `[initial_value, final_value, step_time]` per source.
    parameters: Vec<[Numeric; 3]>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
    /// AC excitation per source (`None` = no AC excitation).
    ac_values: Vec<Option<Numeric>>,
}

/// The pulse voltage source family: the branch current variable,
/// `(node0, node1)`, the packed waveform parameters
/// `[initial, pulsed, delay, rise, fall, width, period]`, the AC excitation
/// and the name per source, in deck order. Serves the constant branch rows,
/// the time-variant pairs and the AC excitation.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VSourcePulseFamily {
    /// The branch current variable per source (always present).
    branch: Vec<NodeRef>,
    /// `(node0, node1)` per source.
    nodes: Vec<[NodeRef; 2]>,
    /// `[initial, pulsed, delay, rise, fall, width, period]` per source.
    parameters: Vec<[Numeric; 7]>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
    /// AC excitation per source (`None` = no AC excitation).
    ac_values: Vec<Option<Numeric>>,
}

/// The PWL voltage source family.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VSourcePwlFamily {
    branch: Vec<NodeRef>,
    nodes: Vec<[NodeRef; 2]>,
    points: Vec<Vec<(Numeric, Numeric)>>,
    pub(crate) names: Vec<Arc<str>>,
    ac_values: Vec<Option<Numeric>>,
}

impl VSourceSinFamily {
    /// Appends one source from its bundle.
    fn push(&mut self, element: &crate::models::VSourceSinBundle) {
        self.branch.push(Some(node_ref(element.branch_idx())));
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.parameters.push([
            element.dc_offset(),
            element.amplitude(),
            element.frequency(),
            element.phase(),
        ]);
        self.names.push(element.name());
        self.ac_values.push(element.ac_value());
    }

    /// Appends the constant branch-row triplets of every source to `out`:
    /// the shared voltage-source MNA stamp.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.branch
            .iter()
            .zip(&self.nodes)
            .for_each(|(&branch, &nodes)| {
                let branch_ref = branch.map(|n| n.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                let [node0, node1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = vsource_branch_triples(branch_idx, node0, node1);
                out.extend_from_slice(triplets.as_slice());
            });
    }

    /// Appends the time-variant pairs of every source to `out`: the
    /// waveform value at `time` (the DC offset without one) on the branch
    /// row.
    pub(crate) fn time_variant_pairs(
        &self,
        time: Option<&Numeric>,
        out: &mut Vec<(usize, Numeric)>,
    ) {
        self.branch
            .iter()
            .zip(&self.parameters)
            .for_each(|(&branch, parameters)| {
                let branch_ref = branch.map(|n| n.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                let [dc_offset, amplitude, frequency, phase] = *parameters;
                let value = sine_value(dc_offset, amplitude, frequency, phase, time);
                out.push((branch_idx, value));
            });
    }

    /// Appends the AC excitation pairs of every source to `out`: the AC
    /// value on the branch row (`None` sources contribute nothing).
    pub(crate) fn ac_pairs(&self, out: &mut Vec<(usize, ComplexNumeric)>) {
        self.branch
            .iter()
            .zip(&self.ac_values)
            .filter_map(|(&branch, &ac_value)| ac_value.map(|ac| (branch, ac)))
            .for_each(|(branch, ac)| {
                let branch_ref = branch.map(|n| n.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                out.push((branch_idx, ComplexNumeric::new(ac, Numeric::zero())));
            });
    }
}

impl VSourceStepFamily {
    /// Appends one source from its bundle.
    fn push(&mut self, element: &crate::models::VSourceStepBundle) {
        self.branch.push(Some(node_ref(element.branch_idx())));
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.parameters.push([
            element.initial_value(),
            element.final_value(),
            element.step_time(),
        ]);
        self.names.push(element.name());
        self.ac_values.push(element.ac_value());
    }

    /// Appends the constant branch-row triplets of every source to `out`:
    /// the shared voltage-source MNA stamp.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.branch
            .iter()
            .zip(&self.nodes)
            .for_each(|(&branch, &nodes)| {
                let branch_ref = branch.map(|n| n.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                let [node0, node1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = vsource_branch_triples(branch_idx, node0, node1);
                out.extend_from_slice(triplets.as_slice());
            });
    }

    /// Appends the time-variant pairs of every source to `out`: the
    /// waveform value at `time` (the initial value without one) on the
    /// branch row.
    pub(crate) fn time_variant_pairs(
        &self,
        time: Option<&Numeric>,
        out: &mut Vec<(usize, Numeric)>,
    ) {
        self.branch
            .iter()
            .zip(&self.parameters)
            .for_each(|(&branch, parameters)| {
                let branch_ref = branch.map(|n| n.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                let [initial_value, final_value, step_time] = *parameters;
                let value = step_value(initial_value, final_value, step_time, time);
                out.push((branch_idx, value));
            });
    }

    /// Appends the AC excitation pairs of every source to `out`: the AC
    /// value on the branch row (`None` sources contribute nothing).
    pub(crate) fn ac_pairs(&self, out: &mut Vec<(usize, ComplexNumeric)>) {
        self.branch
            .iter()
            .zip(&self.ac_values)
            .filter_map(|(&branch, &ac_value)| ac_value.map(|ac| (branch, ac)))
            .for_each(|(branch, ac)| {
                let branch_ref = branch.map(|n| n.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                out.push((branch_idx, ComplexNumeric::new(ac, Numeric::zero())));
            });
    }
}

impl VSourcePwlFamily {
    fn push(&mut self, element: &crate::models::VSourcePwlBundle) {
        self.branch.push(Some(node_ref(element.branch_idx())));
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.points.push(element.points().to_vec());
        self.names.push(element.name());
        self.ac_values.push(None);
    }

    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.branch
            .iter()
            .zip(&self.nodes)
            .for_each(|(&branch, &nodes)| {
                let b = branch_index(branch);
                let [n0, n1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                out.extend_from_slice(vsource_branch_triples(b, n0, n1).as_slice());
            });
    }

    pub(crate) fn time_variant_pairs(
        &self,
        time: Option<&Numeric>,
        out: &mut Vec<(usize, Numeric)>,
    ) {
        self.branch
            .iter()
            .zip(&self.points)
            .for_each(|(&branch, points)| {
                let value = crate::models::vsource_pwl::reactive::pwl_value(points, time);
                out.push((branch_index(branch), value));
            });
    }

    #[rustfmt::skip]
    pub(crate) fn ac_pairs(&self, out: &mut Vec<(usize, ComplexNumeric)>) {
        self.branch.iter().zip(&self.ac_values).filter_map(|(&branch, &ac_value)| ac_value.map(|ac| (branch, ac))).for_each(|(branch, ac)| {
            out.push((branch_index(branch), ComplexNumeric::new(ac, Numeric::zero())));
        });
    }
}
impl VSourcePulseFamily {
    /// Appends one source from its bundle.
    fn push(&mut self, element: &crate::models::VSourcePulseBundle) {
        self.branch.push(Some(node_ref(element.branch_idx())));
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.parameters.push([
            element.initial_value(),
            element.pulsed_value(),
            element.delay_time(),
            element.rise_time(),
            element.fall_time(),
            element.pulse_width(),
            element.period(),
        ]);
        self.names.push(element.name());
        self.ac_values.push(element.ac_value());
    }

    /// Appends the constant branch-row triplets of every source to `out`:
    /// the shared voltage-source MNA stamp.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.branch
            .iter()
            .zip(&self.nodes)
            .for_each(|(&branch, &nodes)| {
                let branch_ref = branch.map(|n| n.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                let [node0, node1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = vsource_branch_triples(branch_idx, node0, node1);
                out.extend_from_slice(triplets.as_slice());
            });
    }

    /// Appends the time-variant pairs of every source to `out`: the
    /// waveform value at `time` (the initial value without one) on the
    /// branch row.
    pub(crate) fn time_variant_pairs(
        &self,
        time: Option<&Numeric>,
        out: &mut Vec<(usize, Numeric)>,
    ) {
        self.branch
            .iter()
            .zip(&self.parameters)
            .for_each(|(&branch, parameters)| {
                let branch_ref = branch.map(|n| n.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                out.push((branch_idx, pulse_value(*parameters, time)));
            });
    }

    /// Appends the AC excitation pairs of every source to `out`: the AC
    /// value on the branch row (`None` sources contribute nothing).
    pub(crate) fn ac_pairs(&self, out: &mut Vec<(usize, ComplexNumeric)>) {
        self.branch
            .iter()
            .zip(&self.ac_values)
            .filter_map(|(&branch, &ac_value)| ac_value.map(|ac| (branch, ac)))
            .for_each(|(branch, ac)| {
                let branch_ref = branch.map(|n| n.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                out.push((branch_idx, ComplexNumeric::new(ac, Numeric::zero())));
            });
    }
}

/// The voltage source family: the branch current variable, `(node0, node1)`,
/// the source value, the AC excitation and the name per source, in deck
/// order. Serves the constant branch rows, the value pair and the AC
/// excitation. The value is the family's only mutable state - the DC sweep
/// writes it per point (dual-write with the bundle during the adapter era:
/// the bundle stays the source for the initial guess and the sweep setup,
/// the store for the stamp path).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VSourceFamily {
    /// The branch current variable per source (always present).
    pub(crate) branch: Vec<NodeRef>,
    /// `(node0, node1)` per source.
    pub(crate) nodes: Vec<[NodeRef; 2]>,
    /// Source value per source - mutable: the DC sweep writes it.
    values: Vec<Numeric>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
    /// AC excitation per source (`None` = no AC excitation).
    pub(crate) ac_values: Vec<Option<Numeric>>,
}

impl VSourceFamily {
    /// Appends one source from its bundle.
    fn push(&mut self, element: &crate::models::VSourceBundle) {
        self.branch.push(Some(node_ref(element.branch_idx())));
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.values.push(element.value());
        self.names.push(element.name());
        self.ac_values.push(element.ac_value());
    }

    /// The family index of the source with `name` - the element names are
    /// unique per circuit, so the sweep finds its store slot by name.
    pub(crate) fn index_of_name(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|stored| stored.as_ref() == name)
    }

    /// Case-insensitive name lookup (for .step).
    pub(crate) fn index_of_name_ignore_case(&self, name: &str) -> Option<usize> {
        self.names
            .iter()
            .position(|stored| stored.as_ref().eq_ignore_ascii_case(name))
    }

    /// Writes the source value at `device` - the DC sweep's per-point write
    /// (the bundle keeps a synced copy during the adapter era).
    pub(crate) fn set_value(&mut self, device: usize, value: Numeric) {
        self.values[device] = value;
    }

    /// The current source value at `device` - the sweep-written copy the
    /// stamp path and the initial guess read.
    pub(crate) fn value(&self, device: usize) -> Numeric {
        self.values[device]
    }

    /// Branch variable index for source `device`.
    pub(crate) fn branch_index(&self, device: usize) -> usize {
        self.branch[device]
            .map(|n| n.get() as usize - 1)
            .expect("branch present")
    }

    /// Adds each source's initial-guess contribution to `acc`: the value on
    /// node0 and its negation on node1 (a grounded node contributes nothing).
    pub(crate) fn guess_contribution(&self, acc: &mut [Numeric]) {
        self.nodes
            .iter()
            .zip(&self.values)
            .for_each(|(&nodes, &value)| Self::guess_one(nodes, value, acc));
    }

    /// One source's guess contribution to `acc`.
    fn guess_one(nodes: [NodeRef; 2], value: Numeric, acc: &mut [Numeric]) {
        let node0 = nodes[0].map(|n| n.get() as usize - 1);
        let node1 = nodes[1].map(|n| n.get() as usize - 1);
        if let Some(idx) = node0 {
            acc[idx] += value;
        }
        if let Some(idx) = node1 {
            acc[idx] += -value;
        }
    }

    /// Appends the constant branch-row triplets of every source to `out`:
    /// the polarized voltage-source MNA stamp.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.branch
            .iter()
            .zip(&self.nodes)
            .for_each(|(&branch, &nodes)| {
                let branch_ref = branch.map(|n| n.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                let [node0, node1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = vsource_triples(branch_idx, node0, node1);
                out.extend_from_slice(triplets.as_slice());
            });
    }

    /// Appends the constant value pairs of every source to `out`: the
    /// source value on its branch row, read from the current (sweep-written)
    /// value.
    pub(crate) fn constant_pairs(&self, out: &mut Vec<(usize, Numeric)>) {
        self.branch
            .iter()
            .zip(&self.values)
            .for_each(|(&branch, &value)| {
                let branch_ref = branch.map(|n| n.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                let pairs = vsource_value_pair(branch_idx, value);
                out.extend_from_slice(pairs.as_slice());
            });
    }

    /// Appends the AC excitation pairs of every source to `out`: the AC
    /// value on the branch row (`None` sources contribute nothing).
    pub(crate) fn ac_pairs(&self, out: &mut Vec<(usize, ComplexNumeric)>) {
        self.branch
            .iter()
            .zip(&self.ac_values)
            .filter_map(|(&branch, &ac_value)| ac_value.map(|ac| (branch, ac)))
            .for_each(|(branch, ac)| {
                let branch_ref = branch.map(|n| n.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                out.push((branch_idx, ComplexNumeric::new(ac, Numeric::zero())));
            });
    }
}

/// The current source family: `(node0, node1)`, the value and the name per
/// source, in deck order. Serves the constant pairs (the node injection of
/// the source value). The value is mutable for DC sweep / `.step`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ISourceFamily {
    /// `(node0, node1)` per source.
    pub(crate) nodes: Vec<[NodeRef; 2]>,
    /// Source value in amperes per source.
    pub(crate) values: Vec<Numeric>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
}

impl ISourceFamily {
    /// Appends one source from its bundle.
    fn push(&mut self, element: &crate::models::ISourceBundle) {
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.values.push(element.value());
        self.names.push(element.name());
    }

    /// The family index of the source with `name`.
    pub(crate) fn index_of_name(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|stored| stored.as_ref() == name)
    }

    /// Case-insensitive name lookup (for .step).
    pub(crate) fn index_of_name_ignore_case(&self, name: &str) -> Option<usize> {
        self.names
            .iter()
            .position(|stored| stored.as_ref().eq_ignore_ascii_case(name))
    }

    /// Writes the source value at `device`.
    pub(crate) fn set_value(&mut self, device: usize, value: Numeric) {
        self.values[device] = value;
    }

    /// The source value at `device`.
    pub(crate) fn value(&self, device: usize) -> Numeric {
        self.values[device]
    }

    /// Node indices for source `device`.
    pub(crate) fn node_indices(&self, device: usize) -> (Option<usize>, Option<usize>) {
        let [p, n] = self.nodes[device];
        (
            p.map(|n| n.get() as usize - 1),
            n.map(|n| n.get() as usize - 1),
        )
    }

    /// Appends the constant pairs of every source to `out`: the node
    /// injection of the source value.
    pub(crate) fn constant_pairs(&self, out: &mut Vec<(usize, Numeric)>) {
        self.nodes
            .iter()
            .zip(&self.values)
            .for_each(|(&nodes, &value)| {
                let [node0, node1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let pairs = isource_pairs([node0, node1], value);
                out.extend_from_slice(pairs.as_slice());
            });
    }
}

/// The sinusoidal current source family: `(node0, node1)`, the packed
/// waveform parameters `[dc_offset, amplitude, frequency, phase]`, the AC
/// excitation and the name per source, in deck order. Serves the time-variant
/// pairs (the DC offset without a time, the waveform with one) and the AC
/// excitation.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ISourceSinFamily {
    /// `(node0, node1)` per source.
    nodes: Vec<[NodeRef; 2]>,
    /// `[dc_offset, amplitude, frequency, phase]` per source.
    parameters: Vec<[Numeric; 4]>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
    /// AC excitation per source (`None` = fall back to the amplitude/phase
    /// phasor).
    ac_values: Vec<Option<Numeric>>,
}

/// The step current source family: `(node0, node1)`, the packed waveform
/// parameters `[initial_value, final_value, delay_time]` and the name per
/// source, in deck order. Serves the time-variant pairs (no AC excitation -
/// step current sources are not in the AC pairs dispatch).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ISourceStepFamily {
    /// `(node0, node1)` per source.
    nodes: Vec<[NodeRef; 2]>,
    /// `[initial_value, final_value, delay_time]` per source.
    parameters: Vec<[Numeric; 3]>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
}

/// The pulse current source family: `(node0, node1)`, the packed waveform
/// parameters `[initial, pulsed, delay, rise, fall, width, period]` and the
/// name per source, in deck order. Serves the time-variant pairs (no AC
/// excitation - pulse current sources are not in the AC pairs dispatch).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ISourcePulseFamily {
    /// `(node0, node1)` per source.
    nodes: Vec<[NodeRef; 2]>,
    /// `[initial, pulsed, delay, rise, fall, width, period]` per source.
    parameters: Vec<[Numeric; 7]>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
}

/// The PWL current source family.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ISourcePwlFamily {
    nodes: Vec<[NodeRef; 2]>,
    points: Vec<Vec<(Numeric, Numeric)>>,
    pub(crate) names: Vec<Arc<str>>,
}

impl ISourceSinFamily {
    /// Appends one source from its bundle.
    fn push(&mut self, element: &crate::models::ISourceSinBundle) {
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.parameters.push([
            element.dc_offset(),
            element.amplitude(),
            element.frequency(),
            element.phase(),
        ]);
        self.names.push(element.name());
        self.ac_values.push(element.ac_value());
    }

    /// Appends the AC pairs of every source to `out`: the AC excitation (or
    /// the amplitude/phase phasor) injected at the nodes.
    pub(crate) fn ac_pairs(&self, out: &mut Vec<(usize, ComplexNumeric)>) {
        self.nodes
            .iter()
            .zip(&self.parameters)
            .zip(&self.ac_values)
            .for_each(|((&nodes, parameters), &ac_value)| {
                let [node0, node1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let [_, amplitude, _, phase] = *parameters;
                let pairs = isource_sin_ac_pairs([node0, node1], ac_value, amplitude, phase);
                out.extend_from_slice(pairs.as_slice());
            });
    }

    /// Appends the time-variant pairs of every source to `out`: the
    /// waveform value at `time` (the DC offset without one) injected at the
    /// nodes.
    pub(crate) fn time_variant_pairs(
        &self,
        time: Option<&Numeric>,
        out: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.parameters)
            .for_each(|(&nodes, parameters)| {
                let [node0, node1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let [dc_offset, amplitude, frequency, phase] = *parameters;
                let value = sine_current_value(dc_offset, amplitude, frequency, phase, time);
                let pairs = isource_pairs([node0, node1], value);
                out.extend_from_slice(pairs.as_slice());
            });
    }
}

impl ISourceStepFamily {
    /// Appends one source from its bundle.
    fn push(&mut self, element: &crate::models::ISourceStepBundle) {
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.parameters.push([
            element.initial_value(),
            element.final_value(),
            element.delay_time(),
        ]);
        self.names.push(element.name());
    }

    /// Appends the time-variant pairs of every source to `out`: the
    /// waveform value at `time` (the initial value without one) injected at
    /// the nodes.
    pub(crate) fn time_variant_pairs(
        &self,
        time: Option<&Numeric>,
        out: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.parameters)
            .for_each(|(&nodes, parameters)| {
                let [node0, node1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let [initial_value, final_value, delay_time] = *parameters;
                let value = step_current_value(initial_value, final_value, delay_time, time);
                let pairs = isource_pairs([node0, node1], value);
                out.extend_from_slice(pairs.as_slice());
            });
    }
}

impl ISourcePwlFamily {
    fn push(&mut self, element: &crate::models::ISourcePwlBundle) {
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.points.push(element.points().to_vec());
        self.names.push(element.name());
    }

    pub(crate) fn time_variant_pairs(
        &self,
        time: Option<&Numeric>,
        out: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.points)
            .for_each(|(&nodes, points)| {
                let [node0, node1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let value = crate::models::isource_pwl::reactive::pwl_value(points, time);
                out.extend_from_slice(isource_pairs([node0, node1], value).as_slice());
            });
    }
}

impl ISourcePulseFamily {
    /// Appends one source from its bundle.
    fn push(&mut self, element: &crate::models::ISourcePulseBundle) {
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.parameters.push([
            element.initial_value(),
            element.pulsed_value(),
            element.delay_time(),
            element.rise_time(),
            element.fall_time(),
            element.pulse_width(),
            element.period(),
        ]);
        self.names.push(element.name());
    }

    /// Appends the time-variant pairs of every source to `out`: the
    /// waveform value at `time` (the initial value without one) injected at
    /// the nodes.
    pub(crate) fn time_variant_pairs(
        &self,
        time: Option<&Numeric>,
        out: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.parameters)
            .for_each(|(&nodes, parameters)| {
                let [node0, node1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let value = pulse_current_value(*parameters, time);
                let pairs = isource_pairs([node0, node1], value);
                out.extend_from_slice(pairs.as_slice());
            });
    }
}

/// The gain family: `(input, output)`, the gain value and the name per
/// block, in deck order. Serves the constant triplets (the single matrix
/// entry `output = gain * input`), which double as the AC stamps (the AC
/// stamp of a linear block is its DC stamp with real-valued complex
/// entries). Gain blocks arrive via the serde/network path.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GainFamily {
    /// `(input, output)` per block.
    nodes: Vec<[NodeRef; 2]>,
    /// Gain value per block.
    values: Vec<Numeric>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
}

/// The summer family: the output node, the `(node, gain)` input pairs (the
/// inputs are always connected) and the name per block, in deck order.
/// Serves the constant triplets (the output row
/// `out - sum(gain[i] * in[i]) = 0`), which double as the AC stamps (the AC
/// stamp of a linear block is its DC stamp with real-valued complex
/// entries). Summer blocks arrive via the serde/network path. The per-device
/// input lists are vectors of pairs - the variable-length shape flattens
/// with the Phase 2 stamp patterns.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SummerFamily {
    /// The output node per block.
    output: Vec<NodeRef>,
    /// `(node, gain)` per input, per block.
    inputs: Vec<Vec<(NodeRef, Numeric)>>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
}

/// The VCVS family: the branch current variable, `(positive, negative,
/// ctrl_pos, ctrl_neg)`, the voltage gain and the name per source, in deck
/// order. Serves the constant triplets (the KCL rows plus the branch
/// equation), which double as the AC stamps (the AC stamp of a linear source
/// is its DC stamp with real-valued complex entries).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VCVSFamily {
    /// The branch current variable per source (always present).
    branch: Vec<NodeRef>,
    /// `(positive, negative, ctrl_pos, ctrl_neg)` per source.
    pub(crate) nodes: Vec<[NodeRef; 4]>,
    /// Voltage gain per source.
    pub(crate) gains: Vec<Numeric>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
}

/// The VCCS family: `(positive, negative, ctrl_pos, ctrl_neg)`, the
/// transconductance and the name per source, in deck order. Serves the
/// constant triplets (the transconductance entries), which double as the AC
/// stamps (the AC stamp of a linear source is its DC stamp with real-valued
/// complex entries).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VCCSFamily {
    /// `(positive, negative, ctrl_pos, ctrl_neg)` per source.
    pub(crate) nodes: Vec<[NodeRef; 4]>,
    /// Transconductance per source.
    pub(crate) transconductances: Vec<Numeric>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
}

/// The CCCS family: `(positive, negative, ctrl)`, the current gain and the
/// name per source, in deck order. Serves the constant triplets (the gain
/// entries from the controlling branch), which double as the AC stamps (the
/// AC stamp of a linear source is its DC stamp with real-valued complex
/// entries).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CCCSFamily {
    /// `(positive, negative, ctrl)` per source.
    pub(crate) nodes: Vec<[NodeRef; 3]>,
    /// Current gain per source.
    pub(crate) gains: Vec<Numeric>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
}

/// The CCVS family: the branch current variable, `(positive, negative,
/// ctrl)`, the transresistance and the name per source, in deck order.
/// Serves the constant triplets (the KCL rows plus the branch equation),
/// which double as the AC stamps (the AC stamp of a linear source is its DC
/// stamp with real-valued complex entries).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CCVSFamily {
    /// The branch current variable per source (always present).
    branch: Vec<NodeRef>,
    /// `(positive, negative, ctrl)` per source.
    pub(crate) nodes: Vec<[NodeRef; 3]>,
    /// Transresistance per source.
    pub(crate) gains: Vec<Numeric>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
}

impl GainFamily {
    /// Appends one block from its bundle.
    fn push(&mut self, element: &crate::models::GainBundle) {
        self.nodes.push([
            element.input_idx().map(node_ref),
            element.output_idx().map(node_ref),
        ]);
        self.values.push(element.value());
        self.names.push(element.name());
    }

    /// Appends the constant triplets of every block to `out`.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.nodes
            .iter()
            .zip(&self.values)
            .for_each(|(&nodes, &value)| {
                let [input, output] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = gain_triples(input, output, value);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

impl SummerFamily {
    /// Appends one block from its bundle.
    fn push(&mut self, element: &crate::models::SummerBundle) {
        self.output.push(element.output_idx().map(node_ref));
        self.inputs.push(
            element
                .input_indices()
                .into_iter()
                .zip(element.gains().iter())
                .map(|(idx, &gain)| (Some(node_ref(idx)), gain))
                .collect(),
        );
        self.names.push(element.name());
    }

    /// The `(node index, gain)` pairs of one block's inputs - the inputs
    /// are always connected; the filter keeps the shape total.
    fn input_pairs(inputs: &[(NodeRef, Numeric)]) -> Vec<(usize, Numeric)> {
        inputs
            .iter()
            .map(|&(node, gain)| (node.map(|n| n.get() as usize - 1), gain))
            .filter_map(|(node, gain)| Some((node?, gain)))
            .collect()
    }

    /// Appends the constant triplets of every block to `out`.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.output
            .iter()
            .zip(&self.inputs)
            .for_each(|(&output, inputs)| {
                let output_idx = output.map(|node| node.get() as usize - 1);
                let idx_inputs = Self::input_pairs(inputs);
                let triplets = summer_triples(output_idx, &idx_inputs);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

impl VCVSFamily {
    /// Appends one source from its bundle.
    fn push(&mut self, element: &crate::models::VCVSBundle) {
        self.branch.push(Some(node_ref(element.branch_idx())));
        let (positive, negative, ctrl_pos, ctrl_neg) = element.node_indices();
        self.nodes.push([
            positive.map(node_ref),
            negative.map(node_ref),
            ctrl_pos.map(node_ref),
            ctrl_neg.map(node_ref),
        ]);
        self.gains.push(element.options().gain);
        self.names.push(element.name());
    }

    /// Appends the constant triplets of every source to `out`.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.branch
            .iter()
            .zip(&self.nodes)
            .zip(&self.gains)
            .for_each(|((&branch, &nodes), &gain)| {
                let branch_ref = branch.map(|node| node.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                let [pos, neg, cp, cn] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = vcvs_triples(branch_idx, pos, neg, cp, cn, gain);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

impl VCCSFamily {
    /// Appends one source from its bundle.
    fn push(&mut self, element: &crate::models::VCCSBundle) {
        let (positive, negative, ctrl_pos, ctrl_neg) = element.node_indices();
        self.nodes.push([
            positive.map(node_ref),
            negative.map(node_ref),
            ctrl_pos.map(node_ref),
            ctrl_neg.map(node_ref),
        ]);
        self.transconductances
            .push(element.options().transconductance);
        self.names.push(element.name());
    }

    /// Appends the constant triplets of every source to `out`.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.nodes
            .iter()
            .zip(&self.transconductances)
            .for_each(|(&nodes, &gm)| {
                let [pos, neg, cp, cn] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = vccs_triples(pos, neg, cp, cn, gm);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

impl CCCSFamily {
    /// Appends one source from its bundle.
    fn push(&mut self, element: &crate::models::CCCSBundle) {
        self.nodes.push([
            element.positive().map(|v| v.idx()).map(node_ref),
            element.negative().map(|v| v.idx()).map(node_ref),
            element.controlling_branch().map(|v| v.idx()).map(node_ref),
        ]);
        self.gains.push(element.options().gain);
        self.names.push(element.name());
    }

    /// Appends the constant triplets of every source to `out`.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.nodes
            .iter()
            .zip(&self.gains)
            .for_each(|(&nodes, &gain)| {
                let [pos, neg, ctrl] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = cccs_triples(pos, neg, ctrl, gain);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

impl CCVSFamily {
    /// Appends one source from its bundle.
    fn push(&mut self, element: &crate::models::CCVSBundle) {
        self.branch.push(Some(node_ref(element.branch_idx())));
        self.nodes.push([
            element.positive().map(|v| v.idx()).map(node_ref),
            element.negative().map(|v| v.idx()).map(node_ref),
            element.controlling_branch().map(|v| v.idx()).map(node_ref),
        ]);
        self.gains.push(element.options().gain);
        self.names.push(element.name());
    }

    /// Appends the constant triplets of every source to `out`.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.branch
            .iter()
            .zip(&self.nodes)
            .zip(&self.gains)
            .for_each(|((&branch, &nodes), &gain)| {
                let branch_ref = branch.map(|node| node.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                let [pos, neg, ctrl] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = ccvs_triples(branch_idx, pos, neg, ctrl, gain);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

/// The capacitor family: `(node0, node1)`, the capacitance, the name and
/// the per-timestep state per device, in deck order. Serves the time-variant
/// companion stamps (the OP/DC/TRAN base) and the AC admittance (`jωC`). The
/// state is mutable: the transient loop writes it after each solved step
/// (dual-write with the bundle during the adapter era), the stamp path reads
/// it. The previous voltage is not stored - the stamps never read it and the
/// transient loop recomputes it from the solution.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CapacitorFamily {
    /// `(node0, node1)` per capacitor.
    pub(crate) nodes: Vec<[NodeRef; 2]>,
    /// Capacitance per device.
    pub(crate) values: Vec<Numeric>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
    /// Current through the capacitor at the previous step (trapezoidal).
    pub(crate) previous_currents: Vec<Numeric>,
    /// BDF voltage history per device (`history[0]` = most recent).
    pub(crate) voltage_histories: Vec<Vec<Numeric>>,
}

impl CapacitorFamily {
    /// Appends one capacitor from its bundle, copying its current state.
    fn push(&mut self, element: &crate::models::CapacitorBundle) {
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.values.push(element.value);
        self.names.push(element.name());
        self.previous_currents.push(element.previous_current);
        self.voltage_histories
            .push(element.voltage_history().to_vec());
    }

    /// Records the solved state at `device` for the next timestep - the
    /// dual-write twin of the bundle's `update_state`.
    pub(crate) fn update_state(&mut self, device: usize, voltage: Numeric, current: Numeric) {
        self.previous_currents[device] = current;
        self.voltage_histories[device].insert(0, voltage);
        self.voltage_histories[device].truncate(COMPANION_MAX_ORDER);
    }

    /// Appends the time-variant companion stamps of every capacitor to the
    /// flat buffers: one evaluation per device at the given coefficients.
    pub(crate) fn time_variant_stamps(
        &self,
        coeffs: &CompanionCoeffs,
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.values)
            .zip(&self.previous_currents)
            .zip(&self.voltage_histories)
            .for_each(|(((&nodes, &value), &previous_current), history)| {
                let idxs = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let t = capacitor_triples(idxs, value, coeffs);
                let p = capacitor_pairs(idxs, value, history, previous_current, coeffs);
                triplets.extend_from_slice(t.as_slice());
                pairs.extend_from_slice(p.as_slice());
            });
    }

    /// Appends the frequency-dependent AC admittance stamps (`jωC`) of
    /// every capacitor to `out`.
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.values)
            .for_each(|(&nodes, &value)| {
                let idxs = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = capacitor_ac_triples(idxs, value, freq);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

/// The store-side inductor map for the coupled-inductor setup: element
/// names to node references and inductance (the 32-bit twin of the bundle
/// path's `InductorMap`).
type InductorRefMap = HashMap<Arc<str>, (NodeRef, NodeRef, Numeric)>;

/// The inductor family: `(node0, node1)`, the inductance, the `coupled`
/// flag, the name and the per-timestep state per device, in deck order.
/// Serves the time-variant companion stamps (the OP/DC/TRAN base) and the AC
/// admittance (`-j/(ωL)`). The state is mutable: the transient loop writes
/// it after each solved step (dual-write with the bundle during the adapter
/// era), the stamp path reads it. Coupled-owned inductors stamp nothing -
/// their owning [`crate::models::CoupledInductorsBundle`] stamps them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InductorFamily {
    /// `(node0, node1)` per inductor.
    pub(crate) nodes: Vec<[NodeRef; 2]>,
    /// Inductance per device.
    pub(crate) values: Vec<Numeric>,
    /// Whether the device is owned by a coupled inductor (no own stamps).
    coupled: Vec<bool>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
    /// Current through the inductor at the previous step.
    previous_currents: Vec<Numeric>,
    /// Voltage across the inductor at the previous step (trapezoidal).
    pub(crate) previous_voltages: Vec<Numeric>,
    /// BDF current history per device (`history[0]` = most recent).
    pub(crate) current_histories: Vec<Vec<Numeric>>,
}

impl InductorFamily {
    fn has_named(&self, name: &str) -> bool {
        self.names
            .iter()
            .any(|n| n.as_ref().eq_ignore_ascii_case(name))
    }

    fn set_initial_current(&mut self, name: &str, value: Numeric) -> bool {
        let Some(i) = self
            .names
            .iter()
            .position(|n| n.as_ref().eq_ignore_ascii_case(name))
        else {
            return false;
        };
        self.previous_currents[i] = value;
        if let Some(h) = self.current_histories.get_mut(i) {
            if h.is_empty() {
                h.push(value);
            } else {
                h[0] = value;
            }
        }
        true
    }

    /// Appends one inductor from its bundle, copying its current state.
    fn push(&mut self, element: &crate::models::InductorBundle) {
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.values.push(element.value);
        self.coupled.push(element.coupled);
        self.names.push(element.name());
        self.previous_currents.push(element.previous_current);
        self.previous_voltages.push(element.previous_voltage);
        self.current_histories
            .push(element.current_history().to_vec());
    }

    /// The store-side inductor map for the coupled-inductor setup: element
    /// names to node references and inductance.
    fn inductor_map(&self) -> InductorRefMap {
        self.names
            .iter()
            .zip(&self.nodes)
            .zip(&self.values)
            .map(|((name, nodes), value)| (name.clone(), (nodes[0], nodes[1], *value)))
            .collect()
    }

    /// Marks the inductors owned by a valid coupling (they stamp through
    /// their K element only) - the store-side twin of the bundle setup's
    /// owned pass.
    fn mark_owned(&mut self, owned: &[Arc<str>]) {
        self.coupled = self
            .names
            .iter()
            .map(|name| owned.iter().any(|owned_name| owned_name == name))
            .collect();
    }

    /// Records the solved state at `device` for the next timestep - the
    /// dual-write twin of the bundle's `set_previous_voltage` +
    /// `update_previous_current`.
    pub(crate) fn update_state(&mut self, device: usize, voltage: Numeric, current: Numeric) {
        self.previous_voltages[device] = voltage;
        self.previous_currents[device] = current;
        self.current_histories[device].insert(0, current);
        self.current_histories[device].truncate(COMPANION_MAX_ORDER);
    }

    /// Appends the time-variant companion stamps of every inductor to the
    /// flat buffers: one evaluation per device at the given coefficients.
    pub(crate) fn time_variant_stamps(
        &self,
        coeffs: &CompanionCoeffs,
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.values)
            .zip(&self.coupled)
            .zip(&self.previous_voltages)
            .zip(&self.current_histories)
            .for_each(|item| {
                let ((((&nodes, &value), &coupled), &previous_voltage), history) = item;
                let idxs = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let t = inductor_triples(idxs, value, coupled, coeffs);
                let p = inductor_pairs(idxs, value, coupled, history, previous_voltage, coeffs);
                triplets.extend_from_slice(t.as_slice());
                pairs.extend_from_slice(p.as_slice());
            });
    }

    /// Appends the frequency-dependent AC admittance stamps (`-j/(ωL)`) of
    /// every uncoupled inductor to `out`.
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.values)
            .zip(&self.coupled)
            .for_each(|((&nodes, &value), &coupled)| {
                let idxs = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = inductor_ac_triples(idxs, value, coupled, freq);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

/// The coupled inductor family: the four node indices
/// `(node0_idx1, node1_idx1, node0_idx2, node1_idx2)`, the packed
/// inductances `(l1, l2, mutual)`, the name and the per-timestep state per
/// K element, in deck order. Serves the time-variant companion stamps and
/// the AC admittance. The state is mutable: the transient loop writes it
/// (dual-write with the bundle), the stamp path reads it. The previous
/// currents are not stored - the BDF histories carry them and no stamp reads
/// the bundle's copies.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CoupledInductorsFamily {
    /// `(node0_idx1, node1_idx1, node0_idx2, node1_idx2)` per element.
    nodes: Vec<[NodeRef; 4]>,
    /// `(l1, l2, mutual)` per element.
    inductances: Vec<[Numeric; 3]>,
    /// The first coupled inductor's name (cold metadata for the setup
    /// resolve).
    pub(crate) inductor1: Vec<Arc<str>>,
    /// The second coupled inductor's name (cold metadata for the setup
    /// resolve).
    pub(crate) inductor2: Vec<Arc<str>>,
    /// The coupling factor (cold metadata for the setup resolve).
    coupling_factor: Vec<Numeric>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
    /// Voltage across branch 1 at the previous step.
    previous_voltage1: Vec<Numeric>,
    /// Voltage across branch 2 at the previous step.
    previous_voltage2: Vec<Numeric>,
    /// BDF current history of branch 1 per element.
    current_history1: Vec<Vec<Numeric>>,
    /// BDF current history of branch 2 per element.
    current_history2: Vec<Vec<Numeric>>,
}

impl CoupledInductorsFamily {
    /// Appends one K element from its bundle, copying its current state.
    fn push(&mut self, element: &crate::models::CoupledInductorsBundle) {
        self.nodes
            .push(element.node_indices().map(|idx| idx.map(node_ref)));
        self.inductances.push(element.inductances());
        self.inductor1.push(element.inductor1());
        self.inductor2.push(element.inductor2());
        self.coupling_factor.push(element.coupling_factor());
        self.names.push(element.name());
        let (v1, v2) = element.previous_voltages();
        self.previous_voltage1.push(v1);
        self.previous_voltage2.push(v2);
        self.current_history1
            .push(element.current_history1().to_vec());
        self.current_history2
            .push(element.current_history2().to_vec());
    }

    /// Resolves every K element against the store's inductor map - the
    /// store-side twin of the bundle setup (preparation dual-writes both;
    /// the shared validation core keeps the paths identical). Returns the
    /// validation errors and the names of the inductors owned by a valid
    /// coupling (the caller marks them in the inductor family).
    fn resolve_against(&mut self, inductor_map: &InductorRefMap) -> (Vec<String>, Vec<Arc<str>>) {
        resolve_coupled_against(
            &self.names,
            &self.inductor1,
            &self.inductor2,
            &self.coupling_factor,
            &mut self.nodes,
            &mut self.inductances,
            inductor_map,
        )
    }

    /// Records the previous terminal voltages at `device` - the dual-write
    /// twin of the bundle's `update_previous_voltages`.
    pub(crate) fn update_state_voltages(
        &mut self,
        device: usize,
        voltage1: Numeric,
        voltage2: Numeric,
    ) {
        self.previous_voltage1[device] = voltage1;
        self.previous_voltage2[device] = voltage2;
    }

    /// Records the branch currents at `device` for the next timestep - the
    /// dual-write twin of the bundle's `update_previous_currents` (the
    /// bundle's previous-current copies are not mirrored; the histories
    /// carry them).
    pub(crate) fn update_state_currents(
        &mut self,
        device: usize,
        current1: Numeric,
        current2: Numeric,
    ) {
        self.current_history1[device].insert(0, current1);
        self.current_history1[device].truncate(COMPANION_MAX_ORDER);
        self.current_history2[device].insert(0, current2);
        self.current_history2[device].truncate(COMPANION_MAX_ORDER);
    }

    /// Appends the time-variant companion stamps of every K element to the
    /// flat buffers: one evaluation per device at the given coefficients.
    pub(crate) fn time_variant_stamps(
        &self,
        coeffs: &CompanionCoeffs,
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.inductances)
            .zip(&self.previous_voltage1)
            .zip(&self.previous_voltage2)
            .zip(&self.current_history1)
            .zip(&self.current_history2)
            .for_each(|item| {
                let (((((nodes, inductances), &v1), &v2), h1), h2) = item;
                // (node0_idx1, node1_idx1, node0_idx2, node1_idx2).
                let idxs = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let (i1, i2) = coupled_history_currents(*inductances, h1, h2, v1, v2, coeffs);
                let entries = coupled_stamp_entries(idxs, *inductances, coeffs);
                triplets.extend_from_slice(entries.as_slice());
                let history = coupled_history_pairs(idxs, i1, i2);
                pairs.extend_from_slice(history.as_slice());
            });
    }

    /// Appends the frequency-dependent AC admittance stamps of every coupled
    /// inductor to `out`.
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.inductances)
            .for_each(|(&nodes, &inductances)| {
                let idxs = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = coupled_ac_triples(idxs, inductances, freq);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

/// The integrator family: `(input, output)`, the gain and the name per
/// block, in deck order. Serves the BDF companion triplets; the
/// integrator's `pairs` (the history right-hand side) is not part of the
/// production time-variant dispatch and stays on the bundle. The stamps
/// are state-free - the family carries no mutable state (the bundle's
/// state is a test-only surface the production loop never updates).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IntegratorFamily {
    /// `(input, output)` per block.
    nodes: Vec<[NodeRef; 2]>,
    /// Integration gain per block.
    gains: Vec<Numeric>,
    /// Element names (cold metadata).
    pub(crate) names: Vec<Arc<str>>,
}

impl IntegratorFamily {
    /// Appends one block from its bundle.
    fn push(&mut self, element: &crate::models::IntegratorBundle) {
        self.nodes.push([
            element.input_idx().map(node_ref),
            element.output_idx().map(node_ref),
        ]);
        self.gains.push(element.gain());
        self.names.push(element.name());
    }

    /// Appends the BDF companion triplets of every block to `out`.
    pub(crate) fn time_variant_triplets(
        &self,
        coeffs: &CompanionCoeffs,
        out: &mut Vec<(usize, usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.gains)
            .for_each(|(&nodes, &gain)| {
                let [input, output] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = integrator_triples(input, output, gain, coeffs);
                out.extend_from_slice(triplets.as_slice());
            });
    }

    /// Appends the frequency-dependent AC stamps (`H(jω) = gain/(jω)`) of
    /// every integrator to `out`.
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.gains)
            .for_each(|(&nodes, &gain)| {
                let [input, output] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = integrator_ac_triples(input, output, gain, freq);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

/// The operating-point voltage at a store node reference (`None` = ground).
fn node_voltage(op_voltages: &[Numeric], node: NodeRef) -> Numeric {
    node.map_or_else(Numeric::zero, |n| op_voltages[n.get() as usize - 1])
}

/// Appends real triplets as complex entries - the AC stamp of the linear
/// families is their DC stamp with real-valued complex entries.
fn push_complex_triplets(
    out: &mut Vec<(usize, usize, ComplexNumeric)>,
    real: &[(usize, usize, Numeric)],
) {
    real.iter().for_each(|&(row, col, value)| {
        out.push((row, col, ComplexNumeric::new(value, Numeric::zero())));
    });
}

/// All ordered terminal pairs `(row, col)` among the present terminals.
///
/// The shared pattern shape of the JFET, MOSFET and Bjt1 stamps: every
/// terminal pair is declared. The equivalence test pins these positions
/// against the bundle `stamp_indices` multisets.
fn push_terminal_pairs(out: &mut Vec<(usize, usize)>, terminals: &[Option<usize>]) {
    let present: Vec<usize> = terminals.iter().flatten().copied().collect();
    present
        .iter()
        .for_each(|&row| present.iter().for_each(|&col| out.push((row, col))));
}

/// The two-node symmetric conductance pattern (resistor/capacitor/inductor/
/// diode): the four ordered pairs when both nodes connect, the lone diagonal
/// for a grounded node.
fn push_thermal_resistor_pattern(
    out: &mut Vec<(usize, usize)>,
    n0: Option<usize>,
    n1: Option<usize>,
    t: Option<usize>,
) {
    push_two_node(out, n0, n1);
    let Some(ti) = t else {
        return;
    };
    if let Some(a) = n0 {
        out.push((a, ti));
        out.push((ti, a));
    }
    if let Some(b) = n1 {
        out.push((b, ti));
        out.push((ti, b));
    }
    out.push((ti, ti));
}
fn push_two_node(out: &mut Vec<(usize, usize)>, n0: Option<usize>, n1: Option<usize>) {
    match (n0, n1) {
        (Some(a), Some(c)) => {
            out.push((a, a));
            out.push((c, c));
            out.push((a, c));
            out.push((c, a));
        }
        (Some(a), None) => out.push((a, a)),
        (None, Some(c)) => out.push((c, c)),
        (None, None) => {}
    }
}

/// The switch pattern: both switch nodes must be connected.
fn push_switch(out: &mut Vec<(usize, usize)>, n1: Option<usize>, n2: Option<usize>) {
    if let (Some(a), Some(b)) = (n1, n2) {
        out.push((a, a));
        out.push((a, b));
        out.push((b, a));
        out.push((b, b));
    }
}

/// The voltage-source branch-row pattern: the branch current variable against
/// each source node (a grounded node contributes its pair only).
fn push_vsource_branch(
    out: &mut Vec<(usize, usize)>,
    branch: usize,
    n0: Option<usize>,
    n1: Option<usize>,
) {
    match (n0, n1) {
        (Some(a), Some(c)) => {
            out.push((branch, a));
            out.push((a, branch));
            out.push((branch, c));
            out.push((c, branch));
        }
        (Some(a), None) => {
            out.push((branch, a));
            out.push((a, branch));
        }
        (None, Some(c)) => {
            out.push((branch, c));
            out.push((c, branch));
        }
        (None, None) => {}
    }
}

/// The BJT0 terminal pattern: the eight connectivity combinations; the
/// all-three case declares the hybrid-π positions with the BE/BC diode
/// overlaps (the duplicates mirror the bundle's declared multiset).
fn push_bjt0(out: &mut Vec<(usize, usize)>, b: Option<usize>, c: Option<usize>, e: Option<usize>) {
    match (b, c, e) {
        (Some(b), Some(c), Some(e)) => {
            out.extend([
                (b, b),
                (e, e),
                (b, e),
                (e, b),
                (b, b),
                (c, c),
                (b, c),
                (c, b),
                (c, b),
                (b, c),
                (c, e),
                (e, c),
            ]);
        }
        (Some(b), Some(c), None) => out.extend([(b, b), (c, c), (b, c), (c, b)]),
        (Some(b), None, Some(e)) => out.extend([(b, b), (e, e), (b, e), (e, b)]),
        (None, Some(c), Some(e)) => out.extend([(c, c), (e, e)]),
        (Some(b), None, None) => out.push((b, b)),
        (None, Some(c), None) => out.push((c, c)),
        (None, None, Some(e)) => out.push((e, e)),
        (None, None, None) => {}
    }
}

/// Pushes the `(row, col)` positions of coupled-inductor stamp entries into
/// the pattern, dropping the conductance values (the pattern is structural).
fn push_coupled_entries(out: &mut Vec<(usize, usize)>, entries: &[(usize, usize, Numeric)]) {
    entries
        .iter()
        .for_each(|&(row, col, _)| out.push((row, col)));
}

/// The VCCS pattern: each output/control node pair, requiring both.
fn push_vccs(
    out: &mut Vec<(usize, usize)>,
    pos: Option<usize>,
    neg: Option<usize>,
    cp: Option<usize>,
    cn: Option<usize>,
) {
    if let (Some(p), Some(c)) = (pos, cp) {
        out.push((p, c));
    }
    if let (Some(p), Some(c)) = (pos, cn) {
        out.push((p, c));
    }
    if let (Some(n), Some(c)) = (neg, cp) {
        out.push((n, c));
    }
    if let (Some(n), Some(c)) = (neg, cn) {
        out.push((n, c));
    }
}

/// The CCCS pattern: each output node against the control branch, requiring both.
fn push_cccs(
    out: &mut Vec<(usize, usize)>,
    pos: Option<usize>,
    neg: Option<usize>,
    ctrl: Option<usize>,
) {
    if let (Some(p), Some(c)) = (pos, ctrl) {
        out.push((p, c));
    }
    if let (Some(n), Some(c)) = (neg, ctrl) {
        out.push((n, c));
    }
}

/// The VCVS pattern: the KCL rows, the branch-equation rows and the control
/// entries, each requiring its node.
fn push_vcvs(
    out: &mut Vec<(usize, usize)>,
    branch: usize,
    pos: Option<usize>,
    neg: Option<usize>,
    cp: Option<usize>,
    cn: Option<usize>,
) {
    if let Some(p) = pos {
        out.push((p, branch));
    }
    if let Some(n) = neg {
        out.push((n, branch));
    }
    if let Some(p) = pos {
        out.push((branch, p));
    }
    if let Some(n) = neg {
        out.push((branch, n));
    }
    if let Some(c) = cp {
        out.push((branch, c));
    }
    if let Some(c) = cn {
        out.push((branch, c));
    }
}

/// The CCVS pattern: the KCL rows, the branch-equation rows and the control
/// branch entry, each requiring its node.
fn push_ccvs(
    out: &mut Vec<(usize, usize)>,
    branch: usize,
    pos: Option<usize>,
    neg: Option<usize>,
    ctrl: Option<usize>,
) {
    if let Some(p) = pos {
        out.push((p, branch));
    }
    if let Some(n) = neg {
        out.push((n, branch));
    }
    if let Some(p) = pos {
        out.push((branch, p));
    }
    if let Some(n) = neg {
        out.push((branch, n));
    }
    if let Some(c) = ctrl {
        out.push((branch, c));
    }
}

/// The gain pattern: the single `(output, input)` entry when both connect.
fn push_gain(out: &mut Vec<(usize, usize)>, input: Option<usize>, output: Option<usize>) {
    if let (Some(i), Some(o)) = (input, output) {
        out.push((o, i));
    }
}

/// The integrator pattern: the output diagonal plus the output-to-input entry
/// when both terminals connect.
fn push_integrator(out: &mut Vec<(usize, usize)>, input: Option<usize>, output: Option<usize>) {
    if let (Some(i), Some(o)) = (input, output) {
        out.push((o, o));
        out.push((o, i));
    }
}

/// The summer pattern: the output diagonal plus one `(output, input)` entry
/// per connected input; requires an output and at least one input.
fn push_summer(out: &mut Vec<(usize, usize)>, output: NodeRef, inputs: &[(NodeRef, Numeric)]) {
    let Some(o) = output.map(|n| n.get() as usize - 1) else {
        return;
    };
    if inputs.is_empty() {
        return;
    }
    out.push((o, o));
    inputs.iter().for_each(|&(input, _)| {
        if let Some(i) = input.map(|n| n.get() as usize - 1) {
            out.push((o, i));
        }
    });
}

/// Diode small-signal extraction at the operating point (`None` when both
/// terminals are grounded).
fn diode_ac_mode(
    nodes: [NodeRef; 2],
    options: &DiodeOptions,
    op_voltages: &[Numeric],
    temp: Numeric,
) -> Option<DiodeACParams> {
    let [a, c] = nodes;
    if a.is_none() && c.is_none() {
        return None;
    }
    let v_d = node_voltage(op_voltages, a) - node_voltage(op_voltages, c);
    let (g, cap) = diode_ac_params(options, v_d, temp);
    Some(DiodeACParams { g, c: cap })
}

/// MOSFET small-signal extraction at the operating point (`None` when gate,
/// drain and source are all grounded).
fn mos0_ac_mode(
    nodes: [NodeRef; 4],
    options: &Mos0Options,
    op_voltages: &[Numeric],
) -> Option<MOSFETACParams> {
    let [g, d, s, _] = nodes;
    if g.is_none() && d.is_none() && s.is_none() {
        return None;
    }
    let v_gs = node_voltage(op_voltages, g) - node_voltage(op_voltages, s);
    let v_ds = node_voltage(op_voltages, d) - node_voltage(op_voltages, s);
    // The simplified model assumes the body is tied to the source.
    let v_bs = Numeric::zero();
    Some(mos0_ac_params(options, v_gs, v_ds, v_bs))
}

/// BJT0 small-signal extraction at the operating point (`None` when base,
/// collector and emitter are all grounded).
fn bjt0_ac_mode(
    nodes: [NodeRef; 3],
    options: &Bjt0Options,
    op_voltages: &[Numeric],
    temp: Numeric,
) -> Option<BJTACParams> {
    let [b, c, e] = nodes;
    if b.is_none() && c.is_none() && e.is_none() {
        return None;
    }
    let v_be = node_voltage(op_voltages, b) - node_voltage(op_voltages, e);
    let v_ce = node_voltage(op_voltages, c) - node_voltage(op_voltages, e);
    Some(bjt0_ac_params(options, v_be, v_ce, temp))
}

/// BJT1 small-signal extraction at the operating point (`None` when base,
/// collector and emitter are all grounded). With series resistances stated,
/// the hybrid-π parameters come from the internal junctions and the frozen
/// resistances are carried alongside for the AC condensation.
fn bjt1_ac_mode(
    nodes: [NodeRef; 3],
    options: &Bjt1Options,
    op_voltages: &[Numeric],
    temp: Numeric,
) -> Option<Bjt1AcMode> {
    let [b, c, e] = nodes;
    if b.is_none() && c.is_none() && e.is_none() {
        return None;
    }
    let v_be = node_voltage(op_voltages, b) - node_voltage(op_voltages, e);
    let v_bc = node_voltage(op_voltages, b) - node_voltage(op_voltages, c);
    let vt = KB * temp / ELE_CHRG;
    let (v_be_int, v_bc_int, r_t) = ac_operating_point(options, v_be, v_bc, vt);
    let mut params = bjt1_ac_params(options, v_be_int, v_bc_int, vt);
    let sign = options.transistor_type.sign();
    let v_c = node_voltage(op_voltages, c);
    params.c_cs = crate::models::bjt::junction_capacitance(
        options.cjs,
        options.vjs,
        options.mjs,
        options.fc,
        -(v_c * sign),
    );
    let c_bc_external = if crate::models::bjt::bjt1::nonlinear::has_resistances(options) {
        let c_dep = crate::models::bjt::junction_capacitance(
            options.cjc,
            options.vjc,
            options.mjc,
            options.fc,
            v_bc_int * sign,
        );
        (1.0 - options.xcjc.clamp(0.0, 1.0)) * c_dep
    } else {
        0.0
    };
    params.c_bc -= c_bc_external;
    let excess_phase_td = options.ptf.unwrap_or(0.0).to_radians() * options.tf.unwrap_or(0.0);
    Some(Bjt1AcMode {
        params,
        r_t,
        c_bc_external,
        excess_phase_td,
    })
}

/// JFET small-signal extraction at the operating point (`None` when drain,
/// gate and source are all grounded).
fn jfet0_ac_mode(
    nodes: [NodeRef; 3],
    options: &JfetOptions,
    channel: ChannelType,
    op_voltages: &[Numeric],
    temp: Numeric,
) -> Option<JFETACParams> {
    let [d, g, s] = nodes;
    if d.is_none() && g.is_none() && s.is_none() {
        return None;
    }
    let v_g = node_voltage(op_voltages, g);
    let v_d = node_voltage(op_voltages, d);
    let v_s = node_voltage(op_voltages, s);
    Some(jfet0_ac_params(options, channel, v_g, v_d, v_s, temp))
}

/// Voltage-controlled switch small-signal extraction at the operating point
/// (`None` when both terminals are unconnected).
fn sw_ac_mode(
    nodes: [NodeRef; 4],
    options: &SwitchOptions,
    op_voltages: &[Numeric],
) -> Option<Numeric> {
    let [n1, n2, cp, cn] = nodes;
    // A switch without terminals stamps nothing - nothing to freeze.
    if n1.is_none() && n2.is_none() {
        return None;
    }
    let v_ctrl = node_voltage(op_voltages, cp) - node_voltage(op_voltages, cn);
    Some(switch_conductance(options, v_ctrl))
}

/// Current-controlled switch small-signal extraction at the operating point
/// (`None` when both terminals are unconnected).
fn csw_ac_mode(
    nodes: [NodeRef; 3],
    options: &SwitchOptions,
    op_solution: &[Numeric],
) -> Option<Numeric> {
    let [n1, n2, control] = nodes;
    // A switch without terminals stamps nothing - nothing to freeze.
    if n1.is_none() && n2.is_none() {
        return None;
    }
    // The control current lives on the controlling source's branch row,
    // which carries no voltage.
    let i_ctrl = control.map_or_else(Numeric::zero, |n| op_solution[n.get() as usize - 1]);
    Some(switch_conductance(options, i_ctrl))
}

/// AC analysis: the small-signal extraction and the complex stamp paths.
///
/// The AC pass extracts the operating-point small-signal parameters into
/// the families' `ac_mode` vectors once per analysis ([`Elements::extract_ac_modes`]),
/// stamps the frequency-independent system once
/// ([`Elements::ac_constant_triplets`], [`Elements::ac_pairs`]) and the
/// reactive entries per sweep point ([`Elements::ac_reactive_triplets`]),
/// and clears the modes afterwards ([`Elements::clear_ac_modes`]).
impl Elements {
    pub fn has_inductor_named(&self, name: &str) -> bool {
        self.inductors.has_named(name)
    }

    pub fn set_inductor_initial_current(&mut self, name: &str, value: Numeric) -> bool {
        self.inductors.set_initial_current(name, value)
    }

    /// Appends the frequency-independent AC triplets of every family to
    /// `out`: the linear families stamp their DC triplets as complex
    /// entries, the nonlinear families their small-signal models from the
    /// extracted AC mode.
    pub(crate) fn ac_constant_triplets(&self, out: &mut Vec<(usize, usize, ComplexNumeric)>) {
        let mut real = Vec::new();
        self.resistors.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.diodes.ac_constant_triplets(out);
        self.mosfets.ac_constant_triplets(out);
        self.bjt0s.ac_constant_triplets(out);
        self.bjt1s.ac_constant_triplets(out);
        self.jfets.ac_constant_triplets(out);
        self.sws.ac_constant_triplets(out);
        self.csws.ac_constant_triplets(out);
        self.vsources.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.vsource_sins.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.vsource_steps.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.vsource_pulses.constant_triplets(&mut real);
        self.vsource_pwls.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.gains.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.summers.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.vcvss.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.vccss.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.cccss.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
        real.clear();
        self.ccvss.constant_triplets(&mut real);
        push_complex_triplets(out, &real);
    }

    /// Appends the frequency-dependent AC triplets of every reactive family
    /// to `out` at one sweep frequency.
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        self.capacitors.ac_reactive_triplets(freq, out);
        self.inductors.ac_reactive_triplets(freq, out);
        self.coupled_inductors.ac_reactive_triplets(freq, out);
        self.integrators.ac_reactive_triplets(freq, out);
        self.diodes.ac_reactive_triplets(freq, out);
        self.jfets.ac_reactive_triplets(freq, out);
        self.mosfets.ac_reactive_triplets(freq, out);
        self.bjt0s.ac_reactive_triplets(freq, out);
        self.bjt1s.ac_reactive_triplets(freq, out);
    }

    /// Appends the AC excitation pairs of every source family to `out`.
    pub(crate) fn ac_pairs(&self, out: &mut Vec<(usize, ComplexNumeric)>) {
        self.vsources.ac_pairs(out);
        self.vsource_sins.ac_pairs(out);
        self.vsource_steps.ac_pairs(out);
        self.vsource_pulses.ac_pairs(out);
        self.vsource_pwls.ac_pairs(out);
        self.isource_sins.ac_pairs(out);
    }

    /// Extracts the operating-point small-signal parameters of every
    /// nonlinear family into its `ac_mode` vector - the store-side twin of
    /// the bundle pass. `op_voltages` maps variable-table indices to
    /// operating-point node voltages (zero where the variable carries no
    /// voltage), `op_solution` the raw operating-point solution (for the
    /// current-controlled switches' branch currents), `temp` the circuit
    /// temperature.
    pub(crate) fn extract_ac_modes(
        &mut self,
        op_voltages: &[Numeric],
        op_solution: &[Numeric],
        temp: Numeric,
    ) {
        self.diodes.ac_mode = self
            .diodes
            .nodes
            .iter()
            .zip(&self.diodes.options)
            .map(|(&nodes, options)| diode_ac_mode(nodes, options, op_voltages, temp))
            .collect();

        self.mosfets.ac_mode = self
            .mosfets
            .nodes
            .iter()
            .zip(&self.mosfets.options)
            .map(|(&nodes, options)| mos0_ac_mode(nodes, options, op_voltages))
            .collect();

        self.bjt0s.ac_mode = self
            .bjt0s
            .nodes
            .iter()
            .zip(&self.bjt0s.options)
            .map(|(&nodes, options)| bjt0_ac_mode(nodes, options, op_voltages, temp))
            .collect();

        self.bjt1s.ac_mode = self
            .bjt1s
            .nodes
            .iter()
            .zip(&self.bjt1s.options)
            .map(|(&nodes, options)| bjt1_ac_mode(nodes, options, op_voltages, temp))
            .collect();

        self.jfets.ac_mode = self
            .jfets
            .nodes
            .iter()
            .zip(&self.jfets.options)
            .zip(&self.jfets.channels)
            .map(|((&nodes, options), &channel)| {
                jfet0_ac_mode(nodes, options, channel, op_voltages, temp)
            })
            .collect();

        self.sws.ac_mode = self
            .sws
            .nodes
            .iter()
            .zip(&self.sws.options)
            .map(|(&nodes, options)| sw_ac_mode(nodes, options, op_voltages))
            .collect();

        self.csws.ac_mode = self
            .csws
            .nodes
            .iter()
            .zip(&self.csws.options)
            .map(|(&nodes, options)| csw_ac_mode(nodes, options, op_solution))
            .collect();
    }

    /// Clears every family's `ac_mode` - the AC pass restores the nonlinear
    /// operating mode after the sweep.
    pub(crate) fn clear_ac_modes(&mut self) {
        self.diodes.ac_mode.iter_mut().for_each(|slot| *slot = None);
        self.mosfets
            .ac_mode
            .iter_mut()
            .for_each(|slot| *slot = None);
        self.bjt0s.ac_mode.iter_mut().for_each(|slot| *slot = None);
        self.bjt1s.ac_mode.iter_mut().for_each(|slot| *slot = None);
        self.jfets.ac_mode.iter_mut().for_each(|slot| *slot = None);
        self.sws.ac_mode.iter_mut().for_each(|slot| *slot = None);
        self.csws.ac_mode.iter_mut().for_each(|slot| *slot = None);
    }
}

/// The per-family device store (Phase 1: growing family by family).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Elements {
    /// The resistor family.
    pub(crate) resistors: ResistorFamily,
    /// Thermal-coupled resistor family.
    pub(crate) thermal_resistors: ThermalResistorFamily,
    /// The diode family.
    pub(crate) diodes: DiodeFamily,
    /// The MOSFET family.
    pub(crate) mosfets: Mos0Family,
    /// The Bjt0 (Ebers-Moll) family.
    pub(crate) bjt0s: Bjt0Family,
    /// The Bjt1 (Gummel-Poon) family.
    pub(crate) bjt1s: Bjt1Family,
    /// The JFET0 family.
    pub(crate) jfets: Jfet0Family,
    /// The voltage-controlled switch family.
    pub(crate) sws: SwFamily,
    /// The current-controlled switch family.
    pub(crate) csws: CswFamily,
    /// The sinusoidal voltage source family.
    pub(crate) vsource_sins: VSourceSinFamily,
    /// The step voltage source family.
    pub(crate) vsource_steps: VSourceStepFamily,
    /// The pulse voltage source family.
    pub(crate) vsource_pulses: VSourcePulseFamily,
    pub(crate) vsource_pwls: VSourcePwlFamily,
    /// The voltage source family (the sweep-mutated value lives here).
    pub(crate) vsources: VSourceFamily,
    /// The current source family.
    pub(crate) isources: ISourceFamily,
    /// The sinusoidal current source family.
    pub(crate) isource_sins: ISourceSinFamily,
    /// The step current source family.
    pub(crate) isource_steps: ISourceStepFamily,
    /// The pulse current source family.
    pub(crate) isource_pulses: ISourcePulseFamily,
    pub(crate) isource_pwls: ISourcePwlFamily,
    /// The gain block family.
    pub(crate) gains: GainFamily,
    /// The summer block family.
    pub(crate) summers: SummerFamily,
    /// The VCVS family.
    pub(crate) vcvss: VCVSFamily,
    /// The VCCS family.
    pub(crate) vccss: VCCSFamily,
    /// The CCCS family.
    pub(crate) cccss: CCCSFamily,
    /// The CCVS family.
    pub(crate) ccvss: CCVSFamily,
    /// The capacitor family (the per-timestep state lives here).
    pub(crate) capacitors: CapacitorFamily,
    /// The inductor family (the per-timestep state lives here).
    pub(crate) inductors: InductorFamily,
    /// The coupled inductor family (the per-timestep state lives here).
    pub(crate) coupled_inductors: CoupledInductorsFamily,
    /// The integrator family (state-free stamps).
    pub(crate) integrators: IntegratorFamily,
    /// Deck-order record of every pattern-contributing element:
    /// `(family, index within the family array)`, in the order the elements
    /// were pushed. Drives [`Elements::push_patterns`] so the sparsity
    /// pattern reaches the solver in the same order the AoS walk produced.
    deck: Vec<(PatternFamily, usize)>,
}

/// Test-only store-side ModelKind classification (D-S3-1, slice 3b-ii).
///
/// The per-family capability kind lives on the store so it survives the
/// `Vec<Element>` deletion in slice 4, at which point `Element::model_kind`
/// (the read-only view's classifier) goes with it. Until then this mirrors
/// that dispatch family-for-family; the coherence test pins it and checks the
/// companion/reactive invariant against the live stamping behaviour.
#[cfg(test)]
impl Elements {
    /// `(family, ModelKind)` for every device family, in store field order.
    pub(crate) const MODEL_KINDS: &[(&'static str, ModelKind)] = &[
        ("resistors", ModelKind::Linear),
        ("diodes", ModelKind::NonlinearReactive),
        ("mosfets", ModelKind::NonlinearReactive),
        ("bjt0s", ModelKind::NonlinearReactive),
        ("bjt1s", ModelKind::NonlinearReactive),
        ("jfets", ModelKind::NonlinearReactive),
        ("sws", ModelKind::Nonlinear),
        ("csws", ModelKind::Nonlinear),
        ("vsources", ModelKind::Linear),
        ("vsource_sins", ModelKind::LinearReactive),
        ("vsource_steps", ModelKind::LinearReactive),
        ("vsource_pulses", ModelKind::LinearReactive),
        ("vsource_pwls", ModelKind::LinearReactive),
        ("isources", ModelKind::Linear),
        ("isource_sins", ModelKind::LinearReactive),
        ("isource_steps", ModelKind::LinearReactive),
        ("isource_pulses", ModelKind::LinearReactive),
        ("isource_pwls", ModelKind::LinearReactive),
        ("gains", ModelKind::Linear),
        ("summers", ModelKind::Linear),
        ("vcvss", ModelKind::Linear),
        ("vccss", ModelKind::Linear),
        ("cccss", ModelKind::Linear),
        ("ccvss", ModelKind::Linear),
        ("capacitors", ModelKind::LinearReactive),
        ("inductors", ModelKind::LinearReactive),
        ("coupled_inductors", ModelKind::LinearReactive),
        ("integrators", ModelKind::LinearReactive),
    ];
}

/// Test-only snapshot of the store's setup-resolved stamp data - the
/// mutual-inductance resolution the regression tests pin.
#[cfg(test)]
pub struct SetupSnapshot {
    /// K elements: `(nodes, (l1, l2, mutual))` per element, with the node
    /// references flattened to variable indices (`None` = ground).
    pub coupled: Vec<([Option<usize>; 4], [Numeric; 3])>,
    /// Whether each inductor is owned by a coupling (it stamps through its
    /// K element only).
    pub inductor_coupled: Vec<bool>,
    /// The resolved control branch variable index per current-controlled
    /// switch (`None` = unresolved).
    pub csw_control: Vec<Option<usize>>,
}

#[cfg(test)]
impl Elements {
    /// Test-only: build a store from a parsed element slice - the
    /// mechanical twin of the frontend push loop. This is NOT the deleted
    /// production adapter (the frontends push at creation since slice 4);
    /// it exists so the tests that construct circuits from bundles keep a
    /// one-line store build.
    pub(crate) fn from_elements(elements: &[Element]) -> Self {
        let mut store = Self::default();
        elements
            .iter()
            .for_each(|element| store.push_element(element));
        store
    }
}

impl Elements {
    /// The names of every device in the store, in family-field order - the
    /// store-side twin of the element name walk (the frontend name
    /// validation and the fixture sweeps read it).
    pub(crate) fn all_names(&self) -> impl Iterator<Item = &Arc<str>> {
        self.resistors
            .names
            .iter()
            .chain(self.diodes.names.iter())
            .chain(self.mosfets.names.iter())
            .chain(self.bjt0s.names.iter())
            .chain(self.bjt1s.names.iter())
            .chain(self.jfets.names.iter())
            .chain(self.sws.names.iter())
            .chain(self.csws.names.iter())
            .chain(self.vsource_sins.names.iter())
            .chain(self.vsource_steps.names.iter())
            .chain(self.vsource_pulses.names.iter())
            .chain(self.vsource_pwls.names.iter())
            .chain(self.vsources.names.iter())
            .chain(self.isources.names.iter())
            .chain(self.isource_sins.names.iter())
            .chain(self.isource_steps.names.iter())
            .chain(self.isource_pulses.names.iter())
            .chain(self.isource_pwls.names.iter())
            .chain(self.gains.names.iter())
            .chain(self.summers.names.iter())
            .chain(self.vcvss.names.iter())
            .chain(self.vccss.names.iter())
            .chain(self.cccss.names.iter())
            .chain(self.ccvss.names.iter())
            .chain(self.capacitors.names.iter())
            .chain(self.inductors.names.iter())
            .chain(self.coupled_inductors.names.iter())
            .chain(self.integrators.names.iter())
    }

    /// Snapshots the setup-resolved K-element data (variable-index form) -
    /// the mutual-inductance resolution the regression tests pin.
    #[cfg(test)]
    pub(crate) fn setup_snapshot(&self) -> SetupSnapshot {
        SetupSnapshot {
            coupled: self
                .coupled_inductors
                .nodes
                .iter()
                .zip(&self.coupled_inductors.inductances)
                .map(|(nodes, inductances)| (nodes.map(node_index), *inductances))
                .collect(),
            inductor_coupled: self.inductors.coupled.clone(),
            csw_control: self
                .csws
                .nodes
                .iter()
                .map(|nodes| node_index(nodes[2]))
                .collect(),
        }
    }
}

impl Elements {
    /// The total device count across all families - the element count the
    /// MCP/network layer reports and the empty-netlist check guards.
    pub(crate) const fn len(&self) -> usize {
        self.resistors.nodes.len()
            + self.diodes.nodes.len()
            + self.mosfets.nodes.len()
            + self.bjt0s.nodes.len()
            + self.bjt1s.nodes.len()
            + self.jfets.nodes.len()
            + self.sws.nodes.len()
            + self.csws.nodes.len()
            + self.vsource_sins.nodes.len()
            + self.vsource_steps.nodes.len()
            + self.vsource_pulses.nodes.len()
            + self.vsource_pwls.nodes.len()
            + self.vsources.nodes.len()
            + self.isources.nodes.len()
            + self.isource_sins.nodes.len()
            + self.isource_steps.nodes.len()
            + self.isource_pulses.nodes.len()
            + self.isource_pwls.nodes.len()
            + self.gains.nodes.len()
            + self.summers.output.len()
            + self.vcvss.nodes.len()
            + self.vccss.nodes.len()
            + self.cccss.nodes.len()
            + self.ccvss.nodes.len()
            + self.capacitors.nodes.len()
            + self.inductors.nodes.len()
            + self.coupled_inductors.nodes.len()
            + self.integrators.nodes.len()
    }

    /// Whether the store holds no devices at all.
    pub(crate) const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether any solution-dependent (nonlinear) family holds a device -
    /// the store-side twin of the `Element::is_nonlinear` walk.
    pub(crate) const fn has_nonlinear(&self) -> bool {
        !self.diodes.nodes.is_empty()
            || !self.mosfets.nodes.is_empty()
            || !self.bjt0s.nodes.is_empty()
            || !self.bjt1s.nodes.is_empty()
            || !self.jfets.nodes.is_empty()
            || !self.sws.nodes.is_empty()
            || !self.csws.nodes.is_empty()
            || !self.thermal_resistors.nodes.is_empty()
    }

    /// Pushes every family's sparsity-pattern positions into `out`.
    ///
    /// Pushes every family's pattern positions into `out`. The `include_bjt1`
    /// switch is retained for callers that want the legacy real-only subset;
    /// both the real and the complex solver patterns include Bjt1. The
    /// per-family logic mirrors each bundle's `stamp_indices`; the
    /// equivalence test pins the store positions against the AoS multisets.
    fn push_patterns(&self, out: &mut Vec<(usize, usize)>, include_bjt1: bool) {
        self.deck
            .iter()
            .filter(|&&(family, _)| include_bjt1 || family != PatternFamily::Bjt1)
            .for_each(|&(family, idx)| self.push_entry(out, family, idx));
    }

    /// Emits the pattern positions of the element `(family, idx)` into `out`,
    /// in the same declaration order the bundle's `stamp_indices` uses. The
    /// per-family logic mirrors each bundle's `stamp_indices`; the ordered
    /// equivalence test pins the store positions against the AoS dispatch.
    fn push_entry(&self, out: &mut Vec<(usize, usize)>, family: PatternFamily, i: usize) {
        match family {
            PatternFamily::Resistor => {
                let [n0, n1] = self.resistors.nodes[i].map(node_index);
                push_two_node(out, n0, n1);
            }
            PatternFamily::ThermalResistor => {
                let [n0, n1] = self.thermal_resistors.nodes[i].map(node_index);
                let t = self.thermal_resistors.thermal[i].map(|n| n.get() as usize - 1);
                push_thermal_resistor_pattern(out, n0, n1, t);
            }
            PatternFamily::Diode => {
                let [a, c] = self.diodes.nodes[i].map(node_index);
                push_two_node(out, a, c);
            }
            PatternFamily::Capacitor => {
                let [n0, n1] = self.capacitors.nodes[i].map(node_index);
                push_two_node(out, n0, n1);
            }
            PatternFamily::Inductor => {
                let [n0, n1] = self.inductors.nodes[i].map(node_index);
                push_two_node(out, n0, n1);
            }
            PatternFamily::Jfet => {
                let terminals = self.jfets.nodes[i].map(node_index);
                push_terminal_pairs(out, &terminals);
            }
            PatternFamily::Mos => {
                // The store keeps MOS nodes as `[g, d, s, b]`, but the bundle's
                // `stamp_indices` declares its terminal pairs in `[d, g, s, b]`
                // order. The pattern must reproduce that exact order (the
                // ordered equivalence test pins it), so reorder here.
                let nodes = self.mosfets.nodes[i];
                let terminals = [nodes[1], nodes[0], nodes[2], nodes[3]].map(node_index);
                push_terminal_pairs(out, &terminals);
            }
            PatternFamily::Bjt0 => {
                let [b, c, e] = self.bjt0s.nodes[i].map(node_index);
                push_bjt0(out, b, c, e);
            }
            PatternFamily::Bjt1 => {
                let terminals = self.bjt1s.nodes[i].map(node_index);
                push_terminal_pairs(out, &terminals);
            }
            PatternFamily::Sw => {
                let [n1, n2, _, _] = self.sws.nodes[i].map(node_index);
                push_switch(out, n1, n2);
            }
            PatternFamily::Csw => {
                let [n1, n2, _] = self.csws.nodes[i].map(node_index);
                push_switch(out, n1, n2);
            }
            PatternFamily::VSource => {
                let branch_idx = branch_index(self.vsources.branch[i]);
                let [n0, n1] = self.vsources.nodes[i].map(node_index);
                push_vsource_branch(out, branch_idx, n0, n1);
            }
            PatternFamily::VSourceSin => {
                let branch_idx = branch_index(self.vsource_sins.branch[i]);
                let [n0, n1] = self.vsource_sins.nodes[i].map(node_index);
                push_vsource_branch(out, branch_idx, n0, n1);
            }
            PatternFamily::VSourceStep => {
                let branch_idx = branch_index(self.vsource_steps.branch[i]);
                let [n0, n1] = self.vsource_steps.nodes[i].map(node_index);
                push_vsource_branch(out, branch_idx, n0, n1);
            }
            PatternFamily::VSourcePulse => {
                let branch_idx = branch_index(self.vsource_pulses.branch[i]);
                let [n0, n1] = self.vsource_pulses.nodes[i].map(node_index);
                push_vsource_branch(out, branch_idx, n0, n1);
            }
            PatternFamily::VSourcePwl => {
                let branch_idx = branch_index(self.vsource_pwls.branch[i]);
                let [n0, n1] = self.vsource_pwls.nodes[i].map(node_index);
                push_vsource_branch(out, branch_idx, n0, n1);
            }
            PatternFamily::Vccs => {
                let [pos, neg, cp, cn] = self.vccss.nodes[i].map(node_index);
                push_vccs(out, pos, neg, cp, cn);
            }
            PatternFamily::Cccs => {
                let [pos, neg, ctrl] = self.cccss.nodes[i].map(node_index);
                push_cccs(out, pos, neg, ctrl);
            }
            PatternFamily::Vcvs => {
                let branch_idx = branch_index(self.vcvss.branch[i]);
                let [pos, neg, cp, cn] = self.vcvss.nodes[i].map(node_index);
                push_vcvs(out, branch_idx, pos, neg, cp, cn);
            }
            PatternFamily::Ccvs => {
                let branch_idx = branch_index(self.ccvss.branch[i]);
                let [pos, neg, ctrl] = self.ccvss.nodes[i].map(node_index);
                push_ccvs(out, branch_idx, pos, neg, ctrl);
            }
            PatternFamily::Gain => {
                let [input, output] = self.gains.nodes[i].map(node_index);
                push_gain(out, input, output);
            }
            PatternFamily::Summer => {
                let output = self.summers.output[i];
                let inputs = &self.summers.inputs[i];
                push_summer(out, output, inputs);
            }
            PatternFamily::Integrator => {
                let [input, output] = self.integrators.nodes[i].map(node_index);
                push_integrator(out, input, output);
            }
            PatternFamily::Coupled => {
                let idxs = self.coupled_inductors.nodes[i].map(node_index);
                let inductances = self.coupled_inductors.inductances[i];
                let entries = coupled_stamp_entries(idxs, inductances, &CompanionCoeffs::dc());
                push_coupled_entries(out, &entries);
            }
        }
    }

    /// Computes the store's real and complex sparsity patterns.
    ///
    /// The complex pattern covers the same families as the real one: Bjt1
    /// has an AC path (hybrid-π plus, with series resistances, the condensed
    /// full 3x3 admittance), so pattern-based solvers must reserve its
    /// terminal cross product in the complex matrix too. Computed once per
    /// simulation - the store-side replacement for the AoS
    /// `get_stamp_indices` walk (slice 3b).
    pub(crate) fn stamp_patterns(
        &self,
        real: &mut Vec<(usize, usize)>,
        cplx: &mut Vec<(usize, usize)>,
    ) {
        self.push_patterns(real, true);
        self.push_patterns(cplx, true);
    }

    /// Resolves the model parameters of every model-carrying device from the
    /// registry - the store-side twin of the `resolve_models!` bundle pass
    /// (slice 1 of the AoS -> SoA producer migration). Each family calls the
    /// free resolution function its bundle method delegates to, so the store
    /// and the bundle resolve identically.
    pub fn resolve_models(&mut self, models: &HashMap<String, ModelParams>) {
        self.diodes
            .model_names
            .iter()
            .zip(self.diodes.options.iter_mut())
            .for_each(|(name, options)| {
                diode_resolve_model(name.as_deref(), models, options);
            });
        self.bjt0s
            .model_names
            .iter()
            .zip(self.bjt0s.options.iter_mut())
            .for_each(|(name, options)| {
                bjt0_resolve_model(name.as_deref(), models, options);
            });
        self.bjt1s
            .model_names
            .iter()
            .zip(self.bjt1s.options.iter_mut())
            .for_each(|(name, options)| {
                bjt1_resolve_model(name.as_deref(), models, options);
            });
        self.bjt1s.refresh_reactive_flags();
        self.jfets
            .model_names
            .iter()
            .zip(self.jfets.options.iter_mut())
            .zip(self.jfets.channels.iter_mut())
            .for_each(|((name, options), channel)| {
                jfet_resolve_model(name.as_deref(), models, options, channel);
            });
        self.jfets.refresh_reactive_free();
        self.mosfets
            .model_names
            .iter()
            .zip(self.mosfets.options.iter_mut())
            .for_each(|(name, options)| {
                mos0_resolve_model(name.as_deref(), models, options);
            });
        self.mosfets.refresh_reactive_free();
        self.sws
            .model_names
            .iter()
            .zip(self.sws.options.iter_mut())
            .for_each(|(name, options)| {
                sw_resolve_model(name.as_deref(), models, options);
            });
        self.csws
            .model_names
            .iter()
            .zip(self.csws.options.iter_mut())
            .for_each(|(name, options)| {
                csw_resolve_model(name.as_deref(), models, options);
            });
    }

    /// Applies the model-parameter temperature scaling to every diode and BJT1.
    /// The store-side twin of the bundle `apply_temperature`.
    pub fn apply_temperature(&mut self, temp: Numeric) {
        self.diodes
            .options
            .iter_mut()
            .for_each(|options| diode_apply_temperature(options, temp));
        self.bjt1s
            .options
            .iter_mut()
            .for_each(|options| crate::models::bjt::bjt1::bjt1_apply_temperature(options, temp));
    }

    /// Sets up the coupled inductors: resolves every K element's node
    /// references and inductances against the store's inductor family and
    /// marks the owned inductors (they stamp through their K element only).
    /// The store-side twin of the bundle setup - preparation dual-writes
    /// both, because the coupling is only known once every element is
    /// parsed.
    pub fn setup_coupled_inductors(&mut self) -> Vec<String> {
        let inductor_map = self.inductors.inductor_map();
        let (errors, owned) = self.coupled_inductors.resolve_against(&inductor_map);
        self.inductors.mark_owned(&owned);
        errors
    }

    /// Resolves the controlling voltage source of every current-controlled
    /// switch to its branch variable's MNA index - the store-side twin of
    /// the bundle setup (preparation dual-writes both). `branch_indices`
    /// maps variable names to indices.
    pub fn setup_switch_control_branches(&mut self, branch_indices: &HashMap<Arc<str>, usize>) {
        self.csws.resolve_control_branches(branch_indices);
    }

    /// Appends one parsed element to its family - the producer-facing entry
    /// point of the store (frontends push elements as they parse them).
    pub fn push_element(&mut self, element: &Element) {
        if let Some(slot) = self.pattern_slot(element) {
            self.deck.push(slot);
        }
        if let Element::Resistor(resistor) = element {
            if resistor.is_thermal() {
                self.thermal_resistors.push(resistor);
            } else {
                self.resistors.push(resistor);
            }
        }
        if let Element::Diode(diode) = element {
            self.diodes.push(diode);
        }
        if let Element::Mos0(mosfet) = element {
            self.mosfets.push(mosfet);
        }
        if let Element::Bjt0(bjt) = element {
            self.bjt0s.push(bjt);
        }
        if let Element::Bjt1(bjt) = element {
            self.bjt1s.push(bjt);
        }
        if let Element::Jfet0(jfet) = element {
            self.jfets.push(jfet);
        }
        if let Element::Sw(sw) = element {
            self.sws.push(sw);
        }
        if let Element::Csw(csw) = element {
            self.csws.push(csw);
        }
        if let Element::VSourceSin(source) = element {
            self.vsource_sins.push(source);
        }
        if let Element::VSourceStep(source) = element {
            self.vsource_steps.push(source);
        }
        if let Element::VSourcePulse(source) = element {
            self.vsource_pulses.push(source);
        }
        if let Element::VSourcePwl(source) = element {
            self.vsource_pwls.push(source);
        }
        if let Element::VSource(source) = element {
            self.vsources.push(source);
        }
        if let Element::ISource(source) = element {
            self.isources.push(source);
        }
        if let Element::ISourceSin(source) = element {
            self.isource_sins.push(source);
        }
        if let Element::ISourceStep(source) = element {
            self.isource_steps.push(source);
        }
        if let Element::ISourcePulse(source) = element {
            self.isource_pulses.push(source);
        }
        if let Element::ISourcePwl(source) = element {
            self.isource_pwls.push(source);
        }
        if let Element::Gain(block) = element {
            self.gains.push(block);
        }
        if let Element::Summer(block) = element {
            self.summers.push(block);
        }
        if let Element::VCVS(source) = element {
            self.vcvss.push(source);
        }
        if let Element::VCCS(source) = element {
            self.vccss.push(source);
        }
        if let Element::CCCS(source) = element {
            self.cccss.push(source);
        }
        if let Element::CCVS(source) = element {
            self.ccvss.push(source);
        }
        if let Element::Capacitor(capacitor) = element {
            self.capacitors.push(capacitor);
        }
        if let Element::Inductor(inductor) = element {
            self.inductors.push(inductor);
        }
        if let Element::CoupledInductors(coupled) = element {
            self.coupled_inductors.push(coupled);
        }
        if let Element::Integrator(integrator) = element {
            self.integrators.push(integrator);
        }
        if let Element::ThermalResistor(r) = element {
            let r2 = crate::models::ResistorBundle::new(
                r.name(),
                r.node0().cloned(),
                r.node1().cloned(),
                r.value(),
            );
            self.resistors.push(&r2);
        }
        if let Element::ThermalCapacitor(c) = element {
            let c2 = crate::models::CapacitorBundle::new(
                c.name(),
                c.node0().cloned(),
                c.node1().cloned(),
                c.value(),
            );
            self.capacitors.push(&c2);
        }
        if let Element::TempSource(ts) = element {
            let v = crate::models::VSourceBundle::new(
                ts.name(),
                ts.branch().clone(),
                ts.node0().cloned(),
                ts.node1().cloned(),
                ts.value(),
                None,
            );
            self.vsources.push(&v);
        }
    }

    /// The `(family, index)` deck slot an element will occupy, or `None` for
    /// the current-source families (they stamp only the right-hand side and
    /// never enter the sparsity pattern). Called before the family push so
    /// the index is the element's position within its family array.
    const fn pattern_slot(&self, element: &Element) -> Option<(PatternFamily, usize)> {
        match element {
            Element::Resistor(r) if r.is_thermal() => Some((
                PatternFamily::ThermalResistor,
                self.thermal_resistors.nodes.len(),
            )),
            Element::Resistor(_) => Some((PatternFamily::Resistor, self.resistors.nodes.len())),
            Element::ThermalResistor(_) => {
                Some((PatternFamily::Resistor, self.resistors.nodes.len()))
            }
            Element::Diode(_) => Some((PatternFamily::Diode, self.diodes.nodes.len())),
            Element::Capacitor(_) | Element::ThermalCapacitor(_) => {
                Some((PatternFamily::Capacitor, self.capacitors.nodes.len()))
            }
            Element::Inductor(_) => Some((PatternFamily::Inductor, self.inductors.nodes.len())),
            Element::Jfet0(_) => Some((PatternFamily::Jfet, self.jfets.nodes.len())),
            Element::Mos0(_) => Some((PatternFamily::Mos, self.mosfets.nodes.len())),
            Element::Bjt0(_) => Some((PatternFamily::Bjt0, self.bjt0s.nodes.len())),
            Element::Bjt1(_) => Some((PatternFamily::Bjt1, self.bjt1s.nodes.len())),
            Element::Sw(_) => Some((PatternFamily::Sw, self.sws.nodes.len())),
            Element::Csw(_) => Some((PatternFamily::Csw, self.csws.nodes.len())),
            Element::VSource(_) | Element::TempSource(_) => {
                Some((PatternFamily::VSource, self.vsources.nodes.len()))
            }
            Element::VSourceSin(_) => {
                Some((PatternFamily::VSourceSin, self.vsource_sins.nodes.len()))
            }
            Element::VSourceStep(_) => {
                Some((PatternFamily::VSourceStep, self.vsource_steps.nodes.len()))
            }
            Element::VSourcePulse(_) => {
                Some((PatternFamily::VSourcePulse, self.vsource_pulses.nodes.len()))
            }
            crate::models::Element::VSourcePwl(_) => {
                Some((PatternFamily::VSourcePwl, self.vsource_pwls.nodes.len()))
            }
            Element::VCCS(_) => Some((PatternFamily::Vccs, self.vccss.nodes.len())),
            Element::CCCS(_) => Some((PatternFamily::Cccs, self.cccss.nodes.len())),
            Element::VCVS(_) => Some((PatternFamily::Vcvs, self.vcvss.nodes.len())),
            Element::CCVS(_) => Some((PatternFamily::Ccvs, self.ccvss.nodes.len())),
            Element::Gain(_) => Some((PatternFamily::Gain, self.gains.nodes.len())),
            Element::Summer(_) => Some((PatternFamily::Summer, self.summers.output.len())),
            Element::Integrator(_) => {
                Some((PatternFamily::Integrator, self.integrators.nodes.len()))
            }
            Element::CoupledInductors(_) => {
                Some((PatternFamily::Coupled, self.coupled_inductors.nodes.len()))
            }
            Element::ISource(_)
            | Element::ISourceSin(_)
            | Element::ISourceStep(_)
            | Element::ISourcePulse(_)
            | Element::ISourcePwl(_) => None,
        }
    }
}

fn push_noise(out: &mut Vec<NoiseContribution>, p: Option<usize>, n: Option<usize>, si: Numeric) {
    out.push(NoiseContribution { p, n, si });
}

fn push_noise_if(
    out: &mut Vec<NoiseContribution>,
    cond: bool,
    p: Option<usize>,
    n: Option<usize>,
    si: Numeric,
) {
    if cond {
        push_noise(out, p, n, si);
    }
}

fn mosfet_gm_noise(beta: Numeric, vov: Numeric, vds: Numeric) -> Numeric {
    if vov <= 0.0 {
        return 0.0;
    }
    if vds.abs() < vov {
        return (beta * vds).abs();
    }
    (beta * vov).abs()
}

fn mosfet_id_noise(beta: Numeric, vov: Numeric, vds: Numeric) -> Numeric {
    if vov <= 0.0 {
        return 0.0;
    }
    if vds.abs() < vov {
        return beta * (0.5 * vds).mul_add(-vds, vov * vds);
    }
    0.5 * beta * vov * vov
}

/// One frequency-independent/dependent noise current source contribution.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoiseContribution {
    /// Positive node index (None = ground).
    pub p: Option<usize>,
    /// Negative node index (None = ground).
    pub n: Option<usize>,
    /// Current noise spectral density (A^2/Hz).
    pub si: Numeric,
}

impl Elements {
    /// Collect noise contributions of all devices into `out` (cleared first).
    pub(crate) fn collect_noise_contributions(
        &self,
        t_k: Numeric,
        freq: Numeric,
        op_voltages: &[Numeric],
        op_solution: &[Numeric],
        out: &mut Vec<NoiseContribution>,
    ) {
        out.clear();
        let four_kt = 4.0 * crate::spot::KB * t_k;
        let two_q = 2.0 * crate::spot::ELE_CHRG;
        let vt = crate::spot::KB * t_k / crate::spot::ELE_CHRG;
        let f = if freq > 0.0 { freq } else { 1.0 };
        let _ = op_solution;

        let node_v = |nr: NodeRef| -> Numeric {
            nr.map(|n| {
                let idx = n.get() as usize - 1;
                op_voltages.get(idx).copied().unwrap_or(0.0)
            })
            .unwrap_or(0.0)
        };

        self.resistors
            .nodes
            .iter()
            .zip(&self.resistors.values)
            .for_each(|(nodes, value)| {
                let g = 1.0 / *value;
                let si = four_kt * g;
                let p = nodes[0].map(|n| n.get() as usize - 1);
                let n = nodes[1].map(|n| n.get() as usize - 1);
                out.push(NoiseContribution { p, n, si });
            });

        self.diodes
            .nodes
            .iter()
            .zip(&self.diodes.options)
            .for_each(|(nodes, options)| {
                let p = nodes[0].map(|n| n.get() as usize - 1);
                let n = nodes[1].map(|n| n.get() as usize - 1);
                let vd = node_v(nodes[0]) - node_v(nodes[1]);
                let nvt = (options.n.max(1e-9)) * vt;
                let id = options.is * (vd / nvt).min(40.0).exp_m1();
                let af = options.af.unwrap_or(1.0);
                let flicker = options.kf.unwrap_or(0.0) * id.abs().powf(af) / f;
                let si = two_q.mul_add(id.abs(), flicker).max(0.0);
                out.push(NoiseContribution { p, n, si });
                let rs = options.rs.unwrap_or(0.0);
                let rs_si = four_kt / rs;
                out.extend((rs > 0.0).then_some(NoiseContribution { p, n, si: rs_si }));
            });

        self.bjt0s
            .nodes
            .iter()
            .zip(&self.bjt0s.options)
            .for_each(|(nodes, options)| {
                let c = nodes[0].map(|n| n.get() as usize - 1);
                let b = nodes[1].map(|n| n.get() as usize - 1);
                let e = nodes[2].map(|n| n.get() as usize - 1);
                let vbe = node_v(nodes[1]) - node_v(nodes[2]);
                let vbc = node_v(nodes[1]) - node_v(nodes[0]);
                let nvt_f = (options.n.max(1e-9)) * vt;
                let nvt_r = (options.nr.max(1e-9)) * vt;
                let exp_be = (vbe / nvt_f).min(40.0).exp_m1();
                let exp_bc = (vbc / nvt_r).min(40.0).exp_m1();
                let exp_f = (vbe / nvt_f).min(40.0).exp();
                let exp_r = (vbc / nvt_r).min(40.0).exp();
                let ic = options.is * (exp_f - exp_r);
                let ib_f = options.is / options.beta.max(1e-30) * exp_be;
                let ib_r = options.is / options.br.max(1e-30) * exp_bc;
                let ib = ib_f + ib_r;
                let af = options.af.unwrap_or(1.0);
                let flicker = options.kf.unwrap_or(0.0) * ib.abs().powf(af) / f;
                let si_ib = two_q.mul_add(ib.abs(), flicker).max(0.0);
                push_noise(out, c, e, (two_q * ic.abs()).max(0.0));
                push_noise(out, b, e, si_ib);
                let rb = options.rb.unwrap_or(0.0);
                let rc = options.rc.unwrap_or(0.0);
                let re = options.re.unwrap_or(0.0);
                push_noise_if(out, rb > 0.0, b, None, four_kt / rb);
                push_noise_if(out, rc > 0.0, c, None, four_kt / rc);
                push_noise_if(out, re > 0.0, e, None, four_kt / re);
            });

        self.bjt1s
            .nodes
            .iter()
            .zip(&self.bjt1s.options)
            .for_each(|(nodes, options)| {
                let c = nodes[0].map(|n| n.get() as usize - 1);
                let b = nodes[1].map(|n| n.get() as usize - 1);
                let e = nodes[2].map(|n| n.get() as usize - 1);
                let vbe = node_v(nodes[1]) - node_v(nodes[2]);
                let vbc = node_v(nodes[1]) - node_v(nodes[0]);
                let nvt_f = (options.n.max(1e-9)) * vt;
                let nvt_r = (options.nr.max(1e-9)) * vt;
                let exp_be = (vbe / nvt_f).min(40.0).exp_m1();
                let exp_bc = (vbc / nvt_r).min(40.0).exp_m1();
                let exp_f = (vbe / nvt_f).min(40.0).exp();
                let exp_r = (vbc / nvt_r).min(40.0).exp();
                let ic = options.is * (exp_f - exp_r);
                let ib_f = options.is / options.beta.max(1e-30) * exp_be;
                let ib_r = options.is / options.br.max(1e-30) * exp_bc;
                let ib = ib_f + ib_r;
                let af = options.af.unwrap_or(1.0);
                let flicker = options.kf.unwrap_or(0.0) * ib.abs().powf(af) / f;
                let si_ib = two_q.mul_add(ib.abs(), flicker).max(0.0);
                push_noise(out, c, e, (two_q * ic.abs()).max(0.0));
                push_noise(out, b, e, si_ib);
                let rb = options.rbm.unwrap_or_else(|| options.rb.unwrap_or(0.0));
                let rb = rb.max(0.0);
                let rc = options.rc.unwrap_or(0.0);
                let re = options.re.unwrap_or(0.0);
                push_noise_if(out, rb > 0.0, b, None, four_kt / rb);
                push_noise_if(out, rc > 0.0, c, None, four_kt / rc);
                push_noise_if(out, re > 0.0, e, None, four_kt / re);
            });

        self.mosfets
            .nodes
            .iter()
            .zip(&self.mosfets.options)
            .for_each(|(nodes, options)| {
                let d = nodes[1].map(|n| n.get() as usize - 1);
                let s = nodes[2].map(|n| n.get() as usize - 1);
                let vd = node_v(nodes[1]);
                let vg = node_v(nodes[0]);
                let vs = node_v(nodes[2]);
                let vgs = vg - vs;
                let vds = vd - vs;
                let beta = options.kp * options.width / options.length.max(1e-9);
                let vov = vgs - options.vt0;
                let gm = mosfet_gm_noise(beta, vov, vds);
                let id = mosfet_id_noise(beta, vov, vds);
                let af = options.af.unwrap_or(1.0);
                let flicker = options.kf.unwrap_or(0.0) * id.abs().powf(af) / f;
                let si = ((8.0 / 3.0) * crate::spot::KB * t_k).mul_add(gm.max(0.0), flicker);
                push_noise(out, d, s, si.max(0.0));
            });

        self.jfets
            .nodes
            .iter()
            .zip(&self.jfets.options)
            .for_each(|(nodes, options)| {
                let d = nodes[0].map(|n| n.get() as usize - 1);
                let s = nodes[2].map(|n| n.get() as usize - 1);
                let vd = node_v(nodes[0]);
                let vg = node_v(nodes[1]);
                let vs = node_v(nodes[2]);
                let vgs = vg - vs;
                let vds = vd - vs;
                let vto = options.vto;
                let beta = options.beta;
                let vgst = vgs - vto;
                let gm = mosfet_gm_noise(beta, vgst, vds);
                let id = mosfet_id_noise(beta, vgst, vds);
                let af = options.af.unwrap_or(1.0);
                let flicker = options.kf.unwrap_or(0.0) * id.abs().powf(af) / f;
                let si = ((8.0 / 3.0) * crate::spot::KB * t_k).mul_add(gm.max(0.0), flicker);
                push_noise(out, d, s, si.max(0.0));
            });

        // Ideal/noiseless by model: capacitors, inductors, coupled inductors,
        // independent V/I sources, and controlled sources (E/G/F/H).
        let _ = (two_q, vt, f);
    }
}
