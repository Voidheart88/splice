//! Nonlinear MNA contributions of the Gummel-Poon BJT.
//!
//! The transport current and its Jacobian depend on the solution, so they
//! are evaluated per Newton iteration. The AC small-signal model lives in
//! [`super::reactive`] (hybrid-π with the stated junction capacitances).
//!
//! The evaluation is data-taking: the free functions below work on the
//! terminal indices (order: base, collector, emitter) and the packed
//! [`Bjt1Options`], the device store calls them per BJT; the [`Bjt1Bundle`]
//! methods delegate to them.

use super::*;
use crate::models::bjt::junction_capacitance;
use crate::models::pnjlim;
use crate::sim::integration::CompanionCoeffs;
use crate::spot::*;

use super::reactive::reactive_free;

/// Evaluate the Gummel-Poon equations for NPN-normalized junction
/// voltages. `vt` is the thermal voltage `k·T/q`.
pub(super) fn evaluate(
    options: &Bjt1Options,
    v_be: Numeric,
    v_bc: Numeric,
    vt: Numeric,
) -> GpEvaluation {
    let o = options;
    let vt_f = o.n * vt;
    let vt_r = o.nr * vt;

    // Junction exponentials (arguments clamped like Bjt0).
    let e_be = Numeric::exp((v_be / vt_f).min(MAX_JUNCTION_EXPONENT));
    let e_bc = Numeric::exp((v_bc / vt_r).min(MAX_JUNCTION_EXPONENT));

    // Normalized base charge qb = q1/2 * (1 + sqrt(1 + 4*q2)).
    let q1 = Numeric::one() / (Numeric::one() - v_bc / o.va - v_be / o.var).max(NUMERIC_EPSILON);
    let ikf = o.ikf.unwrap_or(Numeric::INFINITY);
    let ikr = o.ikr.unwrap_or(Numeric::INFINITY);
    let q2 = (o.is / ikr).mul_add(e_bc - Numeric::one(), o.is / ikf * (e_be - Numeric::one()));
    let sqrt_term = q2.mul_add(4.0, Numeric::one()).max(Numeric::one()).sqrt();
    let qb = q1 * (sqrt_term + Numeric::one()) * 0.5;

    // Derivatives of qb with respect to the junction voltages.
    let dq1_dvbe = q1 * q1 / o.var;
    let dq1_dvbc = q1 * q1 / o.va;
    let dq2_dvbe = o.is / ikf * e_be / vt_f;
    let dq2_dvbc = o.is / ikr * e_bc / vt_r;
    let dqb_dvbe =
        (q1 / sqrt_term).mul_add(dq2_dvbe, (sqrt_term + Numeric::one()) * 0.5 * dq1_dvbe);
    let dqb_dvbc =
        (q1 / sqrt_term).mul_add(dq2_dvbc, (sqrt_term + Numeric::one()) * 0.5 * dq1_dvbc);

    // Transport current Icc = IS/qb * (e_be - e_bc).
    let e_diff = e_be - e_bc;
    let i_cc = o.is / qb * e_diff;
    let d_icc_dvbe = o.is * (e_diff / (qb * qb)).mul_add(-dqb_dvbe, e_be / vt_f / qb);
    let d_icc_dvbc = o.is * (e_diff / (qb * qb)).mul_add(-dqb_dvbc, -e_bc / vt_r / qb);

    // Base currents: transport (1/BF, 1/BR) plus leakage diodes.
    let i_be = o.is / o.beta * (e_be - Numeric::one());
    let i_bc = o.is / o.br * (e_bc - Numeric::one());
    let g_be = o.is / o.beta * e_be / vt_f;
    let g_bc = o.is / o.br * e_bc / vt_r;
    let (i_le_be, g_le_be) = leakage(v_be, o.ise, o.ne, vt);
    let (i_le_bc, g_le_bc) = leakage(v_bc, o.isc, o.nc, vt);

    GpEvaluation {
        i_b: i_be + i_bc + i_le_be + i_le_bc,
        i_c: i_cc - i_bc - i_le_bc,
        d_ib_dvbe: g_be + g_le_be,
        d_ib_dvbc: g_bc + g_le_bc,
        d_ic_dvbe: d_icc_dvbe,
        d_ic_dvbc: d_icc_dvbc - g_bc - g_le_bc,
    }
}

/// True when the Gummel-Poon charge chain is exactly neutral: infinite
/// Early voltages (q1 = 1) and no knee currents or leakage diodes (q2 = 0,
/// no leakage terms). The evaluation then degenerates to the reduced
/// Ebers-Moll transport form bit-identically (locked by the
/// `gp_neutral_evaluation_is_exactly_the_reduced_em_form` pin), so
/// [`evaluate_neutral`] substitutes for the full chain in the Newton hot
/// path.
pub(super) const fn gp_neutral(options: &Bjt1Options) -> bool {
    options.va.is_infinite()
        && options.var.is_infinite()
        && options.ikf.is_none()
        && options.ikr.is_none()
        && options.ise.is_none()
        && options.isc.is_none()
}

/// The reduced Ebers-Moll transport evaluation for GP-neutral options -
/// the full [`evaluate`] chain with q1 = 1, q2 = 0 and qb = 1 folded.
///
/// Every expression mirrors the full chain's surviving arithmetic in the
/// same operation order, so the two are bit-identical on neutral options
/// (the leakage zeros are added in the production positions to keep even
/// the sign of zero). Stated Early voltages, knee currents or leakage
/// diodes make this function inapplicable - gated by [`gp_neutral`].
pub(super) fn evaluate_neutral(
    options: &Bjt1Options,
    v_be: Numeric,
    v_bc: Numeric,
    vt: Numeric,
) -> GpEvaluation {
    let o = options;
    let vt_f = o.n * vt;
    let vt_r = o.nr * vt;

    let e_be = Numeric::exp((v_be / vt_f).min(MAX_JUNCTION_EXPONENT));
    let e_bc = Numeric::exp((v_bc / vt_r).min(MAX_JUNCTION_EXPONENT));

    let i_be = o.is / o.beta * (e_be - Numeric::one());
    let i_bc = o.is / o.br * (e_bc - Numeric::one());
    let g_be = o.is / o.beta * e_be / vt_f;
    let g_bc = o.is / o.br * e_bc / vt_r;
    let i_cc = o.is * (e_be - e_bc);
    let d_icc_dvbe = o.is * (e_be / vt_f);
    let d_icc_dvbc = o.is * (-e_bc / vt_r);

    GpEvaluation {
        i_b: i_be + i_bc + 0.0 + 0.0,
        i_c: i_cc - i_bc - 0.0,
        d_ib_dvbe: g_be + 0.0,
        d_ib_dvbc: g_bc + 0.0,
        d_ic_dvbe: d_icc_dvbe,
        d_ic_dvbc: d_icc_dvbc - g_bc - 0.0,
    }
}

/// The node voltages and the PNP-normalized, pnjlim-limited junction
/// voltages at the iterate.
fn junction_record(
    options: &Bjt1Options,
    terminals: [Option<usize>; 3],
    x_vec: &[Numeric],
    previous: &[Numeric],
    vt: Numeric,
) -> ([Numeric; 3], (Numeric, Numeric)) {
    use num::Zero;

    let [b_idx, c_idx, e_idx] = terminals;
    let sign = options.transistor_type.sign();
    let at = |node: Option<usize>, values: &[Numeric]| {
        node.map_or_else(Numeric::zero, |idx| values[idx])
    };
    let (v_b, v_c, v_e) = (at(b_idx, x_vec), at(c_idx, x_vec), at(e_idx, x_vec));
    let (p_b, p_c, p_e) = (
        at(b_idx, previous),
        at(c_idx, previous),
        at(e_idx, previous),
    );

    // Limit the junction voltages against the previous iterate (pnjlim).
    let v_be = pnjlim(
        (v_b - v_e) * sign,
        (p_b - p_e) * sign,
        options.n * vt,
        options.is,
    );
    let v_bc = pnjlim(
        (v_b - v_c) * sign,
        (p_b - p_c) * sign,
        options.nr * vt,
        options.is,
    );
    ([v_b, v_c, v_e], (v_be, v_bc))
}

/// Physical terminal currents `[I_b, I_c, I_e]`, Jacobian
/// `[[dI/dv_b, dI/dv_c, dI/dv_e]; 3]` and node voltages at `x_vec`.
///
/// Missing nodes are treated as ground. For PNP the normalized model is
/// evaluated at negated junction voltages, the currents are negated and
/// the Jacobian is unchanged (the two sign flips cancel).
///
/// Test seam: the Newton and store paths call [`terminal_record`]
/// directly; the tests characterize the physics through this thin view.
#[cfg(test)]
pub(super) fn terminal_model(
    options: &Bjt1Options,
    terminals: [Option<usize>; 3],
    x_vec: &[Numeric],
    previous: &[Numeric],
    vt: Numeric,
) -> ([Numeric; 3], [[Numeric; 3]; 3], [Numeric; 3]) {
    let (currents, jac, v, _, _) = terminal_record(options, terminals, x_vec, previous, vt);
    (currents, jac, v)
}

/// The full evaluation record: terminal currents, Jacobian, node voltages,
/// the Gummel-Poon derivatives and the limited junction voltages - one
/// `evaluate` per call, shared by the terminal model and the stamps.
type TerminalRecord = (
    [Numeric; 3],
    [[Numeric; 3]; 3],
    [Numeric; 3],
    GpEvaluation,
    (Numeric, Numeric),
);

fn terminal_record(
    options: &Bjt1Options,
    terminals: [Option<usize>; 3],
    x_vec: &[Numeric],
    previous: &[Numeric],
    vt: Numeric,
) -> TerminalRecord {
    let ([v_b, v_c, v_e], (v_be, v_bc)) = junction_record(options, terminals, x_vec, previous, vt);
    let sign = options.transistor_type.sign();
    let gp = if gp_neutral(options) {
        evaluate_neutral(options, v_be, v_bc, vt)
    } else {
        evaluate(options, v_be, v_bc, vt)
    };

    let i_b = gp.i_b * sign;
    let i_c = gp.i_c * sign;
    let i_e = -(i_b + i_c);

    let (d_ib_dvbe, d_ib_dvbc) = (gp.d_ib_dvbe, gp.d_ib_dvbc);
    let (d_ic_dvbe, d_ic_dvbc) = (gp.d_ic_dvbe, gp.d_ic_dvbc);
    let jac = [
        [d_ib_dvbe + d_ib_dvbc, -d_ib_dvbc, -d_ib_dvbe],
        [d_ic_dvbe + d_ic_dvbc, -d_ic_dvbc, -d_ic_dvbe],
        [
            -(d_ib_dvbe + d_ib_dvbc + d_ic_dvbe + d_ic_dvbc),
            d_ib_dvbc + d_ic_dvbc,
            d_ib_dvbe + d_ic_dvbe,
        ],
    ];

    ([i_b, i_c, i_e], jac, [v_b, v_c, v_e], gp, (v_be, v_bc))
}

/// Builds the Jacobian stamps from the terminal Jacobian.
///
/// Direct grounded-terminal skip (the Bjt0 pattern): the present-terminal
/// cross product of the 3x3 block, no per-call heap traffic.
fn build_triples(
    jac: &[[Numeric; 3]; 3],
    b: Option<usize>,
    c: Option<usize>,
    e: Option<usize>,
) -> Triples<Numeric, 16> {
    let terminals = [b, c, e];
    let mut entries = [(0usize, 0usize, Numeric::zero()); 9];
    let mut n = 0usize;
    (0..9).for_each(|i| {
        let (row, col) = (i / 3, i % 3);
        if let (Some(r), Some(c)) = (terminals[row], terminals[col]) {
            entries[n] = (r, c, jac[row][col]);
            n += 1;
        }
    });
    Triples::new(&entries[..n])
}

/// Builds the RHS companion-current stamps from `ieq`.
///
/// `ieq[slot] = I(slot) - Σ_j J(slot, j)·v_j`; the MNA right-hand side
/// receives `-ieq`.
fn build_pairs(
    ieq: &[Numeric; 3],
    b: Option<usize>,
    c: Option<usize>,
    e: Option<usize>,
) -> Pairs<Numeric, 3> {
    let terminals = [b, c, e];
    let mut entries = [(0usize, Numeric::zero()); 3];
    let mut n = 0usize;
    terminals.iter().enumerate().for_each(|(slot, node)| {
        if let Some(node) = *node {
            entries[n] = (node, -ieq[slot]);
            n += 1;
        }
    });
    Pairs::new(&entries[..n])
}

/// The data-taking form of the BJT1's Newton stamps: the Jacobian
/// and companion-current stamps from one evaluation, for the given terminal
/// indices (order: base, collector, emitter) and options. The device store
/// calls this per BJT. Outside the DC operating point the stated junction
/// capacitances add their C/dt companion conductances and history currents
/// (2026-12-29: the Bjt1 reactive surface); a reactive-free device (no
/// capacitance parameter stated) skips the capacitance evaluation - its
/// sub-model evaluates to exactly zero, so the emitted stamps are identical.
/// The companion currents do not enter: the Gummel-Poon Newton stamps carry
/// no other capacitance companions.
pub fn nonlinear_stamps_for(
    options: &Bjt1Options,
    terminals: [Option<usize>; 3],
    x_vec: &[Numeric],
    vt: Numeric,
    coeffs: &CompanionCoeffs,
    previous: &[Numeric],
) -> (Triples<Numeric, 20>, Pairs<Numeric, 8>) {
    let (currents, jac, v, gp, (v_be, v_bc)) =
        terminal_record(options, terminals, x_vec, previous, vt);
    let ieq = std::array::from_fn(|row| {
        currents[row] - (0..3).map(|col| jac[row][col] * v[col]).sum::<Numeric>()
    });
    let [b, c, e] = terminals;

    let mut triplets = [(0usize, 0usize, Numeric::zero()); 20];
    let mut t_count = 0usize;
    let mut push_t = |row: usize, col: usize, value: Numeric| {
        triplets[t_count] = (row, col, value);
        t_count += 1;
    };
    build_triples(&jac, b, c, e)
        .as_slice()
        .iter()
        .for_each(|&(row, col, value)| push_t(row, col, value));

    let mut pairs = [(0usize, Numeric::zero()); 8];
    let mut p_count = 0usize;
    let mut push_p = |node: usize, value: Numeric| {
        pairs[p_count] = (node, value);
        p_count += 1;
    };
    build_pairs(&ieq, b, c, e)
        .as_slice()
        .iter()
        .for_each(|&(node, value)| push_p(node, value));

    // Junction capacitance companions outside the DC operating point: the
    // C/dt conductance between base and emitter/collector, with the
    // diffusion part of C_be scaling the forward transconductance (the AC
    // hybrid-pi convention).
    if !coeffs.is_dc() && !reactive_free(options) {
        let c_be = junction_capacitance(options.cje, options.vje, options.mje, v_be)
            + options
                .tf
                .map_or_else(Numeric::zero, |tf| tf * gp.d_ic_dvbe);
        let c_bc = junction_capacitance(options.cjc, options.vjc, options.mjc, v_bc);
        let g_be = coeffs.capacitor_conductance(c_be);
        let g_bc = coeffs.capacitor_conductance(c_bc);
        push_capacitance(&mut push_t, b, e, g_be);
        push_capacitance(&mut push_t, b, c, g_bc);

        let voltage_at = |idx: Option<usize>| idx.map_or_else(Numeric::zero, |i| previous[i]);
        let history_of = |a: Option<usize>, b: Option<usize>, cap: Numeric| {
            let v_previous = voltage_at(a) - voltage_at(b);
            coeffs.capacitor_history_current(cap, &[v_previous], Numeric::zero())
        };
        [(b, e, c_be), (b, c, c_bc)]
            .into_iter()
            .filter(|&(_, _, cap)| cap > Numeric::zero())
            .for_each(|(a, b, cap)| {
                push_history(&mut pairs, &mut p_count, a, b, history_of(a, b, cap));
            });
    }

    (
        Triples::new(&triplets[..t_count]),
        Pairs::new(&pairs[..p_count]),
    )
}

/// Stamps one capacitance as an admittance between its terminals.
///
/// A grounded terminal keeps the diagonal entry of the connected node;
/// sub-1e-18 capacitances are skipped (open circuit).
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

/// Appends the history current pair(s) of one capacitance to the companion.
fn push_history(
    entries: &mut [(usize, Numeric); 8],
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

impl Bjt1Bundle {
    /// Evaluate the Gummel-Poon equations for NPN-normalized junction
    /// voltages (see the free function).
    #[cfg(test)]
    pub(super) fn evaluate(&self, v_be: Numeric, v_bc: Numeric, vt: Numeric) -> GpEvaluation {
        evaluate(&self.value, v_be, v_bc, vt)
    }
}
