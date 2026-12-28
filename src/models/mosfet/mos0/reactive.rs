//! Reactive MNA contributions of the MOSFET: the small-signal AC model.
//!
//! The frequency-independent part (gm, gds, gmb) is stamped once per
//! sweep; the terminal capacitances are stamped per frequency as
//! susceptances ([`Mos0Bundle::ac_reactive_triples`]).

use super::{MAX_MOS_TRIPLES, MOSFETACParams, Mos0Bundle, Mos0Options};
use crate::models::mosfet::mos0::nonlinear::capacitances;
use crate::models::*;
use crate::spot::NUMERIC_PI;
use num::Complex;

/// Small-signal parameters from a given drain current and bias.
pub fn mos0_small_signal_params(
    options: &Mos0Options,
    v_gs: Numeric,
    v_ds: Numeric,
    v_bs: Numeric,
    i_d: Numeric,
) -> MOSFETACParams {
    // Body effect: Vth = VTO + GAMMA * (sqrt(PHI - V_BS) - sqrt(PHI))
    let vth = options.gamma.map_or(options.vt0, |gamma| {
        let phi = options.phi;
        let sqrt_phi = phi.sqrt();
        let sqrt_phi_vbs = (phi - v_bs).max(0.01).sqrt();
        gamma.mul_add(sqrt_phi_vbs - sqrt_phi, options.vt0)
    });

    let v_overdrive_eff = v_gs - vth;

    // In saturation: g_m = 2*I_D / (V_GS - V_th)
    let gm = if v_overdrive_eff > 0.01 {
        2.0 * i_d / v_overdrive_eff
    } else {
        1e-6 // Cutoff or weak inversion
    };

    // Output conductance (channel length modulation): gds = LAMBDA * I_D
    let gds = options.lambda.map_or_else(
        || if v_ds > 0.0 { gm / 100.0 } else { 1e-6 },
        |lambda| if v_ds > 0.0 { lambda * i_d } else { 1e-6 },
    );

    // Body transconductance: gmb = gm * GAMMA / (2 * sqrt(PHI - V_BS))
    let gmb = options.gamma.map_or(1e-6, |gamma| {
        let phi = options.phi;
        let sqrt_phi_vbs = (phi - v_bs).max(0.01).sqrt();
        gm * gamma / (2.0 * sqrt_phi_vbs)
    });

    let (c_gs, c_gd, c_gb, c_bd, c_bs) =
        capacitances(options, v_gs, v_gs - v_ds, v_bs - v_ds, v_bs);
    MOSFETACParams {
        gm,
        gds,
        gmb,
        c_gs,
        c_gd,
        c_gb,
        c_bd,
        c_bs,
    }
}

/// Small-signal AC parameters at the operating point.
pub fn mos0_ac_params(
    options: &Mos0Options,
    v_gs: Numeric,
    v_ds: Numeric,
    v_bs: Numeric,
) -> MOSFETACParams {
    // Same threshold as the nonlinear evaluation (body effect included).
    let vth = options.gamma.map_or(options.vt0, |gamma| {
        let phi = options.phi;
        gamma.mul_add((phi - v_bs).max(0.01).sqrt() - phi.sqrt(), options.vt0)
    });
    let v_overdrive = (v_gs - vth).max(0.0);
    // Saturation square law including channel-length modulation:
    // I_D = KP/2 * (V_GS - V_th)^2 * (1 + LAMBDA*V_DS).
    let clm = options
        .lambda
        .map_or(1.0, |lambda| lambda.mul_add(v_ds, 1.0));
    let i_d = options.kp / 2.0 * v_overdrive * v_overdrive * clm;
    mos0_small_signal_params(options, v_gs, v_ds, v_bs, i_d)
}

/// AC conductance/transconductance triples of the MOSFET small-signal model.
pub fn mos0_ac_triples(
    g_idx: Option<usize>,
    d_idx: Option<usize>,
    s_idx: Option<usize>,
    params: &MOSFETACParams,
) -> Triples<ComplexNumeric, 8> {
    let gm_complex = Complex::new(params.gm, 0.0);
    let gds_complex = Complex::new(params.gds, 0.0);

    let mut triples = Vec::new();

    // Drain-source conductance (gds)
    if let (Some(d), Some(s)) = (d_idx, s_idx) {
        triples.push((d, d, gds_complex));
        triples.push((s, s, gds_complex));
        triples.push((d, s, -gds_complex));
        triples.push((s, d, -gds_complex));
    } else if let Some(d) = d_idx {
        triples.push((d, d, gds_complex));
    } else if let Some(s) = s_idx {
        triples.push((s, s, gds_complex));
    }

    // VCCS from gate-source to drain-source (gm)
    // I_ds = gm * (V_g - V_s)
    // Contributes: +gm to (d,g), -gm to (d,s), -gm to (s,g), +gm to (s,s)
    if let (Some(d), Some(s), Some(g)) = (d_idx, s_idx, g_idx) {
        triples.push((d, g, gm_complex));
        triples.push((d, s, -gm_complex));
        triples.push((s, g, -gm_complex));
        triples.push((s, s, gm_complex));
    } else if let (Some(d), Some(g)) = (d_idx, g_idx) {
        // The all-three case is handled above, so `s` is `None` here.
        triples.push((d, g, gm_complex));
    }

    Triples::new(&triples)
}

/// Reactive AC stamps: the terminal susceptances `jωC` at the operating
/// point stored in AC mode.
pub fn mos0_ac_reactive_triplets(
    b_idx: Option<usize>,
    d_idx: Option<usize>,
    g_idx: Option<usize>,
    s_idx: Option<usize>,
    params: &MOSFETACParams,
    freq: Numeric,
) -> Triples<ComplexNumeric, 16> {
    let omega = 2.0 * NUMERIC_PI * freq;
    let susceptance = |c: Numeric| Complex::new(Numeric::zero(), omega * c);

    let mut entries = Vec::new();
    push_admittance(&mut entries, g_idx, s_idx, susceptance(params.c_gs));
    push_admittance(&mut entries, g_idx, d_idx, susceptance(params.c_gd));
    push_admittance(&mut entries, g_idx, b_idx, susceptance(params.c_gb));
    push_admittance(&mut entries, b_idx, d_idx, susceptance(params.c_bd));
    push_admittance(&mut entries, b_idx, s_idx, susceptance(params.c_bs));
    Triples::new(&entries)
}

/// Adds an admittance between two nodes, accumulating repeated entries
/// (the five capacitances share terminal pairs; the capacity is 16).
fn push_admittance(
    entries: &mut Vec<(usize, usize, ComplexNumeric)>,
    node_a: Option<usize>,
    node_b: Option<usize>,
    value: ComplexNumeric,
) {
    match (node_a, node_b) {
        (Some(a), Some(b)) => accumulate_entries(
            entries,
            &[(a, a, value), (b, b, value), (a, b, -value), (b, a, -value)],
        ),
        (Some(a), None) => accumulate(entries, a, a, value),
        (None, Some(b)) => accumulate(entries, b, b, value),
        (None, None) => {}
    }
}

/// Adds each entry of one admittance, accumulating repeated positions.
fn accumulate_entries(
    entries: &mut Vec<(usize, usize, ComplexNumeric)>,
    pairs: &[(usize, usize, ComplexNumeric)],
) {
    pairs
        .iter()
        .for_each(|&(row, col, entry)| accumulate(entries, row, col, entry));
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

impl Mos0Bundle {
    /// Set small-signal AC mode parameters
    pub const fn set_ac_mode(&mut self, params: MOSFETACParams) {
        self.ac_mode = Some(params);
    }

    /// Clear AC mode, return to nonlinear mode
    pub const fn clear_ac_mode(&mut self) {
        self.ac_mode = None;
    }

    /// Check if in AC mode
    pub const fn is_in_ac_mode(&self) -> bool {
        self.ac_mode.is_some()
    }

    /// Compute small-signal parameters at operating point.
    ///
    /// The body-source voltage is part of the call signature but the
    /// simplified model uses a constant body transconductance.
    pub fn small_signal_params(
        &self,
        v_gs: Numeric,
        v_ds: Numeric,
        v_bs: Numeric,
        i_d: Numeric,
    ) -> MOSFETACParams {
        mos0_small_signal_params(&self.options, v_gs, v_ds, v_bs, i_d)
    }

    /// Small-signal AC parameters at the operating point.
    pub fn ac_params(&self, v_gs: Numeric, v_ds: Numeric, v_bs: Numeric) -> MOSFETACParams {
        mos0_ac_params(&self.options, v_gs, v_ds, v_bs)
    }

    /// Returns AC triples for small-signal analysis (Numeric version).
    /// Models the MOSFET as:
    /// - Drain-source conductance gds
    /// - VCCS from gate-source to drain-source with transconductance gm
    pub(super) fn ac_triples_numeric(
        &self,
        params: &MOSFETACParams,
    ) -> Triples<Numeric, MAX_MOS_TRIPLES> {
        let gds = params.gds;
        let gm = params.gm;

        let (d_idx, s_idx, g_idx) = (self.d_idx(), self.s_idx(), self.g_idx());

        let mut triples = Vec::new();

        // Drain-source conductance (gds)
        if let (Some(d), Some(s)) = (d_idx, s_idx) {
            triples.push((d, d, gds));
            triples.push((s, s, gds));
            triples.push((d, s, -gds));
            triples.push((s, d, -gds));
        } else if let Some(d) = d_idx {
            triples.push((d, d, gds));
        } else if let Some(s) = s_idx {
            triples.push((s, s, gds));
        }

        // VCCS from gate-source to drain-source (gm)
        // I_ds = gm * (V_g - V_s)
        // Contributes: +gm to (d,g), -gm to (d,s), -gm to (s,g), +gm to (s,s)
        if let (Some(d), Some(s), Some(g)) = (d_idx, s_idx, g_idx) {
            triples.push((d, g, gm));
            triples.push((d, s, -gm));
            triples.push((s, g, -gm));
            triples.push((s, s, gm));
        } else if let (Some(d), Some(g)) = (d_idx, g_idx) {
            // The all-three case is handled above, so `s` is `None` here.
            triples.push((d, g, gm));
        }

        Triples::new(&triples)
    }

    /// Returns AC triples for small-signal analysis.
    /// Models the MOSFET as:
    /// - Drain-source conductance gds
    /// - VCCS from gate-source to drain-source with transconductance gm
    ///
    /// Capacity 8: the gds block stamps up to 4 entries and the gm block
    /// up to 4 more when all of drain, source and gate are connected.
    pub fn ac_triples(&self) -> Triples<ComplexNumeric, 8> {
        // Use stored AC parameters if available, otherwise compute from default operating point
        let fallback = MOSFETACParams {
            gm: 1e-6,
            gds: 1e-6,
            gmb: 1e-6,
            ..MOSFETACParams::default()
        };
        let params = self.ac_mode.as_ref().unwrap_or(&fallback);
        mos0_ac_triples(self.g_idx(), self.d_idx(), self.s_idx(), params)
    }

    /// Reactive AC stamps: the terminal susceptances `jωC` at the operating
    /// point stored in AC mode.
    pub fn ac_reactive_triples(&self, freq: Numeric) -> Triples<ComplexNumeric, 16> {
        let params = self.ac_mode.clone().unwrap_or_default();
        mos0_ac_reactive_triplets(
            self.b_idx(),
            self.d_idx(),
            self.g_idx(),
            self.s_idx(),
            &params,
            freq,
        )
    }
}

#[cfg(test)]
mod tests;
