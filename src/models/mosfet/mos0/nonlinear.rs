//! Nonlinear MNA contributions of the MOSFET.
//!
//! The channel current and conductances, the body transconductance and the
//! junction capacitances depend on the solution, so they are evaluated per
//! Newton iteration.

use super::{MAX_MOS_PAIRS, MAX_MOS_TRIPLES, Mos0Bundle, Mos0Options};
use crate::models::*;
use crate::sim::integration::CompanionCoeffs;
use crate::spot::*;
use num::Zero;

/// MOSFET evaluation at one bias point: terminal voltages and channel
/// current/conductances from a single LEVEL-dependent computation.
#[derive(Debug, Clone, Copy)]
struct MosEvaluation {
    g_voltage: Numeric,
    s_voltage: Numeric,
    d_voltage: Numeric,
    b_voltage: Numeric,
    v_gs: Numeric,
    v_bs: Numeric,
    v_gd: Numeric,
    v_bd: Numeric,
    i_ds: Numeric,
    g_ds: Numeric,
    g_m: Numeric,
    g_mb: Numeric,
}

/// MOSFET junction capacitance with depletion model.
///
/// C_j(V) = C_j0 / (1 - V/PB)^MJ
///
/// where:
/// - C_j0: Zero-bias junction capacitance
/// - PB: Built-in potential
/// - MJ: Grading coefficient
/// - V: Junction voltage (reverse bias positive)
fn junction_capacitance(v_junction: Numeric, cj0: Numeric, pb: Numeric, mj: Numeric) -> Numeric {
    if cj0 <= 0.0 {
        return 0.0;
    }

    // Limit voltage to avoid singularity. `v_limited <= 0.9·pb` keeps the
    // factor >= 0.1, so no near-breakdown cap is reachable.
    let v_limited = v_junction.min(pb * 0.9);
    let factor = 1.0 - v_limited / pb;
    cj0 / factor.powf(mj)
}

/// MOSFET overlap capacitance (gate-source/drain).
///
/// C_overlap = CGSO × W (or CGDO × W)
/// where W is the channel width (assumed 1.0 if not specified)
fn overlap_capacitance(cg_per_meter: Option<Numeric>, width: Numeric) -> Numeric {
    cg_per_meter.map_or(0.0, |cg| cg * width)
}

impl Mos0Bundle {
    /// Compute MOSFET terminal capacitances at operating point.
    ///
    /// Returns (Cgs, Cgd, Cgb, Cbd, Cbs) including:
    /// - Overlap capacitances (CGSO, CGDO, CGBO)
    /// - Junction capacitances (CBD, CBS)
    /// - Intrinsic capacitances (from channel charge)
    pub fn capacitances(
        &self,
        v_gs: Numeric,
        v_gd: Numeric,
        v_bd: Numeric,
        v_bs: Numeric,
    ) -> (Numeric, Numeric, Numeric, Numeric, Numeric) {
        let opts = &self.options;

        // Overlap capacitances (assume W=1.0m for now)
        let cgs_overlap = overlap_capacitance(opts.cgso, 1.0);
        let cgd_overlap = overlap_capacitance(opts.cgdo, 1.0);
        let cgb_overlap = overlap_capacitance(opts.cgbo, 1.0);

        // Junction capacitances
        let sign = opts.channel.sign();
        let cbd = opts.cbd.map_or(0.0, |cj0| {
            junction_capacitance(v_bd * sign, cj0, opts.pb, opts.mj)
        });
        let cbs = opts.cbs.map_or(0.0, |cj0| {
            junction_capacitance(v_bs * sign, cj0, opts.pb, opts.mj)
        });

        // Intrinsic channel capacitances (Meyer model): they need the oxide
        // capacitance, known only with a gate oxide thickness.
        let (cgs_intrinsic, cgd_intrinsic, cgb_intrinsic) =
            self.intrinsic_capacitances(v_gs, v_gd, v_bs);

        // Total capacitances
        let cgs = cgs_overlap + cgs_intrinsic;
        let cgd = cgd_overlap + cgd_intrinsic;
        let cgb = cgb_overlap + cgb_intrinsic;

        (cgs, cgd, cgb, cbd, cbs)
    }

    /// Intrinsic channel capacitances (Meyer model) at the given bias.
    ///
    /// Zero without a gate oxide thickness; the regions follow the square law.
    fn intrinsic_capacitances(
        &self,
        v_gs: Numeric,
        v_gd: Numeric,
        v_bs: Numeric,
    ) -> (Numeric, Numeric, Numeric) {
        let opts = &self.options;
        let Some(tox) = opts.tox else {
            return (Numeric::zero(), Numeric::zero(), Numeric::zero());
        };
        let c_gate = EPS_OX / tox * opts.width * opts.length;
        let sign = opts.channel.sign();
        let v_th = opts.gamma.map_or(opts.vt0, |gamma| {
            let phi = opts.phi;
            gamma.mul_add((phi - v_bs).max(0.01).sqrt() - phi.sqrt(), opts.vt0)
        });
        let v_ov = (v_gs - v_th) * sign;
        let v_ds = (v_gs - v_gd) * sign;
        if v_ov <= 0.0 {
            // Cutoff: the channel is gone, the gate sees the bulk.
            (Numeric::zero(), Numeric::zero(), c_gate)
        } else if v_ds > 0.0 && v_ds < v_ov {
            // Triode: symmetric channel.
            (c_gate / 2.0, c_gate / 2.0, Numeric::zero())
        } else {
            // Saturation: the channel is pinched off at the drain.
            (2.0 * c_gate / 3.0, Numeric::zero(), Numeric::zero())
        }
    }

    /// Returns a reference to the triples representing matrix A.
    /// Implements complete MOSFET model with LEVEL switching and capacitance stamping.
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, MAX_MOS_TRIPLES> {
        // Check AC mode first
        if let Some(params) = &self.ac_mode {
            return self.ac_triples_numeric(params);
        }

        self.triples_from(&self.evaluate(x_vec), &CompanionCoeffs::dc(), UT)
    }

    /// Series drain/source degeneration: with `rds > 0`, the channel
    /// conductances shrink by `1 / (1 + rds * g_ds)` while the current
    /// keeps its value (the voltage drop moves into the resistors).
    fn rds_degenerate(
        i_ds: Numeric,
        g_ds: Numeric,
        g_m: Numeric,
        rds: Numeric,
    ) -> (Numeric, Numeric, Numeric) {
        let factor = 1.0 / rds.mul_add(g_ds, 1.0);
        (i_ds * factor, g_ds * factor, g_m * factor)
    }

    /// Evaluates channel and junction voltages at the solution `x_vec`.
    fn evaluate(&self, x_vec: &[Numeric]) -> MosEvaluation {
        let opts = &self.options;
        let level = opts.level as i32;

        let g_voltage = self.g_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let s_voltage = self.s_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let d_voltage = self.d_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let b_voltage = self.b_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);

        let v_gs = g_voltage - s_voltage;
        let v_ds = d_voltage - s_voltage;
        let v_bs = b_voltage - s_voltage;
        let v_gd = g_voltage - d_voltage;
        let v_bd = b_voltage - d_voltage;

        // Threshold voltage with body effect
        let vth = opts.gamma.map_or(opts.vt0, |gamma| {
            let phi = opts.phi;
            let sqrt_phi = phi.sqrt();
            let sqrt_phi_vbs = (phi - v_bs).max(0.01).sqrt();
            gamma.mul_add(sqrt_phi_vbs - sqrt_phi, opts.vt0)
        });

        let v_gs_eff = v_gs - vth;
        let kp = opts.effective_kp();
        let lambda = opts.lambda.unwrap_or(0.0);

        // LEVEL-dependent channel current and conductances
        let (i_ds, g_ds, g_m, g_mb) = match level {
            1 => self.level1_current(v_gs_eff, v_ds, kp, lambda),
            2 => self.level2_current(v_gs_eff, v_ds, v_bs, kp, lambda, opts),
            3 => self.level3_current(v_gs_eff, v_ds, v_bs, kp, lambda, opts),
            _ => self.level1_current(v_gs_eff, v_ds, kp, lambda),
        };

        // Series drain/source resistance divides the channel conductances.
        let (i_ds, g_ds, g_m) = opts
            .rds
            .filter(|&rds| rds > Numeric::zero())
            .map_or((i_ds, g_ds, g_m), |rds| {
                Self::rds_degenerate(i_ds, g_ds, g_m, rds)
            });

        MosEvaluation {
            g_voltage,
            s_voltage,
            d_voltage,
            b_voltage,
            v_gs,
            v_bs,
            v_gd,
            v_bd,
            i_ds,
            g_ds,
            g_m,
            g_mb,
        }
    }

    /// Returns the Jacobian and companion-current stamps from one evaluation.
    ///
    /// In AC mode only the small-signal Jacobian is meaningful, so the pairs
    /// are empty. `vt` is the thermal voltage `k·T/q`.
    pub fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        vt: Numeric,
        coeffs: &CompanionCoeffs,
        previous: &[Numeric],
    ) -> (
        Triples<Numeric, MAX_MOS_TRIPLES>,
        Pairs<Numeric, MAX_MOS_PAIRS>,
    ) {
        if let Some(params) = &self.ac_mode {
            return (self.ac_triples_numeric(params), Pairs::new(&[]));
        }
        let eval = self.evaluate(x_vec);
        (
            self.triples_from(&eval, coeffs, vt),
            self.pairs_from(&eval, vt, coeffs, previous),
        )
    }

    /// Builds the Jacobian stamps for an evaluated bias point.
    ///
    /// The junction and overlap capacitances belong to the reactive
    /// contribution: in the DC operating point they are open, so they are
    /// skipped there. The transient C/dt companion and the AC susceptance
    /// are tracked in `docs/todo.md`.
    fn triples_from(
        &self,
        eval: &MosEvaluation,
        coeffs: &CompanionCoeffs,
        vt: Numeric,
    ) -> Triples<Numeric, MAX_MOS_TRIPLES> {
        let (g_ds, g_m, g_mb) = (eval.g_ds, eval.g_m, eval.g_mb);

        let (cgs, cgd, cgb, cbd, cbs) = if coeffs.is_dc() {
            (
                Numeric::zero(),
                Numeric::zero(),
                Numeric::zero(),
                Numeric::zero(),
                Numeric::zero(),
            )
        } else {
            let (cgs, cgd, cgb, cbd, cbs) =
                self.capacitances(eval.v_gs, eval.v_gd, eval.v_bd, eval.v_bs);
            let admittance = |c: Numeric| coeffs.capacitor_conductance(c);
            (
                admittance(cgs),
                admittance(cgd),
                admittance(cgb),
                admittance(cbd),
                admittance(cbs),
            )
        };

        // Build triples matrix (fixed capacity: no hot-loop allocation)
        let mut entries = [(0usize, 0usize, Numeric::zero()); MAX_MOS_TRIPLES];
        let mut n = 0usize;
        let mut push = |row: usize, col: usize, value: Numeric| {
            entries[n] = (row, col, value);
            n += 1;
        };

        // Channel conductances: the drain row always keeps its terms (the
        // companion current includes them even when the source is grounded);
        // the source row exists only when the source has an index.
        if let Some(d) = self.d_idx() {
            push(d, d, g_ds);
            if let Some(g) = self.g_idx() {
                push(d, g, g_m);
            }
            if let Some(b) = self.b_idx() {
                push(d, b, g_mb);
            }
            if let Some(s) = self.s_idx() {
                push(d, s, -g_ds - g_m - g_mb);
            }
        }
        if let Some(s) = self.s_idx() {
            if let Some(d) = self.d_idx() {
                push(s, d, -g_ds);
            }
            push(s, s, g_ds + g_m + g_mb);
            if let Some(g) = self.g_idx() {
                push(s, g, -g_m);
            }
            if let Some(b) = self.b_idx() {
                push(s, b, -g_mb);
            }
        }

        // Bulk junction diodes: same positions as their companion currents
        // (`pairs_from` stamps -Ieq on the drain/source and +Ieq on the bulk).
        let is = self.options.is.unwrap_or(1e-14);
        let sign = self.options.channel.sign();
        let junction_conductance = |v: Numeric| {
            if is > 0.0 && v > -5.0 * vt {
                let (_, derivative) = limited_exp_with_derivative(v / vt);
                (is / vt) * derivative
            } else {
                Numeric::zero()
            }
        };
        let (g_bd, g_bs) = (
            junction_conductance(eval.v_bd * sign),
            junction_conductance(eval.v_bs * sign),
        );
        if let (Some(d), Some(b)) = (self.d_idx(), self.b_idx()) {
            push(d, d, g_bd);
            push(b, b, g_bd);
            push(d, b, -g_bd);
            push(b, d, -g_bd);
        }
        if let (Some(s), Some(b)) = (self.s_idx(), self.b_idx()) {
            push(s, s, g_bs);
            push(b, b, g_bs);
            push(s, b, -g_bs);
            push(b, s, -g_bs);
        }

        // Capacitance stamping: each capacitance is an admittance between
        // its terminals; a grounded terminal keeps the diagonal entry.
        push_capacitance(&mut push, self.g_idx(), self.s_idx(), cgs);
        push_capacitance(&mut push, self.g_idx(), self.d_idx(), cgd);
        push_capacitance(&mut push, self.g_idx(), self.b_idx(), cgb);
        push_capacitance(&mut push, self.b_idx(), self.d_idx(), cbd);
        push_capacitance(&mut push, self.b_idx(), self.s_idx(), cbs);

        Triples::new(&entries[..n])
    }

    /// Smooth Shichman-Hodges channel current and conductances.
    ///
    /// The drain-source voltage is soft-clamped to the overdrive voltage
    /// (`min(v_ds, v_ov)` spread over a small window), so the
    /// triode/saturation transition is smooth in the current *and* its
    /// derivatives - the Jacobian cannot suddenly collapse at the boundary
    /// and Newton does not flip regions every iteration.
    ///
    /// Returns `(i_ds, g_ds, g_m)` for normalized (positive) voltages.
    fn channel_equation(
        v_ov: Numeric,
        v_ds: Numeric,
        kp: Numeric,
        lambda: Numeric,
    ) -> (Numeric, Numeric, Numeric) {
        let delta = (0.05 * v_ov).max(1e-3);
        let delta_prime: Numeric = if 0.05 * v_ov > 1e-3 { 0.05 } else { 0.0 };
        let u = (v_ov - v_ds) / delta;
        // Sigmoid and softplus of u, overflow-safe.
        let (sigma, softplus) = if u > 30.0 {
            (1.0, u)
        } else {
            let exp = Numeric::exp(u);
            (exp / (1.0 + exp), exp.ln_1p())
        };
        let v_ds_eff = delta.mul_add(-softplus, v_ov);
        let clm = lambda.mul_add(v_ds, 1.0);
        let base = kp * v_ov.mul_add(v_ds_eff, -(v_ds_eff * v_ds_eff / 2.0));

        let i_ds = base * clm;
        let g_ds = (kp * (v_ov - v_ds_eff) * sigma).mul_add(clm, base * lambda);
        // d(v_ds_eff)/d(v_ov) includes the smoothing width's own dependence.
        let d_vdse_d_ov = delta_prime.mul_add(sigma.mul_add(u, -softplus), 1.0 - sigma);
        let g_m = kp * ((v_ov - v_ds_eff).mul_add(d_vdse_d_ov, v_ds_eff)) * clm;
        (i_ds, g_ds, g_m)
    }

    /// LEVEL=1: Shichman-Hodges square-law model
    /// Supports both NMOS (channel=+1) and PMOS (channel=-1)
    fn level1_current(
        &self,
        v_gs_eff: Numeric,
        v_ds: Numeric,
        kp: Numeric,
        lambda: Numeric,
    ) -> (Numeric, Numeric, Numeric, Numeric) {
        let sign = self.options.channel.sign();
        let v_ov = v_gs_eff * sign; // For PMOS: V_GS_eff becomes positive when ON

        if v_ov <= 0.0 {
            // Cutoff
            return (0.0, 1e-12, 1e-12, 1e-12);
        }

        let v_ds_abs = (v_ds * sign).max(0.0); // For PMOS: V_DS is typically negative
        let (i_ds, g_ds, g_m) = Self::channel_equation(v_ov, v_ds_abs, kp, lambda);

        // Current direction flipped for PMOS; body transconductance is zero (LEVEL=1)
        (i_ds * sign, g_ds.max(1e-12), g_m.max(1e-12), 1e-12)
    }

    /// LEVEL=2: Grove-Frohman model with bulk effect
    /// Supports both NMOS and PMOS
    fn level2_current(
        &self,
        v_gs_eff: Numeric,
        v_ds: Numeric,
        v_bs: Numeric,
        kp: Numeric,
        lambda: Numeric,
        opts: &Mos0Options,
    ) -> (Numeric, Numeric, Numeric, Numeric) {
        let sign = self.options.channel.sign();
        let v_ov = v_gs_eff * sign;
        let v_ds_abs = (v_ds * sign).max(0.0);
        let v_bs_abs = v_bs * sign;

        if v_ov <= 0.0 {
            return (0.0, 1e-12, 1e-12, 1e-12);
        }

        let (i_ds, g_ds, g_m) = Self::channel_equation(v_ov, v_ds_abs, kp, lambda);

        // Body transconductance
        let g_mb = opts.gamma.map_or(1e-12, |gamma| {
            let phi = opts.phi;
            let sqrt_phi_vbs = (phi - v_bs_abs).max(0.01).sqrt();
            g_m * gamma / (2.0 * sqrt_phi_vbs)
        });

        (i_ds * sign, g_ds.max(1e-12), g_m.max(1e-12), g_mb)
    }

    /// LEVEL=3: Semi-empirical short-channel model
    /// Supports both NMOS and PMOS
    fn level3_current(
        &self,
        v_gs_eff: Numeric,
        v_ds: Numeric,
        v_bs: Numeric,
        kp: Numeric,
        lambda: Numeric,
        opts: &Mos0Options,
    ) -> (Numeric, Numeric, Numeric, Numeric) {
        let sign = self.options.channel.sign();
        let v_ov = v_gs_eff * sign;
        let v_ds_abs = (v_ds * sign).max(0.0);
        let v_bs_abs = v_bs * sign;

        if v_ov <= 0.0 {
            return (0.0, 1e-12, 1e-12, 1e-12);
        }

        // Include mobility reduction (THETA)
        let theta = opts.theta.unwrap_or(0.0);
        let mobility_factor = 1.0 / theta.mul_add(v_ov.max(0.0), 1.0);

        // Include velocity saturation (DELTA)
        let delta = opts.delta.unwrap_or(0.0);
        let v_ds_eff = v_ds_abs / delta.mul_add(v_ds_abs.max(0.0), 1.0);

        let (i_ds, g_ds, g_m) =
            Self::channel_equation(v_ov, v_ds_eff, kp * mobility_factor, lambda);

        let g_mb = opts.gamma.map_or(1e-12, |gamma| {
            let phi = opts.phi;
            let sqrt_phi_vbs = (phi - v_bs_abs).max(0.01).sqrt();
            g_m * gamma / (2.0 * sqrt_phi_vbs)
        });

        (i_ds * sign, g_ds.max(1e-12), g_m.max(1e-12), g_mb)
    }

    /// Returns a reference to the triples representing matrix A.
    ///
    /// The stamps (channel conductances, transconductances and the
    /// capacitance companions) always land inside the terminal block
    /// `{d, g, s, b} × {d, g, s, b}`, independent of which terminals are
    /// grounded. The declared pattern is therefore the full cross product
    /// of the present terminals - a structural superset for every
    /// operating point, AC mode and partial connection.
    pub fn stamp_indices(&self) -> Option<StampIndices<16>> {
        let terminals = [self.d_idx(), self.g_idx(), self.s_idx(), self.b_idx()];
        let present: Vec<usize> = terminals.iter().flatten().copied().collect();
        if present.is_empty() {
            return None;
        }

        let mut indices = Vec::with_capacity(present.len() * present.len());
        present.iter().for_each(|&row| {
            present.iter().for_each(|&col| indices.push((row, col)));
        });
        Some(StampIndices::new(&indices))
    }

    /// Returns a reference to the pairs representing vector b.
    /// Implements complete MOSFET model with:
    /// - Channel current (LEVEL=1/2/3)
    /// - Bulk junction diode currents
    /// - Capacitance companion currents
    pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, MAX_MOS_PAIRS> {
        self.pairs_from(&self.evaluate(x_vec), UT, &CompanionCoeffs::dc(), x_vec)
    }

    /// Builds the companion-current stamps for an evaluated bias point.
    ///
    /// `vt` is the thermal voltage `k·T/q`.
    fn pairs_from(
        &self,
        eval: &MosEvaluation,
        vt: Numeric,
        coeffs: &CompanionCoeffs,
        previous: &[Numeric],
    ) -> Pairs<Numeric, MAX_MOS_PAIRS> {
        let opts = &self.options;
        let (v_bs, v_bd) = (eval.v_bs, eval.v_bd);
        let (i_ds, g_ds, g_m, g_mb) = (eval.i_ds, eval.g_ds, eval.g_m, eval.g_mb);

        // Junction diode currents (bulk-drain and bulk-source). The junction
        // orientation follows the channel type: the effective voltage is
        // positive when the junction conducts.
        let is = opts.is.unwrap_or(1e-14);
        let sign = self.options.channel.sign();
        // Limit the junction voltages against the previous iterate (pnjlim)
        // so the exponentials are not evaluated far beyond the knee.
        let node = |idx: Option<usize>| idx.map_or(0.0, |i| previous[i]);
        let (p_b, p_d, p_s) = (node(self.b_idx()), node(self.d_idx()), node(self.s_idx()));
        let (v_bd_j, v_bs_j) = if is > 0.0 {
            (
                pnjlim(v_bd * sign, (p_b - p_d) * sign, vt, is),
                pnjlim(v_bs * sign, (p_b - p_s) * sign, vt, is),
            )
        } else {
            (v_bd * sign, v_bs * sign)
        };

        let (i_bd, g_bd) = if is > 0.0 && v_bd_j > -5.0 * vt {
            let (e, derivative) = limited_exp_with_derivative(v_bd_j / vt);
            (is * (e - 1.0), (is / vt) * derivative)
        } else {
            (0.0, 0.0)
        };

        let (i_bs, g_bs) = if is > 0.0 && v_bs_j > -5.0 * vt {
            let (e, derivative) = limited_exp_with_derivative(v_bs_j / vt);
            (is * (e - 1.0), (is / vt) * derivative)
        } else {
            (0.0, 0.0)
        };

        // NR companion currents for junctions: Ieq = sign*(I - G*V_j)
        let ieq_bd = sign * Numeric::mul_add(g_bd, -v_bd_j, i_bd);
        let ieq_bs = sign * Numeric::mul_add(g_bs, -v_bs_j, i_bs);

        // Capacitance companion currents are handled in transient analysis
        // For DC operating point, capacitances are open circuits (no current)
        // Set capacitance currents to zero for DC analysis

        // Newton-Raphson companion model: I_eq = I(V) - G(V)*V
        // For MOSFET: I_d depends on V_gs, V_ds, V_bs
        // dI_d = g_m*dV_gs + g_ds*dV_ds + g_mb*dV_bs
        //      = g_m*(dV_g-dV_s) + g_ds*(dV_d-dV_s) + g_mb*(dV_b-dV_s)
        //      = g_ds*dV_d + g_m*dV_g + g_mb*dV_b - (g_ds+g_m+g_mb)*dV_s
        // Gate has zero DC current (capacitive only)
        // Bulk has only junction diode currents

        // Total source conductance
        let g_s = g_ds + g_m + g_mb;

        // I_eq for drain: I_ds - (g_ds*v_d + g_m*v_g + g_mb*v_b - g_s*v_s)
        let channel_term = g_m.mul_add(eval.g_voltage, g_ds * eval.d_voltage);
        let bulk_term = g_mb.mul_add(eval.b_voltage, channel_term);
        let i_ds_eq = i_ds - g_s.mul_add(-eval.s_voltage, bulk_term);

        // Build pairs based on terminal configuration
        let mut entries = [(0usize, Numeric::zero()); MAX_MOS_PAIRS];
        let mut n = 0usize;
        let mut push = |node: usize, value: Numeric| {
            entries[n] = (node, value);
            n += 1;
        };

        // Junction companions carry `-Ieq` of the current leaving the node
        // (the drain/source entries and the bulk entry sum to zero).
        // Drain current: -I_ds_eq + I_bd_eq
        if let Some(d) = self.d_idx() {
            let mut i_d = -i_ds_eq;
            if self.b_idx().is_some() {
                i_d += ieq_bd;
            }
            push(d, i_d);
        }

        // Source current: +I_ds_eq + I_bs_eq
        if let Some(s) = self.s_idx() {
            let mut i_s = i_ds_eq;
            if self.b_idx().is_some() {
                i_s += ieq_bs;
            }
            push(s, i_s);
        }

        // Gate current: ZERO (no DC current into gate - purely capacitive)
        if let Some(g) = self.g_idx() {
            push(g, Numeric::zero());
        }

        // Bulk current: the junction companions with the opposite sign.
        if let Some(b) = self.b_idx() {
            let i_b = -(ieq_bd + ieq_bs);
            push(b, i_b);
        }

        // Capacitance history currents outside the DC operating point
        // (capacitors are open there).
        if !coeffs.is_dc() {
            let (cgs, cgd, cgb, cbd, cbs) =
                self.capacitances(eval.v_gs, eval.v_gd, eval.v_bd, eval.v_bs);
            let voltage_at = |idx: Option<usize>| idx.map_or_else(Numeric::zero, |i| previous[i]);
            let history_of = |a: Option<usize>, b: Option<usize>, c: Numeric| {
                let v_previous = voltage_at(a) - voltage_at(b);
                coeffs.capacitor_history_current(c, &[v_previous], Numeric::zero())
            };
            [
                (self.g_idx(), self.s_idx(), cgs),
                (self.g_idx(), self.d_idx(), cgd),
                (self.g_idx(), self.b_idx(), cgb),
                (self.b_idx(), self.d_idx(), cbd),
                (self.b_idx(), self.s_idx(), cbs),
            ]
            .into_iter()
            .filter(|&(_, _, c)| c > Numeric::zero())
            .for_each(|(a, b, c)| {
                push_history(&mut entries, &mut n, a, b, history_of(a, b, c));
            });
        }

        Pairs::new(&entries[..n])
    }
}

/// Appends the history current pair(s) of one capacitance to the companion.
fn push_history(
    entries: &mut [(usize, Numeric); MAX_MOS_PAIRS],
    n: &mut usize,
    a: Option<usize>,
    b: Option<usize>,
    i_hist: Numeric,
) {
    match (a, b) {
        (Some(a), Some(b)) => {
            entries[*n] = (a, i_hist);
            *n += 1;
            entries[*n] = (b, -i_hist);
            *n += 1;
        }
        (Some(a), None) | (None, Some(a)) => {
            entries[*n] = (a, i_hist);
            *n += 1;
        }
        (None, None) => {}
    }
}

/// Stamps one capacitance as an admittance between its terminals.
///
/// A grounded terminal (`None`) keeps the diagonal entry of the connected
/// node - dropping the whole stamp would leave the companion current
/// without its matrix counterpart.
fn push_capacitance(
    push: &mut impl FnMut(usize, usize, Numeric),
    node_a: Option<usize>,
    node_b: Option<usize>,
    capacitance: Numeric,
) {
    if capacitance <= 1e-18 {
        return;
    }
    match (node_a, node_b) {
        (Some(a), Some(b)) => {
            push(a, a, capacitance);
            push(b, b, capacitance);
            push(a, b, -capacitance);
            push(b, a, -capacitance);
        }
        (Some(a), None) | (None, Some(a)) => push(a, a, capacitance),
        (None, None) => {}
    }
}

#[cfg(test)]
mod tests;
