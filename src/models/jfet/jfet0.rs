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
use num::{Complex, Zero};

/// Small-signal parameters for JFET AC analysis.
#[derive(Debug, Clone, PartialEq, PartialOrd, Default)]
pub struct JFETACParams {
    pub gm: Numeric,      // Transconductance
    pub gds: Numeric,     // Output conductance (drain-source)
    pub g_gate_d: Numeric, // Gate-drain junction conductance
    pub g_gate_s: Numeric, // Gate-source junction conductance
}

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
    fn evaluate(&self, x_vec: &[Numeric], vt: Numeric) -> JfetEvaluation {
        let d_voltage = self.d_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let g_voltage = self.g_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let s_voltage = self.s_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        self.evaluate_at(d_voltage, g_voltage, s_voltage, vt)
    }

    /// Evaluates the channel and gate diodes at explicit terminal voltages.
    fn evaluate_at(
        &self,
        d_voltage: Numeric,
        g_voltage: Numeric,
        s_voltage: Numeric,
        vt: Numeric,
    ) -> JfetEvaluation {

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

        // Channel current/conductances (Shichman-Hodges)
        let (i_ds, g_ds, g_m) = if self.is_cutoff(v_gs_eff, vto_eff) {
            (Numeric::zero(), 1e-12, Numeric::zero())
        } else {
            let (i, g) = self.channel_current(v_gs_eff, v_ds_eff, beta, lambda, vto_eff);
            let (_, _, gm, _) =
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
    ) -> (Triples<Numeric, 16>, Pairs<Numeric, 4>) {
        let eval = self.evaluate(x_vec, vt);
        (self.triples_from(&eval), self.pairs_from(&eval))
    }

    /// Compute DC currents using Shichman-Hodges model
    /// Supports both NJF and PJF with automatic polarity handling
    pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, 4> {
        self.pairs_from(&self.evaluate(x_vec, UT))
    }

    /// Companion-current stamps for an evaluated bias point.
    fn pairs_from(&self, eval: &JfetEvaluation) -> Pairs<Numeric, 4> {
        let (v_gs, v_ds) = (eval.v_gs, eval.v_ds);
        let (i_ds, g_ds) = (eval.i_ds, eval.g_ds);

        // NR companion currents: Ieq = I - G*V
        let ieq_gate_d = eval.g_gate_d.mul_add(-eval.v_gd, eval.i_gate_d);
        let ieq_gate_s = eval.g_gate_s.mul_add(-v_gs, eval.i_gate_s);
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
        self.triples_from(&self.evaluate(x_vec, UT))
    }

    /// Jacobian stamps for an evaluated bias point.
    fn triples_from(&self, eval: &JfetEvaluation) -> Triples<Numeric, 16> {
        let (g_ds, g_m) = (eval.g_ds, eval.g_m);
        let (g_gd, g_gs) = (eval.g_gate_d, eval.g_gate_s);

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

    /// Small-signal parameters at the given terminal voltages.
    pub fn small_signal_params(
        &self,
        v_g: Numeric,
        v_d: Numeric,
        v_s: Numeric,
        vt: Numeric,
    ) -> JFETACParams {
        let eval = self.evaluate_at(v_d, v_g, v_s, vt);
        JFETACParams {
            gm: eval.g_m,
            gds: eval.g_ds,
            g_gate_d: eval.g_gate_d,
            g_gate_s: eval.g_gate_s,
        }
    }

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
        let mut entries = Vec::new();
        let (d, g, s) = (self.d_idx(), self.g_idx(), self.s_idx());
        Self::push_admittance(&mut entries, d, s, Complex::new(params.gds, Numeric::zero()));
        Self::push_transconductance(&mut entries, d, g, s, Complex::new(params.gm, Numeric::zero()));
        Self::push_admittance(
            &mut entries,
            g,
            d,
            Complex::new(params.g_gate_d, Numeric::zero()),
        );
        Self::push_admittance(
            &mut entries,
            g,
            s,
            Complex::new(params.g_gate_s, Numeric::zero()),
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
            (Some(a), Some(b)) => entries.extend([
                (a, a, value),
                (b, b, value),
                (a, b, -value),
                (b, a, -value),
            ]),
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
