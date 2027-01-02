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

mod common;
mod families;
mod ic;
mod stamping;
mod state;
use common::control_branch_index;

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
impl super::Elements {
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
