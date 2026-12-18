//! Reactive MNA contributions of the MOSFET: the small-signal AC model.
//!
//! The AC stamp is frequency-independent today (gm, gds, gmb) - the junction
//! capacitances are still stamped as part of the nonlinear contribution; a
//! proper `jωC` AC model is tracked in `docs/todo.md`.

use super::{MAX_MOS_TRIPLES, MOSFETACParams, Mos0Bundle};
use crate::models::*;
use num::Complex;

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
        // Body effect: Vth = VTO + GAMMA * (sqrt(PHI - V_BS) - sqrt(PHI))
        let vth = self.options.gamma.map_or(self.options.vt0, |gamma| {
            let phi = self.options.phi;
            let sqrt_phi = phi.sqrt();
            let sqrt_phi_vbs = (phi - v_bs).max(0.01).sqrt();
            gamma.mul_add(sqrt_phi_vbs - sqrt_phi, self.options.vt0)
        });

        let v_overdrive_eff = v_gs - vth;

        // In saturation: g_m = 2*I_D / (V_GS - V_th)
        let gm = if v_overdrive_eff > 0.01 {
            2.0 * i_d / v_overdrive_eff
        } else {
            1e-6 // Cutoff or weak inversion
        };

        // Output conductance (channel length modulation): gds = LAMBDA * I_D
        let gds = self.options.lambda.map_or_else(
            || if v_ds > 0.0 { gm / 100.0 } else { 1e-6 },
            |lambda| if v_ds > 0.0 { lambda * i_d } else { 1e-6 },
        );

        // Body transconductance: gmb = gm * GAMMA / (2 * sqrt(PHI - V_BS))
        let gmb = self.options.gamma.map_or(1e-6, |gamma| {
            let phi = self.options.phi;
            let sqrt_phi_vbs = (phi - v_bs).max(0.01).sqrt();
            gm * gamma / (2.0 * sqrt_phi_vbs)
        });

        MOSFETACParams { gm, gds, gmb }
    }

    /// Small-signal AC parameters at the operating point.
    pub fn ac_params(&self, v_gs: Numeric, v_ds: Numeric, v_bs: Numeric) -> MOSFETACParams {
        let options = self.options();
        let v_overdrive = (v_gs - options.vt0).max(0.0);
        let i_d = options.kp * v_overdrive * v_overdrive;
        self.small_signal_params(v_gs, v_ds, v_bs, i_d)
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
            if let Some(s) = s_idx {
                triples.push((d, s, -gm));
            }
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
        let params = self.ac_mode.as_ref().unwrap_or(&MOSFETACParams {
            gm: 1e-6,
            gds: 1e-6,
            gmb: 1e-6,
        });

        let gm_complex = Complex::new(params.gm, 0.0);
        let gds_complex = Complex::new(params.gds, 0.0);

        // Collect indices
        let (d_idx, s_idx, g_idx) = (self.d_idx(), self.s_idx(), self.g_idx());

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
            // Source grounded or not connected
            if let Some(s) = s_idx {
                triples.push((d, s, -gm_complex));
            }
            triples.push((d, g, gm_complex));
        }

        Triples::new(&triples)
    }
}
