//! Nonlinear MNA contributions of the JFET.
//!
//! The Shichman-Hodges channel current, its conductances and the gate
//! junction diodes all depend on the solution, so they are evaluated per
//! Newton iteration.

use super::super::Jfet0Bundle;
use crate::models::pairs::Pairs;
use crate::models::pnjlim;
use crate::models::terminal_utils::match_three_terminal;
use crate::models::triples::Triples;
use crate::sim::integration::CompanionCoeffs;
use crate::spot::*;
use num::Zero;

/// JFET evaluation at one bias point: terminal voltages, channel current and
/// gate junction diode terms from a single computation.
#[derive(Debug, Clone, Copy)]
struct JfetEvaluation {
    v_gs: Numeric,
    v_ds: Numeric,
    v_gd: Numeric,
    /// Channel current for the companion model (signed for PJF).
    i_ds: Numeric,
    g_ds: Numeric,
    g_m: Numeric,
    i_gate_d: Numeric,
    g_gate_d: Numeric,
    i_gate_s: Numeric,
    g_gate_s: Numeric,
}

impl Jfet0Bundle {
    /// Evaluates the Shichman-Hodges channel and gate diodes at `x_vec`.
    ///
    /// `vt` is the thermal voltage `k·T/q`.
    fn evaluate(&self, x_vec: &[Numeric], previous: &[Numeric], vt: Numeric) -> JfetEvaluation {
        let at = |idx: Option<usize>, values: &[Numeric]| {
            idx.map_or_else(Numeric::zero, |i| values[i])
        };
        let (d, g, s) = (
            at(self.d_idx(), x_vec),
            at(self.g_idx(), x_vec),
            at(self.s_idx(), x_vec),
        );
        let previous = (
            at(self.d_idx(), previous),
            at(self.g_idx(), previous),
            at(self.s_idx(), previous),
        );
        self.evaluate_at(d, g, s, previous, vt)
    }

    /// Evaluates the channel and gate diodes at explicit terminal voltages.
    fn evaluate_at(
        &self,
        d_voltage: Numeric,
        g_voltage: Numeric,
        s_voltage: Numeric,
        previous: (Numeric, Numeric, Numeric),
        vt: Numeric,
    ) -> JfetEvaluation {
        // Limit the gate junction voltages against the previous iterate.
        let (p_d, p_g, p_s) = previous;
        let n_vt = self.options.n * vt;
        let v_gs = pnjlim(g_voltage - s_voltage, p_g - p_s, n_vt, self.options.is);
        let v_ds = d_voltage - s_voltage;
        let v_gd = pnjlim(g_voltage - d_voltage, p_g - p_d, n_vt, self.options.is);

        let sign = self.channel.sign();
        let vto = self.options.vto;
        let beta = self.options.beta;
        let lambda = self.options.lambda;

        // Effective voltages (normalized for polarity)
        let v_gs_eff = v_gs * sign;
        let v_ds_eff = v_ds * sign;
        let vto_eff = vto * sign;

        // Channel current/conductances (Shichman-Hodges)
        let (i_ds, g_ds, g_m) = if self.is_cutoff(v_gs_eff, vto_eff) {
            (Numeric::zero(), 1e-12, Numeric::zero())
        } else {
            let (i, g, gm) =
                self.channel_current_with_conductances(v_gs_eff, v_ds_eff, beta, lambda, vto_eff);
            (i * sign, g, gm) // Flip current direction for PJF
        };

        // Gate junction diode currents and conductances
        let i_gate_d = self.gate_diode_current(v_gd, vt);
        let g_gate_d = self.gate_diode_conductance(v_gd, vt);
        let i_gate_s = self.gate_diode_current(v_gs, vt);
        let g_gate_s = self.gate_diode_conductance(v_gs, vt);

        JfetEvaluation {
            v_gs,
            v_ds,
            v_gd,
            i_ds,
            g_ds,
            g_m,
            i_gate_d,
            g_gate_d,
            i_gate_s,
            g_gate_s,
        }
    }

    /// Returns the Jacobian and companion-current stamps from one evaluation.
    ///
    /// `vt` is the thermal voltage `k·T/q`.
    pub fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        vt: Numeric,
        _: &CompanionCoeffs,
        previous: &[Numeric],
    ) -> (Triples<Numeric, 16>, Pairs<Numeric, 4>) {
        let eval = self.evaluate(x_vec, previous, vt);
        (self.triples_from(&eval), self.pairs_from(&eval))
    }

    /// Compute DC currents using Shichman-Hodges model
    /// Supports both NJF and PJF with automatic polarity handling
    pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, 4> {
        self.pairs_from(&self.evaluate(x_vec, x_vec, UT))
    }

    /// Companion-current stamps for an evaluated bias point.
    ///
    /// Stamps hold `-Ieq` per row (the BJT convention), so the Newton
    /// residual `A*x - b` equals the terminal current at the bias point:
    /// `Ieq = I(v) - J*v` per contribution.
    fn pairs_from(&self, eval: &JfetEvaluation) -> Pairs<Numeric, 4> {
        let (v_gs, v_ds, v_gd) = (eval.v_gs, eval.v_ds, eval.v_gd);

        // Channel: Ieq = i_ds - g_ds*v_ds - g_m*v_gs.
        let ieq_channel = eval
            .g_m
            .mul_add(-v_gs, eval.g_ds.mul_add(-v_ds, eval.i_ds));
        // Gate diodes: Ieq = i_gate - g_gate*v_junction.
        let ieq_gate_d = eval.g_gate_d.mul_add(-v_gd, eval.i_gate_d);
        let ieq_gate_s = eval.g_gate_s.mul_add(-v_gs, eval.i_gate_s);

        let drain = ieq_gate_d - ieq_channel;
        let gate = -ieq_gate_d - ieq_gate_s;
        let source = ieq_channel + ieq_gate_s;

        match_three_terminal(self.d_idx(), self.g_idx(), self.s_idx())
            .all(move |d, g, s| Pairs::new(&[(d, drain), (g, gate), (s, source)]))
            .first_second(move |d, g| Pairs::new(&[(d, drain), (g, gate)]))
            .first_third(move |d, s| Pairs::new(&[(d, drain), (s, source)]))
            .second_third(move |g, s| Pairs::new(&[(g, gate), (s, source)]))
            .first_only(move |d| Pairs::new(&[(d, drain)]))
            .second_only(move |g| Pairs::new(&[(g, gate)]))
            .third_only(move |s| Pairs::new(&[(s, source)]))
            .none(|| Pairs::new(&[]))
            .build()
    }

    /// Full three-terminal conductance stamp for the JFET.
    ///
    /// The entries are the exact Jacobian of the terminal currents
    /// `I_d = i_ds - i_gd`, `I_g = i_gd + i_gs`, `I_s = -i_ds - i_gs`
    /// (every column sums to zero).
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
            (d, d, g_ds + g_gd),
            (d, g, g_m - g_gd),
            (d, s, -g_ds - g_m),
            (g, d, -g_gd),
            (g, g, g_gd + g_gs),
            (g, s, -g_gs),
            (s, d, -g_ds),
            (s, g, -g_m - g_gs),
            (s, s, g_ds + g_m + g_gs),
        ])
    }

    /// Jacobian entries with the source grounded (drain/gate rows).
    fn drain_gate_stamp(
        d: usize,
        g: usize,
        g_ds: Numeric,
        g_m: Numeric,
        g_gd: Numeric,
        g_gs: Numeric,
    ) -> Triples<Numeric, 16> {
        Triples::new(&[
            (d, d, g_ds + g_gd),
            (d, g, g_m - g_gd),
            (g, d, -g_gd),
            (g, g, g_gd + g_gs),
        ])
    }

    /// Jacobian entries with the gate grounded (drain/source rows).
    fn drain_source_stamp(
        d: usize,
        s: usize,
        g_ds: Numeric,
        g_m: Numeric,
        g_gd: Numeric,
        g_gs: Numeric,
    ) -> Triples<Numeric, 16> {
        Triples::new(&[
            (d, d, g_ds + g_gd),
            (d, s, -g_ds - g_m),
            (s, d, -g_ds),
            (s, s, g_ds + g_m + g_gs),
        ])
    }

    /// Jacobian entries with the drain grounded (gate/source rows).
    fn gate_source_stamp(
        g: usize,
        s: usize,
        g_ds: Numeric,
        g_m: Numeric,
        g_gd: Numeric,
        g_gs: Numeric,
    ) -> Triples<Numeric, 16> {
        Triples::new(&[
            (g, g, g_gd + g_gs),
            (g, s, -g_gs),
            (s, g, -g_m - g_gs),
            (s, s, g_ds + g_m + g_gs),
        ])
    }

    /// Compute conductances for Newton-Raphson
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 16> {
        self.triples_from(&self.evaluate(x_vec, x_vec, UT))
    }

    /// Jacobian stamps for an evaluated bias point.
    fn triples_from(&self, eval: &JfetEvaluation) -> Triples<Numeric, 16> {
        let (g_ds, g_m) = (eval.g_ds, eval.g_m);
        let (g_gd, g_gs) = (eval.g_gate_d, eval.g_gate_s);

        match_three_terminal(self.d_idx(), self.g_idx(), self.s_idx())
            .all(move |d, g, s| Self::full_conductance_stamp(d, g, s, g_ds, g_m, g_gd, g_gs))
            .first_second(move |d, g| Self::drain_gate_stamp(d, g, g_ds, g_m, g_gd, g_gs))
            .first_third(move |d, s| Self::drain_source_stamp(d, s, g_ds, g_m, g_gd, g_gs))
            .second_third(move |g, s| Self::gate_source_stamp(g, s, g_ds, g_m, g_gd, g_gs))
            .first_only(move |d| Triples::new(&[(d, d, g_ds + g_gd)]))
            .second_only(move |g| Triples::new(&[(g, g, g_gd + g_gs)]))
            .third_only(move |s| Triples::new(&[(s, s, g_ds + g_m + g_gs)]))
            .none(|| Triples::new(&[]))
            .build()
    }

    /// Small-signal parameters at the given terminal voltages.
    pub fn small_signal_params(
        &self,
        v_g: Numeric,
        v_d: Numeric,
        v_s: Numeric,
        vt: Numeric,
    ) -> super::JFETACParams {
        let eval = self.evaluate_at(v_d, v_g, v_s, (v_d, v_g, v_s), vt);
        let (c_gate_d, c_gate_s) = self.capacitances(v_g - v_d, v_g - v_s);
        super::JFETACParams {
            gm: eval.g_m,
            gds: eval.g_ds,
            g_gate_d: eval.g_gate_d,
            g_gate_s: eval.g_gate_s,
            c_gate_d,
            c_gate_s,
        }
    }

    /// Small-signal AC parameters at the operating point.
    pub fn ac_params(
        &self,
        v_g: Numeric,
        v_d: Numeric,
        v_s: Numeric,
        temp: Numeric,
    ) -> super::JFETACParams {
        let vt = KB * temp / ELE_CHRG;
        self.small_signal_params(v_g, v_d, v_s, vt)
    }

    /// Check if JFET is in cutoff region
    fn is_cutoff(&self, v_gs_eff: Numeric, vto_eff: Numeric) -> bool {
        // NJF: cutoff when V_GS < V_TO (both negative)
        // PJF: cutoff when V_GS > V_TO (both positive, but flipped)
        v_gs_eff <= vto_eff
    }

    /// Shichman-Hodges channel current with its conductances.
    ///
    /// Returns `(i_ds, g_ds, g_m)`, all including channel-length
    /// modulation, so the Jacobian is the exact derivative of the current.
    fn channel_current_with_conductances(
        &self,
        v_gs_eff: Numeric,
        v_ds_eff: Numeric,
        beta: Numeric,
        lambda: Numeric,
        vto_eff: Numeric,
    ) -> (Numeric, Numeric, Numeric) {
        let v_gs_overdrive = v_gs_eff - vto_eff;
        let v_ds_sat = v_gs_overdrive; // Saturation voltage

        let (i_base, g_ds_base, g_m_base) = if v_ds_eff < v_ds_sat && v_ds_eff > 0.0 {
            // Triode region
            let i_base = beta * v_gs_overdrive.mul_add(v_ds_eff, -(v_ds_eff * v_ds_eff / 2.0));
            (
                i_base,
                beta * (v_gs_overdrive - v_ds_eff),
                beta * v_ds_eff,
            )
        } else {
            // Saturation region
            let i_base = beta / 2.0 * v_gs_overdrive * v_gs_overdrive;
            (i_base, Numeric::zero(), beta * v_gs_overdrive)
        };

        // Channel-length modulation applied to the current and to both
        // conductances consistently.
        let clm = lambda.mul_add(v_ds_eff, 1.0);
        (
            i_base * clm,
            i_base.mul_add(lambda, g_ds_base * clm).max(1e-12),
            g_m_base * clm,
        )
    }

    /// Gate junction diode current
    fn gate_diode_current(&self, v_junction: Numeric, vt: Numeric) -> Numeric {
        let is = self.options.is;
        let n = self.options.n;
        is * (Numeric::exp(v_junction / (n * vt)).min(1e10) - 1.0)
    }

    /// Gate junction diode conductance
    fn gate_diode_conductance(&self, v_junction: Numeric, vt: Numeric) -> Numeric {
        let is = self.options.is;
        let n = self.options.n;
        is / (n * vt) * Numeric::exp(v_junction / (n * vt)).min(1e10)
    }
}

#[cfg(test)]
mod tests;
