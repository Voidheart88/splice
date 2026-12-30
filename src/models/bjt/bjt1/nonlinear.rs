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

/// Iteration budget of the inner 2x2 Newton in the resistive wrap. Sized
/// for the worst crawl: bounded forward-clamped steps through the
/// saturation knee plus the quadratic finish.
const WRAP_MAX_STEPS: usize = 32;

/// Forward-bias ceiling of the inner 2x2 Newton's junction voltages
/// (normalized, volts). Far above any physical junction bias, far below
/// the exponential overflow of `f64`.
const JUNCTION_CEILING: Numeric = 0.9;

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

    let i_f = o.is / qb * e_be;
    let i_r = o.is / qb * e_bc;
    let d_ife_dvbe = i_f.mul_add(1.0 / vt_f, -(o.is * e_be * dqb_dvbe / (qb * qb)));
    let d_ire_dvbc = i_r.mul_add(1.0 / vt_r, -(o.is * e_bc * dqb_dvbc / (qb * qb)));
    GpEvaluation {
        i_b: i_be + i_bc + i_le_be + i_le_bc,
        i_c: i_cc - i_bc - i_le_bc,
        d_ib_dvbe: g_be + g_le_be,
        d_ib_dvbc: g_bc + g_le_bc,
        d_ic_dvbe: d_icc_dvbe,
        d_ic_dvbc: d_icc_dvbc - g_bc - g_le_bc,
        qb,
        d_ife_dvbe,
        d_ire_dvbc,
        i_f,
    }
}

/// The base resistance frozen at an operating point: ngspice evaluates
/// `gx` once per outer Newton iterate from that iterate's operating point
/// and drops its own derivative from the stamp, and the resistive wrap
/// freezes it exactly this way. Returns the raw `RB` when no base
/// conductance applies (RB absent or non-positive).
pub(super) fn frozen_base_resistance(options: &Bjt1Options, gp: &GpEvaluation) -> Numeric {
    let rb = options.rb.filter(|r| *r > 0.0).unwrap_or(0.0);
    base_conductance(options, gp.qb, gp.i_b)
        .filter(|gx| *gx > 0.0)
        .map_or(rb, |gx| 1.0 / gx)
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

/// True when a series resistance is stated (RB/RE/RC > 0).
///
/// The resistive terminal wrap (`resistive_wrap`) is gated on this so the
/// resistance-free path stays bit-identical to the direct evaluation.
pub fn has_resistances(options: &Bjt1Options) -> bool {
    options.rb.is_some_and(|r| r > 0.0)
        || options.re.is_some_and(|r| r > 0.0)
        || options.rc.is_some_and(|r| r > 0.0)
}

/// The base conductance `gx` between the external and the intrinsic base
/// node: ngspice's formula (`bjtload.c`), with the resistance evaluated
/// from the normalized base charge and the intrinsic base current.
///
/// - `IRB` absent: `RBM + (RB - RBM)/qb` - current-dependent through the
///   base charge, constant RB only when RBM defaults to RB.
/// - `IRB` stated: the tan roll-off toward RBM with the SPICE2 constants
///   `14.59025` / `2.4317`, driven by the intrinsic base current.
///
/// Returns `None` when no base resistance applies (RB absent/0, or a
/// non-positive resistance value): the intrinsic base node merges with
/// the terminal.
pub(super) fn base_conductance(
    options: &Bjt1Options,
    qb: Numeric,
    i_b: Numeric,
) -> Option<Numeric> {
    let rb = options.rb.filter(|r| *r > 0.0)?;
    let rbm = options.rbm.filter(|r| *r > 0.0).unwrap_or(rb);
    let rb_pi = rb - rbm;
    let resistance = options.irb.filter(|i| *i > 0.0).map_or_else(
        || rbm + rb_pi / qb,
        |irb| {
            let arg1 = (i_b / irb).max(1e-9);
            let arg2 = (-1.0 + 14.59025f64.mul_add(arg1, 1.0).sqrt()) / 2.4317 / arg1.sqrt();
            let tan_arg2 = arg2.tan();
            rbm + 3.0 * rb_pi * (tan_arg2 - arg2) / arg2 / tan_arg2 / tan_arg2
        },
    );
    if resistance <= 0.0 {
        return None;
    }
    Some(1.0 / resistance)
}

/// The intrinsic operating point (real-space junction voltages) and the
/// frozen series resistances `[RB, RC, RE]` in terminal slot order, for the
/// AC small-signal linearization. With no resistances stated this returns
/// the external junction voltages and all-zero resistances, leaving the
/// R-free AC path bit-identical.
pub fn ac_operating_point(
    options: &Bjt1Options,
    v_be_ext: Numeric,
    v_bc_ext: Numeric,
    vt: Numeric,
) -> (Numeric, Numeric, [Numeric; 3]) {
    if !has_resistances(options) {
        return (v_be_ext, v_bc_ext, [0.0; 3]);
    }
    let sign = options.transistor_type.sign();
    let (v_be_norm, v_bc_norm) = (v_be_ext * sign, v_bc_ext * sign);
    let gp0 = eval_dispatch(options, v_be_norm, v_bc_norm, vt);
    let rb_frozen = frozen_base_resistance(options, &gp0);
    let (_, _, v_be_int, v_bc_int) =
        resistive_wrap(options, v_be_norm, v_bc_norm, vt, gp0, rb_frozen);
    let rc = options.rc.filter(|r| *r > 0.0).unwrap_or(0.0);
    let re = options.re.filter(|r| *r > 0.0).unwrap_or(0.0);
    (v_be_int * sign, v_bc_int * sign, [rb_frozen, rc, re])
}

/// The dispatching intrinsic evaluation (the GP-lite fast path).
pub(super) fn eval_dispatch(
    options: &Bjt1Options,
    v_be: Numeric,
    v_bc: Numeric,
    vt: Numeric,
) -> GpEvaluation {
    if gp_neutral(options) {
        evaluate_neutral(options, v_be, v_bc, vt)
    } else {
        evaluate(options, v_be, v_bc, vt)
    }
}

/// The series-resistance wrap: solves the intrinsic junction voltages for
/// the stated RB/RE/RC and condenses the terminal Jacobian.
///
/// ngspice implements the resistances as conductances between the external
/// and internal (`prime`) nodes and lets its Newton loop own the coupling;
/// splice has no internal nodes, so the identical network is eliminated
/// algebraically: the intrinsic junction voltages solve
/// `v_be' = v_be - i_b·RB - (i_b+i_c)·RE` and
/// `v_bc' = v_bc - i_b·RB + i_c·RC` (a 2x2 Newton per outer iteration,
/// the base resistance frozen for the whole solve like ngspice freezes
/// `gx` per outer iterate), and the terminal Jacobian is the exact
/// implicit derivative `(I + J_int·R_t)⁻¹·J_int` with
/// `R_t = diag(RB, RC, RE)` in terminal slot order. With no resistance
/// stated the wrap is skipped outright (bit-identical to the direct
/// evaluation).
///
/// Numerics: with large `i·R` drops the first step can throw the junction
/// voltages far into forward bias where the exponentials overflow, so the
/// iterate clamps forward excursions at [`JUNCTION_CEILING`] and crawls
/// down the saturation knee; the budget covers the bounded travel.
/// Junction-capacitance companion data at the intrinsic junctions, in
/// normalized junction-voltage space.
#[derive(Debug, Clone, Copy)]
pub(super) struct CapCompanion {
    /// Companion conductance of the base-emitter junction (`a0·C_be/Δt`).
    pub g_be: Numeric,
    /// Companion conductance of the base-collector junction (`a0·C_bc/Δt`).
    pub g_bc: Numeric,
    /// Companion history RHS of B-E (subtracted from the branch current,
    /// matching the R-free `push_history` RHS-pair sign).
    pub i_hist_be: Numeric,
    /// Companion history RHS of B-C (subtracted from the branch current).
    pub i_hist_bc: Numeric,
}

impl CapCompanion {
    const ZERO: Self = Self {
        g_be: 0.0,
        g_bc: 0.0,
        i_hist_be: 0.0,
        i_hist_bc: 0.0,
    };
}

/// The DC series-resistance wrap (no capacitance companions).
pub(super) fn resistive_wrap(
    options: &Bjt1Options,
    v_be_ext: Numeric,
    v_bc_ext: Numeric,
    vt: Numeric,
    gp: GpEvaluation,
    rb_frozen: Numeric,
) -> (GpEvaluation, [[Numeric; 3]; 3], Numeric, Numeric) {
    let (gp, jac, _, v_be, v_bc) = resistive_wrap_inner(
        options,
        v_be_ext,
        v_bc_ext,
        vt,
        gp,
        rb_frozen,
        CapCompanion::ZERO,
    );
    (gp, jac, v_be, v_bc)
}

/// The series-resistance wrap with optional transient junction-capacitance
/// companions folded in.
///
/// The companion conductances and history sources sit at the *internal*
/// junctions, so their currents flow through RB/RC/RE like the transport
/// currents. In base-referenced junction coordinates `(v_be', v_bc')` the
/// companion currents are `i_be = g_be·v_be' - I_hist_be` (into the base
/// from B-E) and `i_bc = g_bc·v_bc' - I_hist_bc` (into the base from B-C),
/// where `v_bc' = v_b - v_c`. The total intrinsic terminal currents become
/// `i_b = gp.i_b + i_be + i_bc`, `i_c = gp.i_c - i_bc`, and their 3x2
/// junction derivatives `A_b = [d_ib_dvbe + g_be + g_bc, d_ib_dvbc + g_bc]`,
/// `A_c = [d_ic_dvbe - g_bc, d_ic_dvbc + g_bc]` determine both the inner
/// Newton system and the nodal intrinsic Jacobian
/// `J_int[:, b] = A_b + A_c`, `J_int[:, c] = -A_c`, `J_int[:, e] = -A_b`.
/// With zero companions this reduces exactly to the DC wrap.
fn resistive_wrap_inner(
    options: &Bjt1Options,
    v_be_ext: Numeric,
    v_bc_ext: Numeric,
    vt: Numeric,
    mut gp: GpEvaluation,
    rb_frozen: Numeric,
    caps: CapCompanion,
) -> (
    GpEvaluation,
    [[Numeric; 3]; 3],
    [Numeric; 3],
    Numeric,
    Numeric,
) {
    let re = options.re.filter(|r| *r > 0.0).unwrap_or(0.0);
    let rc = options.rc.filter(|r| *r > 0.0).unwrap_or(0.0);
    // The base resistance is frozen for the whole solve (ngspice evaluates
    // `gx` once per outer iterate and drops its own derivative). The
    // condensation below uses the same value, so the returned Jacobian is
    // the exact derivative of this frozen-resistance map.
    let rb_r = rb_frozen;

    let junction_derivatives = |gp: &GpEvaluation, caps: &CapCompanion| {
        (
            [
                gp.d_ib_dvbe + caps.g_be + caps.g_bc,
                gp.d_ib_dvbc + caps.g_bc,
            ],
            [gp.d_ic_dvbe - caps.g_bc, gp.d_ic_dvbc + caps.g_bc],
        )
    };

    // Inner 2x2 Newton on (v_be', v_bc').
    let mut v_be = v_be_ext;
    let mut v_bc = v_bc_ext;
    let mut steps = 0usize;
    while steps < WRAP_MAX_STEPS {
        steps += 1;
        let i_be_cap = caps.g_be.mul_add(v_be, -caps.i_hist_be);
        let i_bc_cap = caps.g_bc.mul_add(v_bc, -caps.i_hist_bc);
        let (i_b, i_c) = (gp.i_b + i_be_cap + i_bc_cap, gp.i_c - i_bc_cap);
        let (a_b, a_c) = junction_derivatives(&gp, &caps);
        let f1 = (i_b + i_c).mul_add(re, i_b.mul_add(rb_r, v_be - v_be_ext));
        let f2 = i_c.mul_add(-rc, i_b.mul_add(rb_r, v_bc - v_bc_ext));
        let j11 = (a_b[0] + a_c[0]).mul_add(re, a_b[0].mul_add(rb_r, 1.0));
        let j12 = (a_b[1] + a_c[1]).mul_add(re, a_b[1] * rb_r);
        let j21 = a_c[0].mul_add(-rc, a_b[0] * rb_r);
        let j22 = a_c[1].mul_add(-rc, a_b[1].mul_add(rb_r, 1.0));
        let det = j12.mul_add(-j21, j11 * j22);
        if det.abs() <= 1e-300 {
            break;
        }
        let du_be = f2.mul_add(j12, -f1 * j22) / det;
        let du_bc = f1.mul_add(j21, -f2 * j11) / det;
        // Forward-bias ceiling: a full Newton step can overshoot into
        // overflow territory through the saturation knee (a large
        // `i_c·RC` residual reads as a huge voltage step while the local
        // slope is still flat); the clamp keeps every evaluation finite
        // and the next steps crawl down to the root.
        v_be = (v_be + du_be).min(JUNCTION_CEILING);
        v_bc = (v_bc + du_bc).min(JUNCTION_CEILING);
        gp = eval_dispatch(options, v_be, v_bc, vt);
        if du_be.abs() + du_bc.abs() <= 1e-13 {
            break;
        }
    }

    // At the converged internal junctions, rebuild the total currents and
    // the nodal intrinsic Jacobian, then condense the series resistances
    // with the same frozen base resistance the solve used.
    let i_be_cap = caps.g_be.mul_add(v_be, -caps.i_hist_be);
    let i_bc_cap = caps.g_bc.mul_add(v_bc, -caps.i_hist_bc);
    let (i_b, i_c) = (gp.i_b + i_be_cap + i_bc_cap, gp.i_c - i_bc_cap);
    let currents = [i_b, i_c, -(i_b + i_c)];
    let (a_b, a_c) = junction_derivatives(&gp, &caps);
    let j_int = [
        [a_b[0] + a_b[1], -a_b[1], -a_b[0]],
        [a_c[0] + a_c[1], -a_c[1], -a_c[0]],
        [
            -(a_b[0] + a_b[1] + a_c[0] + a_c[1]),
            a_b[1] + a_c[1],
            a_b[0] + a_c[0],
        ],
    ];
    let r_t = [rb_r, rc, re];
    // M = I + J_int·R_t (R_t scales the columns: slot b -> RB, c -> RC,
    // e -> RE).
    let mut m = [[0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]];
    (0..3).for_each(|row| {
        (0..3).for_each(|col| {
            let diag = f64::from(row == col);
            m[row][col] = j_int[row][col].mul_add(r_t[col], diag);
        });
    });
    let jac_condensed = solve3(&m, &j_int);
    (gp, jac_condensed, currents, v_be, v_bc)
}

/// Solves `m·x = rhs` for the three columns of `rhs` (3x3 Gaussian
/// elimination with partial pivoting; allocation-free).
fn solve3(m: &[[Numeric; 3]; 3], rhs: &[[Numeric; 3]; 3]) -> [[Numeric; 3]; 3] {
    let mut a = *m;
    let mut b = *rhs;
    let mut col = 0usize;
    while col < 3 {
        // Partial pivot on the working column.
        let pivot = (col..3).fold(col, |best, row| {
            if a[row][col].abs() > a[best][col].abs() {
                row
            } else {
                best
            }
        });
        if pivot != col {
            a.swap(pivot, col);
            b.swap(pivot, col);
        }
        let d = a[col][col];
        if d.abs() <= 1e-300 {
            break;
        }
        let mut row = 0usize;
        while row < 3 {
            if row != col {
                eliminate_row_real(&mut a, &mut b, col, row, d);
            }
            row += 1;
        }
        col += 1;
    }
    let mut x = [[0.0; 3]; 3];
    (0..3).for_each(|row| {
        let d = a[row][row];
        if d.abs() > 1e-300 {
            (0..3).for_each(|k| x[row][k] = b[row][k] / d);
        }
    });
    x
}

/// Applies one real Gaussian elimination row step (pivot column `col`).
fn eliminate_row_real(
    a: &mut [[Numeric; 3]; 3],
    b: &mut [[Numeric; 3]; 3],
    col: usize,
    row: usize,
    d: Numeric,
) {
    let neg_factor = -(a[row][col] / d);
    a[row][col] = 0.0;
    (0..3).for_each(|k| {
        if k > col {
            a[row][k] = neg_factor.mul_add(a[col][k], a[row][k]);
        }
        b[row][k] = neg_factor.mul_add(b[col][k], b[row][k]);
    });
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
        qb: 1.0,
        d_ife_dvbe: o.is * e_be / vt_f,
        d_ire_dvbc: o.is * e_bc / vt_r,
        i_f: o.is * e_be,
    }
}

/// The node voltages and the PNP-normalized, pnjlim-limited junction
/// voltages at the iterate.
pub(super) fn junction_record(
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

pub(super) fn terminal_record(
    options: &Bjt1Options,
    terminals: [Option<usize>; 3],
    x_vec: &[Numeric],
    previous: &[Numeric],
    vt: Numeric,
) -> TerminalRecord {
    let ([v_b, v_c, v_e], (v_be, v_bc)) = junction_record(options, terminals, x_vec, previous, vt);
    let sign = options.transistor_type.sign();
    let gp = eval_dispatch(options, v_be, v_bc, vt);

    // The series-resistance wrap converges the internal junction voltages
    // and condenses the terminal Jacobian; without resistances both are
    // the direct values. The record's junction voltages are the ones the
    // junction capacitances live at - the internal ones when resistances
    // drop voltage across the series elements.
    let (gp, jac, v_be, v_bc) = if has_resistances(options) {
        let rb_frozen = frozen_base_resistance(options, &gp);
        let (gp, jac, v_be_int, v_bc_int) = resistive_wrap(options, v_be, v_bc, vt, gp, rb_frozen);
        (gp, jac, v_be_int, v_bc_int)
    } else {
        (gp, terminal_jacobian(&gp), v_be, v_bc)
    };

    let i_b = gp.i_b * sign;
    let i_c = gp.i_c * sign;
    let i_e = -(i_b + i_c);

    ([i_b, i_c, i_e], jac, [v_b, v_c, v_e], gp, (v_be, v_bc))
}

/// The intrinsic terminal Jacobian in normalized space (the 3x3 of the
/// terminal currents w.r.t. the terminal voltages, KCL-consistent).
fn terminal_jacobian(gp: &GpEvaluation) -> [[Numeric; 3]; 3] {
    let (d_ib_dvbe, d_ib_dvbc) = (gp.d_ib_dvbe, gp.d_ib_dvbc);
    let (d_ic_dvbe, d_ic_dvbc) = (gp.d_ic_dvbe, gp.d_ic_dvbc);
    [
        [d_ib_dvbe + d_ib_dvbc, -d_ib_dvbc, -d_ib_dvbe],
        [d_ic_dvbe + d_ic_dvbc, -d_ic_dvbc, -d_ic_dvbe],
        [
            -(d_ib_dvbe + d_ib_dvbc + d_ic_dvbe + d_ic_dvbc),
            d_ib_dvbc + d_ic_dvbc,
            d_ib_dvbe + d_ic_dvbe,
        ],
    ]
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

fn quasisat_active(options: &Bjt1Options) -> bool {
    options.rco.is_some_and(|v| v > 0.0)
}

fn quasisat_effective_options(options: &Bjt1Options) -> Bjt1Options {
    let mut out = options.clone();
    if let Some(rco) = options.rco.filter(|v| *v > 0.0) {
        let rc = options.rc.unwrap_or(0.0);
        out.rc = Some(rc + rco);
    }
    out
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
fn excess_phase_td(options: &Bjt1Options) -> Numeric {
    options.ptf.unwrap_or(0.0).to_radians() * options.tf.unwrap_or(0.0)
}

fn excess_phase_cexbc_now(
    options: &Bjt1Options,
    v_be: Numeric,
    vt_f: Numeric,
    qb: Numeric,
    dt: Numeric,
    state: &[Numeric; 3],
) -> Numeric {
    let cbe = options.is * ((v_be / vt_f).min(MAX_JUNCTION_EXPONENT).exp_m1());
    let td = excess_phase_td(options);
    let arg1 = dt / td;
    let arg2 = 3.0 * arg1;
    let arg1sq = arg2 * arg1;
    let denom = 1.0 + arg1sq + arg2;
    let arg3 = arg1sq / denom;
    let delta_prev = state[2];
    let (s1, s2, dprev) = if delta_prev <= 0.0 {
        let init = cbe / qb.max(1e-30);
        (init, init, dt)
    } else {
        (state[0], state[1], delta_prev)
    };
    let cc = f64::mul_add(s2, -(dt / dprev), s1 * (1.0 + dt / dprev + arg2)) / denom;
    (cbe * arg3).mul_add(1.0 / qb.max(1e-30), cc)
}

/// Commit TRAN excess-phase history after an accepted step.
pub fn commit_excess_phase(
    options: &Bjt1Options,
    terminals: [Option<usize>; 3],
    x_vec: &[Numeric],
    vt: Numeric,
    dt: Numeric,
    state: &mut [Numeric; 3],
) {
    let td = excess_phase_td(options);
    if td <= 0.0 || dt <= 0.0 {
        return;
    }
    let sign = options.transistor_type.sign();
    let v_b = terminals[0].map_or(0.0, |i| x_vec[i]);
    let v_c = terminals[1].map_or(0.0, |i| x_vec[i]);
    let v_e = terminals[2].map_or(0.0, |i| x_vec[i]);
    let v_be = (v_b - v_e) * sign;
    let gp = evaluate(options, v_be, (v_b - v_c) * sign, vt);
    let vt_f = options.n * vt;
    let cexbc = excess_phase_cexbc_now(options, v_be, vt_f, gp.qb, dt, state);
    let was_uninit = state[2] <= 0.0;
    state[1] = if was_uninit { cexbc } else { state[0] };
    state[0] = cexbc;
    state[2] = dt;
}

pub fn nonlinear_stamps_for(
    options: &Bjt1Options,
    terminals: [Option<usize>; 3],
    x_vec: &[Numeric],
    vt: Numeric,
    coeffs: &CompanionCoeffs,
    previous: &[Numeric],
    excess_phase: &[Numeric; 3],
) -> (Triples<Numeric, 20>, Pairs<Numeric, 8>) {
    if quasisat_active(options) {
        let eff = quasisat_effective_options(options);
        return nonlinear_stamps_for_inner(
            &eff,
            terminals,
            x_vec,
            vt,
            coeffs,
            previous,
            excess_phase,
        );
    }
    nonlinear_stamps_for_inner(
        options,
        terminals,
        x_vec,
        vt,
        coeffs,
        previous,
        excess_phase,
    )
}

fn nonlinear_stamps_for_inner(
    options: &Bjt1Options,
    terminals: [Option<usize>; 3],
    x_vec: &[Numeric],
    vt: Numeric,
    coeffs: &CompanionCoeffs,
    previous: &[Numeric],
    excess_phase: &[Numeric; 3],
) -> (Triples<Numeric, 20>, Pairs<Numeric, 8>) {
    let (mut currents, mut jac, v, mut gp, (v_be, v_bc)) =
        terminal_record(options, terminals, x_vec, previous, vt);
    let td = excess_phase_td(options);
    if td > 0.0 && !coeffs.is_dc() {
        let dt = coeffs.dt();
        let vt_f = options.n * vt;
        let arg1 = dt / td;
        let arg2 = 3.0 * arg1;
        let arg1sq = arg2 * arg1;
        let denom = 1.0 + arg1sq + arg2;
        let arg3 = arg1sq / denom;
        let cexbc = excess_phase_cexbc_now(options, v_be, vt_f, gp.qb, dt, excess_phase);
        let delta_ic = cexbc - gp.i_f;
        let delta_gm = (arg3 - 1.0) * gp.d_ife_dvbe;
        currents[1] += delta_ic;
        jac[1][0] += delta_gm;
        jac[1][2] -= delta_gm;
        gp.i_c += delta_ic;
        gp.d_ic_dvbe += delta_gm;
    }

    // Outside the DC operating point, the stated junction capacitances add
    // C/dt companion conductances and history currents. For a resistive
    // device they live at the intrinsic junctions, so their currents flow
    // through RB/RC/RE and must be folded into the condensation before
    // stamping; the companion conductance is frozen at the internal voltage
    // of the DC wrap (ngspice freezes it per outer iterate). A reactive-free
    // device skips the capacitance evaluation outright (no parameter stated
    // means the companion evaluates to exactly zero).
    let external_caps = if !coeffs.is_dc() && !reactive_free(options) {
        let folded = fold_capacitors_into_resistive_wrap(&TransientFold {
            options,
            terminals,
            x_vec,
            previous,
            vt,
            coeffs,
            v_be,
            v_bc,
            gp: &gp,
        });
        let (c_be_ext, c_bc_ext) = match folded {
            Some((folded_currents, folded_jac, c_bc_external)) => {
                currents = folded_currents;
                jac = folded_jac;
                (0.0, c_bc_external)
            }
            None => rfree_capacitances(options, v_be, v_bc, &gp),
        };
        let v_c_phys = v[1] * options.transistor_type.sign();
        let c_cs =
            junction_capacitance(options.cjs, options.vjs, options.mjs, options.fc, -v_c_phys);
        Some((c_be_ext, c_bc_ext, c_cs))
    } else {
        None
    };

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

    // Resistance-free devices stamp the full junction capacitance companions
    // directly at the terminal nodes. Resistive devices stamp only the
    // XCJC-external B-C depletion portion at the external terminals (the
    // internal portion was folded through RB/RC/RE). CJS is stamped as a
    // collector-substrate (ground) depletion cap.
    if let Some((c_be, c_bc, c_cs)) = external_caps {
        let g_be = coeffs.capacitor_conductance(c_be);
        let g_bc = coeffs.capacitor_conductance(c_bc);
        let g_cs = coeffs.capacitor_conductance(c_cs);
        push_capacitance(&mut push_t, b, e, g_be);
        push_capacitance(&mut push_t, b, c, g_bc);
        push_capacitance(&mut push_t, c, None, g_cs);

        let voltage_at = |idx: Option<usize>| idx.map_or_else(Numeric::zero, |i| previous[i]);
        let history_of = |a: Option<usize>, b: Option<usize>, cap: Numeric| {
            let v_previous = voltage_at(a) - voltage_at(b);
            coeffs.capacitor_history_current(cap, &[v_previous], Numeric::zero())
        };
        [(b, e, c_be), (b, c, c_bc), (c, None, c_cs)]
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

/// Effective forward transit time with ngspice/SPICE XTF/VTF/ITF modulation.
///
/// `TF_eff = TF * (1 + XTF * x^2 * exp(VBC/(1.44*VTF)))`, where
/// `x = IF/(IF+ITF)` when ITF>0 else 1, and the VBC term is 1 when VTF<=0.
/// Validated against ngspice qbe/cpi (2026-12-30).
pub(super) fn effective_tf(options: &Bjt1Options, v_bc: Numeric, i_f: Numeric) -> Numeric {
    options.tf.map_or(0.0, |tf| {
        let xtf = options.xtf.unwrap_or(0.0);
        if xtf == 0.0 {
            return tf;
        }
        let x = options.itf.filter(|v| *v > 0.0).map_or(1.0, |itf| {
            let r = i_f / (i_f + itf);
            r * r
        });
        let v = options
            .vtf
            .filter(|v| *v > 0.0)
            .map_or(1.0, |vtf| (v_bc / (1.44 * vtf)).clamp(-40.0, 40.0).exp());
        tf * xtf.mul_add(x * v, 1.0)
    })
}

/// Splits the B-C depletion capacitance by XCJC.
///
/// Returns `(internal, external)` depletion portions. TR diffusion belongs
/// to the internal junction (b'-c') and is added by callers. When there are
/// no series resistances there is no internal base node, so the full
/// depletion capacitance is terminal (external slot, internal=0 for the
/// split-only part; callers use total directly in that case).
fn bc_depletion_split(options: &Bjt1Options, c_dep: Numeric) -> (Numeric, Numeric) {
    let xcjc = options.xcjc.clamp(0.0, 1.0);
    (xcjc * c_dep, (1.0 - xcjc) * c_dep)
}

/// Junction capacitances of a resistance-free device at the given voltages.
fn rfree_capacitances(
    options: &Bjt1Options,
    v_be: Numeric,
    v_bc: Numeric,
    gp: &GpEvaluation,
) -> (Numeric, Numeric) {
    let diff_be = effective_tf(options, v_bc, gp.i_f) * gp.d_ife_dvbe;
    let diff_bc = options.tr.map_or(0.0, |tr| tr * gp.d_ire_dvbc);
    let c_be =
        junction_capacitance(options.cje, options.vje, options.mje, options.fc, v_be) + diff_be;
    let c_bc =
        junction_capacitance(options.cjc, options.vjc, options.mjc, options.fc, v_bc) + diff_bc;
    (c_be, c_bc)
}

/// Inputs to the transient capacitance fold-in of one resistive device.
struct TransientFold<'a> {
    options: &'a Bjt1Options,
    terminals: [Option<usize>; 3],
    x_vec: &'a [Numeric],
    previous: &'a [Numeric],
    vt: Numeric,
    coeffs: &'a CompanionCoeffs,
    v_be: Numeric,
    v_bc: Numeric,
    gp: &'a GpEvaluation,
}

/// Folds the transient capacitance companions of a resistive device into
/// the series-resistance condensation, returning real-space terminal
/// currents and the condensed terminal Jacobian. Returns `None` when the
/// device has no extrinsic series resistances (those devices stamp their
/// companions directly at the terminal nodes).
fn fold_capacitors_into_resistive_wrap(
    fold: &TransientFold<'_>,
) -> Option<([Numeric; 3], [[Numeric; 3]; 3], Numeric)> {
    let options = fold.options;
    if !has_resistances(options) {
        return None;
    }
    let c_be = effective_tf(options, fold.v_bc, fold.gp.i_f).mul_add(
        fold.gp.d_ife_dvbe,
        junction_capacitance(options.cje, options.vje, options.mje, options.fc, fold.v_be),
    );
    let c_bc_dep =
        junction_capacitance(options.cjc, options.vjc, options.mjc, options.fc, fold.v_bc);
    let (c_bc_internal_dep, c_bc_external_dep) = bc_depletion_split(options, c_bc_dep);
    let c_bc_internal = options
        .tr
        .map_or_else(Numeric::zero, |tr| tr * fold.gp.d_ire_dvbc)
        .mul_add(1.0, c_bc_internal_dep);
    let (v_be_prev, v_bc_prev) =
        previous_internal_junctions(options, fold.terminals, fold.previous, fold.vt);
    let caps = CapCompanion {
        g_be: if c_be > 1e-18 {
            fold.coeffs.capacitor_conductance(c_be)
        } else {
            0.0
        },
        g_bc: if c_bc_internal > 1e-18 {
            fold.coeffs.capacitor_conductance(c_bc_internal)
        } else {
            0.0
        },
        i_hist_be: if c_be > 0.0 {
            fold.coeffs
                .capacitor_history_current(c_be, &[v_be_prev], Numeric::zero())
        } else {
            0.0
        },
        i_hist_bc: if c_bc_internal > 0.0 {
            fold.coeffs
                .capacitor_history_current(c_bc_internal, &[v_bc_prev], Numeric::zero())
        } else {
            0.0
        },
    };
    let (_, (v_be_ext, v_bc_ext)) =
        junction_record(options, fold.terminals, fold.x_vec, fold.previous, fold.vt);
    let gp0 = eval_dispatch(options, v_be_ext, v_bc_ext, fold.vt);
    let rb_frozen = frozen_base_resistance(options, &gp0);
    let (_, jac, currents_norm, _, _) =
        resistive_wrap_inner(options, v_be_ext, v_bc_ext, fold.vt, gp0, rb_frozen, caps);
    let sign = options.transistor_type.sign();
    let i_b = currents_norm[0] * sign;
    let i_c = currents_norm[1] * sign;
    Some(([i_b, i_c, -(i_b + i_c)], jac, c_bc_external_dep))
}

/// The previous-timepoint internal junction voltages of a resistive device
/// (normalized space), reconstructed by a DC wrap at the previous external
/// terminal voltages. The store is stateless, so it cannot keep the previous
/// internal solution; for slowly varying junction voltages this is
/// second-order accurate in the history term.
pub(super) fn previous_internal_junctions(
    options: &Bjt1Options,
    terminals: [Option<usize>; 3],
    previous: &[Numeric],
    vt: Numeric,
) -> (Numeric, Numeric) {
    let (_, (v_be_ext, v_bc_ext)) = junction_record(options, terminals, previous, previous, vt);
    let gp0 = eval_dispatch(options, v_be_ext, v_bc_ext, vt);
    let rb_frozen = frozen_base_resistance(options, &gp0);
    let (_, _, _, v_be_int, v_bc_int) = resistive_wrap_inner(
        options,
        v_be_ext,
        v_bc_ext,
        vt,
        gp0,
        rb_frozen,
        CapCompanion::ZERO,
    );
    (v_be_int, v_bc_int)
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
