//! Reactive MNA contributions of the JFET: the small-signal AC model.
//!
//! The frequency-independent part (gm, gds, gate junction conductances)
//! is stamped once per sweep; the gate capacitances are stamped per
//! frequency as susceptances ([`Jfet0Bundle::ac_reactive_triples`]).

use super::super::Jfet0Bundle;
use crate::models::Triples;
use crate::models::jfet::JfetOptions;
use crate::spot::{ComplexNumeric, NUMERIC_PI, Numeric};
use num::Complex;
use num::Zero;

/// The JFET gate junction capacitances at `v_gd` and `v_gs`.
pub fn jfet0_capacitances(
    options: &JfetOptions,
    v_gd: Numeric,
    v_gs: Numeric,
) -> (Numeric, Numeric) {
    (
        junction_capacitance(options, v_gd, options.cgd),
        junction_capacitance(options, v_gs, options.cgs),
    )
}

/// Junction depletion capacitance for a zero-bias capacitance `cjo`.
fn junction_capacitance(options: &JfetOptions, v_junction: Numeric, cjo: Numeric) -> Numeric {
    let pb = options.pb;
    let fc = options.fc;
    let m = 0.5; // Grading coefficient (default for abrupt junction)

    if v_junction < fc * pb {
        // Reverse bias or small forward bias
        cjo / Numeric::powf(1.0 - v_junction / pb, m)
    } else {
        // Large forward bias - linearized
        let cjo_fc = cjo / Numeric::powf(1.0 - fc, m);
        let v_ratio = v_junction / pb;
        cjo_fc * (1.0 - m * (v_ratio - fc) / (1.0 - fc))
    }
}

/// Small-signal parameters for JFET AC analysis.
#[derive(Debug, Clone, PartialEq, PartialOrd, Default)]
pub struct JFETACParams {
    pub gm: Numeric,       // Transconductance
    pub gds: Numeric,      // Output conductance (drain-source)
    pub g_gate_d: Numeric, // Gate-drain junction conductance
    pub g_gate_s: Numeric, // Gate-source junction conductance
    pub c_gate_d: Numeric, // Gate-drain junction capacitance
    pub c_gate_s: Numeric, // Gate-source junction capacitance
}

impl Jfet0Bundle {
    /// Enter AC mode with small-signal parameters from the operating point.
    pub const fn set_ac_mode(&mut self, params: JFETACParams) {
        self.ac_mode = Some(params);
    }

    /// Linearized AC stamps: channel transconductance and gate junctions.
    ///
    /// Uses the stored operating-point parameters; without them the element
    /// is stamped as an unbiased device.
    pub fn ac_triples(&self) -> Triples<ComplexNumeric, 16> {
        let params = self.ac_mode.clone().unwrap_or_default();
        jfet0_ac_triples(self.d_idx(), self.g_idx(), self.s_idx(), &params)
    }

    /// Reactive AC stamps: the gate junction susceptances `jωC` at the
    /// operating point stored in AC mode.
    pub fn ac_reactive_triples(&self, freq: Numeric) -> Triples<ComplexNumeric, 16> {
        let params = self.ac_mode.clone().unwrap_or_default();
        jfet0_ac_reactive_triplets(self.d_idx(), self.g_idx(), self.s_idx(), &params, freq)
    }

    /// Compute the gate junction capacitances at `v_gd` and `v_gs`.
    pub fn capacitances(&self, v_gd: Numeric, v_gs: Numeric) -> (Numeric, Numeric) {
        jfet0_capacitances(&self.options, v_gd, v_gs)
    }
}

/// Linearized AC stamps: channel transconductance and gate junctions.
pub fn jfet0_ac_triples(
    d_idx: Option<usize>,
    g_idx: Option<usize>,
    s_idx: Option<usize>,
    params: &JFETACParams,
) -> Triples<ComplexNumeric, 16> {
    let mut entries = Vec::new();
    push_admittance(
        &mut entries,
        d_idx,
        s_idx,
        Complex::new(params.gds, Numeric::zero()),
    );
    push_transconductance(
        &mut entries,
        d_idx,
        g_idx,
        s_idx,
        Complex::new(params.gm, Numeric::zero()),
    );
    push_admittance(
        &mut entries,
        g_idx,
        d_idx,
        Complex::new(params.g_gate_d, Numeric::zero()),
    );
    push_admittance(
        &mut entries,
        g_idx,
        s_idx,
        Complex::new(params.g_gate_s, Numeric::zero()),
    );
    Triples::new(&entries)
}

/// Reactive AC stamps: the gate junction susceptances `jωC` at the
/// operating point stored in AC mode.
pub fn jfet0_ac_reactive_triplets(
    d_idx: Option<usize>,
    g_idx: Option<usize>,
    s_idx: Option<usize>,
    params: &JFETACParams,
    freq: Numeric,
) -> Triples<ComplexNumeric, 16> {
    let omega = 2.0 * NUMERIC_PI * freq;
    let mut entries = Vec::new();
    push_admittance(
        &mut entries,
        g_idx,
        d_idx,
        Complex::new(Numeric::zero(), omega * params.c_gate_d),
    );
    push_admittance(
        &mut entries,
        g_idx,
        s_idx,
        Complex::new(Numeric::zero(), omega * params.c_gate_s),
    );
    Triples::new(&entries)
}

/// Appends the four entries of an admittance between two nodes.
fn push_admittance(
    entries: &mut Vec<(usize, usize, ComplexNumeric)>,
    node_a: Option<usize>,
    node_b: Option<usize>,
    value: ComplexNumeric,
) {
    match (node_a, node_b) {
        (Some(a), Some(b)) => {
            entries.extend([(a, a, value), (b, b, value), (a, b, -value), (b, a, -value)])
        }
        (Some(a), None) => entries.push((a, a, value)),
        (None, Some(b)) => entries.push((b, b, value)),
        (None, None) => {}
    }
}

/// Appends the four entries of a transconductance source controlled by
/// the gate-source voltage and driving the drain-source current.
fn push_transconductance(
    entries: &mut Vec<(usize, usize, ComplexNumeric)>,
    drain: Option<usize>,
    gate: Option<usize>,
    source: Option<usize>,
    value: ComplexNumeric,
) {
    [
        (drain, gate, value),
        (drain, source, -value),
        (source, gate, -value),
        (source, source, value),
    ]
    .into_iter()
    .filter_map(|(row, column, entry)| Some((row?, column?, entry)))
    .for_each(|entry| entries.push(entry));
}
