//! Nonlinear MNA contributions of a diode.
//!
//! The junction current and conductance depend on the solution, so they are
//! evaluated per Newton iteration.

use super::{DiodeBundle, DiodeOptions, total_capacitance};
use crate::models::limited_exp;
use crate::models::pnjlim;
use crate::models::terminal_utils::match_two_terminal;
use crate::models::{Pairs, Triples};
use crate::sim::integration::CompanionCoeffs;
use crate::spot::Numeric;
use num::{One, Zero};

/// Symmetric conductance pattern between two terminals.
fn conductance_triples(a: usize, c: usize, g: Numeric) -> Triples<Numeric, 4> {
    Triples::new(&[(a, a, g), (c, c, g), (a, c, -g), (c, a, -g)])
}

/// Reverse breakdown current using exponential model.
///
/// When reverse voltage exceeds breakdown voltage (BV), current increases
/// exponentially. Model: `I_bd = -IBV * (exp(-(V_d + BV) / (N * V_T)) - 1)`
/// for `V_d < -BV`. The `-1` makes the current **continuous at the knee**
/// (zero at `V_d = -BV`, rising to `-IBV` one thermal voltage past it):
/// a discontinuous knee with a finite `IBV` can leave load lines with no
/// DC solution at all (the knee current must be suppliable through the
/// circuit resistance), which no Newton iteration can converge to.
fn breakdown_current(v_diode: Numeric, bv: Numeric, ibv: Numeric, n_vt: Numeric) -> Numeric {
    // Only conduct in reverse bias beyond breakdown
    if v_diode < -bv {
        let breakdown_arg = -(v_diode + bv) / n_vt;
        -ibv * (limited_exp(breakdown_arg) - Numeric::one())
    } else {
        Numeric::zero()
    }
}

/// Breakdown conductance (derivative of the breakdown current).
///
/// `g_bd = IBV / (N * V_T) * exp(-(V_d + BV) / (N * V_T))` for `V_d < -BV`.
fn breakdown_conductance(v_diode: Numeric, bv: Numeric, ibv: Numeric, n_vt: Numeric) -> Numeric {
    if v_diode < -bv {
        let breakdown_arg = -(v_diode + bv) / n_vt;
        (ibv / n_vt) * limited_exp(breakdown_arg)
    } else {
        Numeric::zero()
    }
}

/// Recombination current in the depletion region.
///
/// Models carrier recombination in the space-charge region:
/// I_rec = ISR * (exp(V_d / (NR * V_T)) - 1)
///
/// where:
/// - ISR: Recombination saturation current (A)
/// - NR: Recombination emission coefficient (typically 2.0)
/// - V_T: Thermal voltage `vt` (k·T/q of the circuit temperature)
///
/// This current component dominates at low forward bias voltages
/// and has a steeper exponential slope (NR ≈ 2) than diffusion current (N ≈ 1).
fn recombination_current(v_diode: Numeric, isr: Numeric, nr: Numeric, vt: Numeric) -> Numeric {
    let exp_arg = v_diode / (nr * vt);
    let exp_v = limited_exp(exp_arg);
    isr * (exp_v - Numeric::one())
}

/// Recombination conductance (derivative of recombination current).
///
/// g_rec = dI_rec/dV_d = ISR / (NR * V_T) * exp(V_d / (NR * V_T))
fn recombination_conductance(v_diode: Numeric, isr: Numeric, nr: Numeric, vt: Numeric) -> Numeric {
    let exp_arg = v_diode / (nr * vt);
    let exp_v = limited_exp(exp_arg);
    (isr * exp_v) / (nr * vt)
}

/// Fixed-size stamp accumulator for the Newton hot loop.
///
/// Capacity covers the diode's worst case: four conduction entries plus four
/// capacitance entries, and two companion currents plus two history currents.
#[derive(Default)]
struct StampAccumulator {
    triples: [(usize, usize, Numeric); 8],
    triple_len: usize,
    pairs: [(usize, Numeric); 4],
    pair_len: usize,
}

impl StampAccumulator {
    /// Appends one matrix entry.
    const fn push_triple(&mut self, entry: (usize, usize, Numeric)) {
        self.triples[self.triple_len] = entry;
        self.triple_len += 1;
    }

    /// Appends one right-hand-side entry.
    const fn push_pair(&mut self, entry: (usize, Numeric)) {
        self.pairs[self.pair_len] = entry;
        self.pair_len += 1;
    }

    /// Appends the junction-capacitance companion: `C/dt` between the
    /// terminals and the history current of the previous solution.
    fn push_capacitance(
        &mut self,
        a_idx: Option<usize>,
        c_idx: Option<usize>,
        capacitance: Numeric,
        coeffs: &CompanionCoeffs,
        previous: &[Numeric],
    ) {
        let voltage_at = |idx: Option<usize>| idx.map_or_else(Numeric::zero, |i| previous[i]);
        let history = |v_previous: Numeric| {
            coeffs.capacitor_history_current(capacitance, &[v_previous], Numeric::zero())
        };
        let g = coeffs.capacitor_conductance(capacitance);
        match (a_idx, c_idx) {
            (Some(a_idx), Some(c_idx)) => {
                let i_hist = history(voltage_at(Some(a_idx)) - voltage_at(Some(c_idx)));
                self.push_two_terminal(a_idx, c_idx, g, i_hist);
            }
            (Some(a_idx), None) => {
                self.push_triple((a_idx, a_idx, g));
                self.push_pair((a_idx, history(voltage_at(Some(a_idx)))));
            }
            (None, Some(c_idx)) => {
                self.push_triple((c_idx, c_idx, g));
                self.push_pair((c_idx, history(voltage_at(Some(c_idx)))));
            }
            (None, None) => {}
        }
    }

    /// Appends the conductance between two terminals and its history pair.
    fn push_two_terminal(&mut self, a_idx: usize, c_idx: usize, g: Numeric, i_hist: Numeric) {
        [
            (a_idx, a_idx, g),
            (c_idx, c_idx, g),
            (a_idx, c_idx, -g),
            (c_idx, a_idx, -g),
        ]
        .into_iter()
        .for_each(|entry| self.push_triple(entry));
        [(a_idx, i_hist), (c_idx, -i_hist)]
            .into_iter()
            .for_each(|entry| self.push_pair(entry));
    }

    /// The finished stamps.
    fn into_stamps(self) -> (Triples<Numeric, 8>, Pairs<Numeric, 4>) {
        (
            Triples::new(&self.triples[..self.triple_len]),
            Pairs::new(&self.pairs[..self.pair_len]),
        )
    }
}

impl DiodeBundle {
    /// Compute small-signal conductance at operating point.
    ///
    /// Small-signal conductance g_d = dI/dV at the operating point.
    /// For a diode: g_d = (I_S / (n * V_T)) * exp(V_D / (n * V_T))
    /// In forward bias: g_d ≈ I_D / V_T
    /// In reverse bias: g_d ≈ I_S / V_T (very small)
    ///
    /// # Arguments
    ///
    /// * `i_d` - Diode current (A); the voltage argument is kept for API stability
    ///
    /// # Returns
    ///
    /// Small-signal conductance in Siemens
    pub fn small_signal_conductance(&self, _: Numeric, i_d: Numeric, vt: Numeric) -> Numeric {
        small_signal_conductance(&self.value, i_d, vt)
    }
}

/// Small-signal conductance of a diode from its current and options.
pub fn small_signal_conductance(options: &DiodeOptions, i_d: Numeric, vt: Numeric) -> Numeric {
    if i_d > Numeric::from(1e-12) {
        // Forward bias: g_d = I_D / V_T
        i_d / vt
    } else {
        // Reverse bias: use saturation current derivative
        options.is / vt
    }
}

/// Diode terminal voltage `v_a - v_c` for the given terminal indices
/// (missing node = ground).
fn junction_voltage(a_idx: Option<usize>, c_idx: Option<usize>, x_vec: &[Numeric]) -> Numeric {
    let a_voltage = a_idx.map_or_else(Numeric::zero, |idx| x_vec[idx]);
    let c_voltage = c_idx.map_or_else(Numeric::zero, |idx| x_vec[idx]);
    a_voltage - c_voltage
}

/// Diffusion + recombination + breakdown at the given junction voltage.
///
/// Returns `(total_current, total_conductance)`.
fn apply_ikf(i: Numeric, g: Numeric, ikf: Numeric) -> (Numeric, Numeric) {
    if ikf > 0.0 && i > 1.0e-18 {
        let sqrt_ikx = (i / ikf).sqrt();
        let denom = sqrt_ikx.mul_add(2.0, 1.0) + i / ikf;
        let g_out = (sqrt_ikx + 1.0).mul_add(g, -(i * g / (2.0 * sqrt_ikx * ikf))) / denom;
        let i_out = i / (1.0 + sqrt_ikx);
        (i_out, g_out)
    } else {
        (i, g)
    }
}

fn evaluate(options: &DiodeOptions, v_diode: Numeric, vt: Numeric) -> (Numeric, Numeric) {
    // Forward diffusion - Shockley equation (overflow-safe exponential)
    let exp_v = limited_exp(v_diode / (options.n * vt));
    let forward_current = options.is * (exp_v - Numeric::one());
    let forward_cond = forward_current / (options.n * vt);

    // Recombination (if ISR is specified)
    let (recombination_current, recombination_cond) = options.isr.map_or_else(
        || (Numeric::zero(), Numeric::zero()),
        |isr| {
            let i = recombination_current(v_diode, isr, options.nr, vt);
            let g = recombination_conductance(v_diode, isr, options.nr, vt);
            (i, g)
        },
    );

    let (forward_current, forward_cond) =
        options.ikf.map_or((forward_current, forward_cond), |ikf| {
            apply_ikf(forward_current, forward_cond, ikf)
        });
    let (recombination_current, recombination_cond) = options
        .ikf
        .map_or((recombination_current, recombination_cond), |ikf| {
            apply_ikf(recombination_current, recombination_cond, ikf)
        });

    // Reverse breakdown (if parameters are specified)
    let (breakdown_current, breakdown_cond) =
        if let (Some(bv), Some(ibv)) = (options.bv, options.ibv) {
            let n_vt = options.n * vt;
            let i = breakdown_current(v_diode, bv, ibv, n_vt);
            let g = breakdown_conductance(v_diode, bv, ibv, n_vt);
            (i, g)
        } else {
            (Numeric::zero(), Numeric::zero())
        };

    (
        forward_current + recombination_current + breakdown_current,
        forward_cond + recombination_cond + breakdown_cond,
    )
}

/// Conductance stamps for a given total conductance.
fn conductance_stamps(
    a_idx: Option<usize>,
    c_idx: Option<usize>,
    total_cond: Numeric,
) -> Triples<Numeric, 4> {
    match_two_terminal(
        a_idx,
        c_idx,
        |a_idx, c_idx| conductance_triples(a_idx, c_idx, total_cond),
        |a_idx| Triples::new(&[(a_idx, a_idx, total_cond)]),
        |c_idx| Triples::new(&[(c_idx, c_idx, total_cond)]),
        || Triples::new(&[]),
    )
}

/// Newton companion-current stamps: `I_eq = I(v) - G(v)·v`, stamped as
/// `-I_eq` (the MNA row is `g·v = -I_eq`).
fn current_stamps(
    a_idx: Option<usize>,
    c_idx: Option<usize>,
    v_diode: Numeric,
    total_current: Numeric,
    total_cond: Numeric,
) -> Pairs<Numeric, 2> {
    let ca = total_cond.mul_add(v_diode, -total_current);
    let cc = total_cond.mul_add(-v_diode, total_current);

    match_two_terminal(
        a_idx,
        c_idx,
        |a_idx, c_idx| Pairs::new(&[(a_idx, ca), (c_idx, cc)]),
        |a_idx| Pairs::new(&[(a_idx, ca)]),
        |c_idx| Pairs::new(&[(c_idx, cc)]),
        || Pairs::new(&[]),
    )
}

fn rs_fold(
    options: &DiodeOptions,
    v_ext: Numeric,
    v_old: Numeric,
    vt: Numeric,
) -> (Numeric, Numeric, Numeric) {
    let g_rs = options.rs.filter(|r| *r > 0.0).map_or(1.0e12, |r| 1.0 / r);
    let mut v_d = pnjlim(v_ext, v_old, options.n * vt, options.is);
    let mut it = 0usize;
    while it < 20 {
        let (i_d, g_d) = evaluate(options, v_d, vt);
        let f = g_rs.mul_add(v_d - v_ext, i_d);
        let df = g_rs + g_d;
        if df.abs() < 1e-30 {
            break;
        }
        let dv = (f / df).clamp(-0.5, 0.5);
        v_d -= dv;
        if dv.abs() <= 1e-12 * (1.0 + v_d.abs()) {
            break;
        }
        it += 1;
    }
    let (i_d, g_d) = evaluate(options, v_d, vt);
    let geq = (g_rs * g_d) / (g_rs + g_d);
    let ieq = geq.mul_add(-v_ext, i_d);
    (ieq, geq, v_d)
}

/// The data-taking form of the diode's Newton stamps: the Jacobian
/// and companion-current stamps from one evaluation, for the given terminal
/// indices and options. The device store calls this per diode.
pub fn nonlinear_stamps_for(
    a_idx: Option<usize>,
    c_idx: Option<usize>,
    options: &DiodeOptions,
    x_vec: &[Numeric],
    vt: Numeric,
    coeffs: &CompanionCoeffs,
    previous: &[Numeric],
) -> (Triples<Numeric, 8>, Pairs<Numeric, 4>) {
    let v_old = junction_voltage(a_idx, c_idx, previous);
    let v_ext = junction_voltage(a_idx, c_idx, x_vec);
    let has_rs = options.rs.is_some_and(|r| r > 0.0);
    let (total_current, total_cond, v_diode) = if has_rs {
        let (ieq, geq, vd_int) = rs_fold(options, v_ext, v_old, vt);
        // rs_fold returns ieq = I - geq*v_ext (companion form component)
        // but we need (current, conductance) in the same form as no-rs path:
        // no-rs uses evaluate() -> (current, cond) and then current_stamps computes ca = cond*v - current.
        // So return (ieq + geq*v_ext, geq, vd_int) == (I_d, geq, vd_int)
        (geq.mul_add(v_ext, ieq), geq, vd_int)
    } else {
        let v_diode = pnjlim(v_ext, v_old, options.n * vt, options.is);
        let (i, g) = evaluate(options, v_diode, vt);
        (i, g, v_diode)
    };

    let mut accumulator = StampAccumulator::default();
    conductance_stamps(a_idx, c_idx, total_cond)
        .as_slice()
        .iter()
        .for_each(|&entry| accumulator.push_triple(entry));
    current_stamps(a_idx, c_idx, v_ext, total_current, total_cond)
        .as_slice()
        .iter()
        .for_each(|&entry| accumulator.push_pair(entry));

    // Outside the DC operating point the junction capacitance stamps its
    // companion C/dt plus the history current of the previous solution.
    if !coeffs.is_dc() && (options.cjo != 0.0 || options.tt != 0.0) {
        let capacitance = total_capacitance(v_diode, options, vt);
        accumulator.push_capacitance(a_idx, c_idx, capacitance, coeffs, previous);
    }

    accumulator.into_stamps()
}

#[cfg(test)]
mod tests;
