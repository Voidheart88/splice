//! Reactive MNA contributions of the Gummel-Poon BJT: the small-signal AC
//! model and the transient capacitance companions.
//!
//! The AC stamp is the hybrid-π linearization of the Gummel-Poon terminal
//! model at the operating point; the stated junction capacitances
//! (`CJE`/`CJC`/`TF`) add their susceptances per frequency and their C/dt
//! companions in transient (2026-12-29).

use super::Bjt1Bundle;
use crate::models::bjt::BJTACParams;
use crate::models::bjt::junction_capacitance;
use crate::spot::{ComplexNumeric, NUMERIC_PI, Numeric};
use num::Complex;
use num::Zero;

/// Small-signal hybrid-π parameters from the Gummel-Poon derivatives.
///
/// The Jacobian entry of the terminal model is the sum of the two
/// junction derivatives, so `gm`/`gpi` combine them and `go` is the
/// (negated) base-collector derivative of the collector current. The
/// PNP sign cancels between voltage and current, as in the terminal
/// model.
pub fn bjt1_ac_params(
    options: &crate::models::bjt::Bjt1Options,
    v_be: Numeric,
    v_bc: Numeric,
    vt: Numeric,
) -> BJTACParams {
    let sign = options.transistor_type.sign();
    let gp = crate::models::bjt::bjt1::nonlinear::evaluate(options, v_be * sign, v_bc * sign, vt);
    // Depletion capacitances at each junction (PNP-normalized voltages)
    // plus the diffusion capacitance of the forward transit time.
    let c_be = junction_capacitance(options.cje, options.vje, options.mje, v_be * sign)
        + options
            .tf
            .map_or_else(Numeric::zero, |tf| tf * gp.d_ic_dvbe);
    let c_bc = junction_capacitance(options.cjc, options.vjc, options.mjc, v_bc * sign);
    BJTACParams {
        gm: gp.d_ic_dvbe + gp.d_ic_dvbc,
        gpi: gp.d_ib_dvbe + gp.d_ib_dvbc,
        go: gp.d_ic_dvbc,
        c_be,
        c_bc,
    }
}

/// True when no junction capacitance parameter is stated, so the
/// capacitance model evaluates to exactly zero (both depletion branches
/// scale `cj0`, and the diffusion term scales `tf`) and the AC susceptance
/// stamping plus the transient capacitance evaluation are dead compute
/// (the compute-savings plan's reactive-free pattern).
pub fn reactive_free(options: &crate::models::bjt::Bjt1Options) -> bool {
    let stated_zero = |cap: Option<Numeric>| cap.is_none_or(|value| value <= 0.0);
    stated_zero(options.cje) && stated_zero(options.cjc) && stated_zero(options.tf)
}

/// Reactive AC stamps: the junction susceptances `jωC` at the operating
/// point stored in AC mode.
pub fn bjt1_ac_reactive_triplets(
    b_idx: Option<usize>,
    c_idx: Option<usize>,
    e_idx: Option<usize>,
    params: &BJTACParams,
    freq: Numeric,
) -> crate::models::triples::Triples<ComplexNumeric, 16> {
    let omega = 2.0 * NUMERIC_PI * freq;
    let susceptance = |c: Numeric| Complex::new(Numeric::zero(), omega * c);

    let mut entries = Vec::new();
    push_admittance(&mut entries, b_idx, e_idx, susceptance(params.c_be));
    push_admittance(&mut entries, b_idx, c_idx, susceptance(params.c_bc));
    crate::models::triples::Triples::new(&entries)
}

/// Adds an admittance between two nodes, accumulating repeated entries.
fn push_admittance(
    entries: &mut Vec<(usize, usize, ComplexNumeric)>,
    node_a: Option<usize>,
    node_b: Option<usize>,
    value: ComplexNumeric,
) {
    match (node_a, node_b) {
        (Some(a), Some(b)) => {
            accumulate(entries, a, a, value);
            accumulate(entries, b, b, value);
            accumulate(entries, a, b, -value);
            accumulate(entries, b, a, -value);
        }
        (Some(a), None) => accumulate(entries, a, a, value),
        (None, Some(b)) => accumulate(entries, b, b, value),
        (None, None) => {}
    }
}

/// Adds `value` to the entry at `(row, col)`, appending it when new.
fn accumulate(
    entries: &mut Vec<(usize, usize, ComplexNumeric)>,
    row: usize,
    col: usize,
    value: ComplexNumeric,
) {
    match entries.iter_mut().find(|(r, c, _)| *r == row && *c == col) {
        Some(entry) => entry.2 += value,
        None => entries.push((row, col, value)),
    }
}

impl Bjt1Bundle {
    /// Set small-signal AC mode parameters
    pub const fn set_ac_mode(&mut self, params: BJTACParams) {
        self.ac_mode = Some(params);
    }

    /// Clear AC mode, returning to nonlinear operation
    pub const fn clear_ac_mode(&mut self) {
        self.ac_mode = None;
    }

    /// Check if the BJT is in AC mode
    pub const fn is_in_ac_mode(&self) -> bool {
        self.ac_mode.is_some()
    }

    /// Small-signal hybrid-π parameters from the Gummel-Poon derivatives.
    ///
    /// The Jacobian entry of the terminal model is the sum of the two
    /// junction derivatives, so `gm`/`gpi` combine them and `go` is the
    /// (negated) base-collector derivative of the collector current. The
    /// PNP sign cancels between voltage and current, as in the terminal
    /// model.
    pub fn ac_params(&self, v_be: Numeric, v_bc: Numeric, vt: Numeric) -> BJTACParams {
        bjt1_ac_params(&self.value, v_be, v_bc, vt)
    }
}
