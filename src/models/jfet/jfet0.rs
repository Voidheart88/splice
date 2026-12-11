//! JFET DC and AC model implementation
//!
//! Implements the Shichman-Hodges model with:
//! - Triode and saturation regions
//! - Channel-length modulation
//! - Gate junction diode currents
//! - Junction capacitances

use super::Jfet0Bundle;
use crate::models::pairs::Pairs;
use crate::models::terminal_utils::match_three_terminal;
use crate::models::triples::Triples;
use crate::spot::*;
use num::Zero;

const UT: Numeric = 0.026; // Thermal voltage at 300K

impl Jfet0Bundle {
    /// Compute DC currents using Shichman-Hodges model
    /// Supports both NJF and PJF with automatic polarity handling
    pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, 4> {
        let d_voltage = self.d_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let g_voltage = self.g_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let s_voltage = self.s_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);

        let v_gs = g_voltage - s_voltage;
        let v_ds = d_voltage - s_voltage;
        let v_gd = g_voltage - d_voltage;

        let sign = self.channel.sign();
        let vto = self.options.vto;
        let beta = self.options.beta;
        let lambda = self.options.lambda;

        // Effective voltages (normalized for polarity)
        let v_gs_eff = v_gs * sign;
        let v_ds_eff = v_ds * sign;
        let vto_eff = vto * sign;

        // Channel current and conductance (Shichman-Hodges)
        let (i_ds, g_ds) = if self.is_cutoff(v_gs_eff, vto_eff) {
            (0.0, 1e-12)
        } else {
            let (i, g) = self.channel_current(v_gs_eff, v_ds_eff, beta, lambda, vto_eff);
            (i * sign, g) // Flip current direction for PJF
        };

        // Gate junction diode currents and conductances (Newton-Raphson linearization)
        let i_gate_d = self.gate_diode_current(v_gd);
        let g_gate_d = self.gate_diode_conductance(v_gd);
        let i_gate_s = self.gate_diode_current(v_gs);
        let g_gate_s = self.gate_diode_conductance(v_gs);

        // NR companion currents: Ieq = I - G*V
        let ieq_gate_d = g_gate_d.mul_add(-v_gd, i_gate_d);
        let ieq_gate_s = g_gate_s.mul_add(-v_gs, i_gate_s);

        // Channel current NR: Ieq = I_ds - G_ds*V_ds
        let ieq_ds = g_ds.mul_add(-v_ds, i_ds);

        match_three_terminal(self.d_idx(), self.g_idx(), self.s_idx())
            .all(move |d, g, s| {
                Pairs::new(&[(d, ieq_ds), (g, -ieq_gate_d - ieq_gate_s), (s, -ieq_ds)])
            })
            .first_second(move |d, g| Pairs::new(&[(d, ieq_ds), (g, -ieq_gate_d)]))
            .first_third(move |d, s| Pairs::new(&[(d, ieq_ds), (s, -ieq_ds)]))
            .second_third(move |g, s| Pairs::new(&[(g, -ieq_gate_s), (s, Numeric::zero())]))
            .first_only(move |d| Pairs::new(&[(d, ieq_ds)]))
            .second_only(move |g| Pairs::new(&[(g, -ieq_gate_d - ieq_gate_s)]))
            .third_only(move |s| Pairs::new(&[(s, -ieq_ds)]))
            .none(|| Pairs::new(&[]))
            .build()
    }

    /// Full three-terminal conductance stamp for the JFET.
    #[allow(clippy::too_many_arguments)]
    fn full_conductance_stamp(
        d: usize,
        g: usize,
        s: usize,
        g_ds: Numeric,
        g_m: Numeric,
        g_gd: Numeric,
        g_gs: Numeric,
    ) -> Triples<Numeric, 16> {
        Triples::new(&[
            (d, d, g_ds),
            (d, g, -g_m),
            (d, s, -g_ds + g_m),
            (g, d, -g_gd),
            (g, g, g_gd + g_gs),
            (g, s, -g_gs),
            (s, d, -g_ds),
            (s, g, g_m),
            (s, s, g_ds - g_m),
        ])
    }

    /// Compute conductances for Newton-Raphson
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 16> {
        let d_voltage = self.d_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let g_voltage = self.g_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let s_voltage = self.s_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);

        let v_gs = g_voltage - s_voltage;
        let v_ds = d_voltage - s_voltage;
        let v_gd = g_voltage - d_voltage;

        let sign = self.channel.sign();
        let vto = self.options.vto;
        let beta = self.options.beta;
        let lambda = self.options.lambda;

        // Effective voltages
        let v_gs_eff = v_gs * sign;
        let v_ds_eff = v_ds * sign;
        let vto_eff = vto * sign;

        // Channel current and conductances
        let (_, g_ds, g_m, _) = if self.is_cutoff(v_gs_eff, vto_eff) {
            (0.0, 1e-12, 0.0, 0.0)
        } else {
            self.channel_current_with_conductances(v_gs_eff, v_ds_eff, beta, lambda, vto_eff)
        };

        // Gate junction conductances
        let g_gd = self.gate_diode_conductance(v_gd);
        let g_gs = self.gate_diode_conductance(v_gs);

        match_three_terminal(self.d_idx(), self.g_idx(), self.s_idx())
            .all(move |d, g, s| Self::full_conductance_stamp(d, g, s, g_ds, g_m, g_gd, g_gs))
            .first_second(move |d, g| {
                Triples::new(&[(d, d, g_ds), (d, g, -g_m), (g, d, -g_gd), (g, g, g_gd)])
            })
            .first_third(move |d, s| {
                Triples::new(&[(d, d, g_ds), (d, s, -g_ds), (s, d, -g_ds), (s, s, g_ds)])
            })
            .second_third(move |g, s| {
                Triples::new(&[(g, g, g_gs), (g, s, -g_gs), (s, g, -g_gs), (s, s, g_gs)])
            })
            .first_only(move |d| Triples::new(&[(d, d, g_ds)]))
            .second_only(move |g| Triples::new(&[(g, g, g_gd + g_gs)]))
            .third_only(move |s| Triples::new(&[(s, s, Numeric::zero())]))
            .none(|| Triples::new(&[]))
            .build()
    }

    /// Check if JFET is in cutoff region
    fn is_cutoff(&self, v_gs_eff: Numeric, vto_eff: Numeric) -> bool {
        // NJF: cutoff when V_GS < V_TO (both negative)
        // PJF: cutoff when V_GS > V_TO (both positive, but flipped)
        v_gs_eff <= vto_eff
    }

    /// Compute channel current using Shichman-Hodges model
    /// Returns (i_ds, g_ds) - current and output conductance
    fn channel_current(
        &self,
        v_gs_eff: Numeric,
        v_ds_eff: Numeric,
        beta: Numeric,
        lambda: Numeric,
        vto_eff: Numeric,
    ) -> (Numeric, Numeric) {
        let v_gs_overdrive = v_gs_eff - vto_eff;
        let v_ds_sat = v_gs_overdrive; // Saturation voltage

        let (i_ds, g_ds) = if v_ds_eff < v_ds_sat && v_ds_eff > 0.0 {
            // Triode region
            let i_ds = beta * v_gs_overdrive.mul_add(v_ds_eff, -(v_ds_eff * v_ds_eff / 2.0));
            let g_ds = beta * (v_gs_overdrive - v_ds_eff);
            (i_ds, g_ds.max(1e-12))
        } else {
            // Saturation region
            let i_ds = beta / 2.0 * v_gs_overdrive * v_gs_overdrive;
            let i_ds_with_clm = i_ds * lambda.mul_add(v_ds_eff, 1.0);
            let g_ds = lambda * i_ds;
            (i_ds_with_clm, g_ds.max(1e-12))
        };

        (i_ds, g_ds)
    }

    /// Compute channel current and all conductances
    fn channel_current_with_conductances(
        &self,
        v_gs_eff: Numeric,
        v_ds_eff: Numeric,
        beta: Numeric,
        lambda: Numeric,
        vto_eff: Numeric,
    ) -> (Numeric, Numeric, Numeric, Numeric) {
        let v_gs_overdrive = v_gs_eff - vto_eff;
        let v_ds_sat = v_gs_overdrive;

        if v_ds_eff < v_ds_sat && v_ds_eff > 0.0 {
            // Triode region
            let i_ds = beta * v_gs_overdrive.mul_add(v_ds_eff, -(v_ds_eff * v_ds_eff / 2.0));
            let i_ds_with_clm = i_ds * lambda.mul_add(v_ds_eff, 1.0);
            let g_ds = beta * (v_gs_overdrive - v_ds_eff);
            let g_m = beta * v_ds_eff;
            let g_mb = 0.0; // No bulk terminal in JFET
            (i_ds_with_clm, g_ds.max(1e-12), g_m, g_mb)
        } else {
            // Saturation region
            let i_ds = beta / 2.0 * v_gs_overdrive * v_gs_overdrive;
            let i_ds_with_clm = i_ds * lambda.mul_add(v_ds_eff, 1.0);
            let g_m = beta * v_gs_overdrive;
            let g_ds = lambda * i_ds;
            let g_mb = 0.0;
            (i_ds_with_clm, g_ds.max(1e-12), g_m, g_mb)
        }
    }

    /// Gate junction diode current
    fn gate_diode_current(&self, v_junction: Numeric) -> Numeric {
        let is = self.options.is;
        let n = self.options.n;
        is * (Numeric::exp(v_junction / (n * UT)).min(1e10) - 1.0)
    }

    /// Gate junction diode conductance
    fn gate_diode_conductance(&self, v_junction: Numeric) -> Numeric {
        let is = self.options.is;
        let n = self.options.n;
        is / (n * UT) * Numeric::exp(v_junction / (n * UT)).min(1e10)
    }

    /// Compute junction capacitances
    pub fn capacitances(&self, v_gd: Numeric, v_gs: Numeric) -> (Numeric, Numeric) {
        let cgd = self.junction_capacitance(v_gd);
        let cgs = self.junction_capacitance(v_gs);
        (cgd, cgs)
    }

    /// Junction depletion capacitance
    fn junction_capacitance(&self, v_junction: Numeric) -> Numeric {
        let cjo = if v_junction > 0.0 {
            self.options.cgd // Use CGD for gate-drain, CGS for gate-source
        } else {
            self.options.cgs
        };
        let pb = self.options.pb;
        let fc = self.options.fc;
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
}
