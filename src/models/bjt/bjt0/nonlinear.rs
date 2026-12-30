//! Nonlinear MNA contributions of the Ebers-Moll BJT.
//!
//! The junction currents and their Jacobian depend on the solution, so they
//! are evaluated per Newton iteration.
//!
//! The evaluation is data-taking: the free functions below work on the
//! terminal indices (order: base, collector, emitter) and the packed
//! [`Bjt0Options`], the device store calls them per BJT; the [`Bjt0Bundle`]
//! methods delegate to them.

use super::*;
use crate::models::bjt::junction_capacitance;
use crate::models::pnjlim;
use crate::sim::integration::CompanionCoeffs;

use super::reactive::reactive_free as bjt0_reactive_free;

/// Evaluates both junction diodes at the solution `x_vec`.
///
/// `previous` is the last Newton iterate: junction voltages are limited
/// against it (SPICE `pnjlim`). `vt` is the thermal voltage `k·T/q`.
fn evaluate(
    options: &Bjt0Options,
    terminals: [Option<usize>; 3],
    x_vec: &[Numeric],
    previous: &[Numeric],
    vt: Numeric,
) -> BjtEvaluation {
    use num::Zero;

    let [b_idx, c_idx, e_idx] = terminals;
    let sign = options.transistor_type.sign();
    let node =
        |idx: Option<usize>, values: &[Numeric]| idx.map_or_else(Numeric::zero, |i| values[i]);
    let (v_base, v_collector, v_emitter) =
        (node(b_idx, x_vec), node(c_idx, x_vec), node(e_idx, x_vec));
    let (p_base, p_collector, p_emitter) = (
        node(b_idx, previous),
        node(c_idx, previous),
        node(e_idx, previous),
    );

    let is = options.is;
    let vte = options.n * vt;

    // For PNP: V_BE and V_BC are negative when forward-biased.
    let v_be = pnjlim(
        (v_base - v_emitter) * sign,
        (p_base - p_emitter) * sign,
        vte,
        is,
    );
    let v_bc = pnjlim(
        (v_base - v_collector) * sign,
        (p_base - p_collector) * sign,
        vte,
        is,
    );

    // Diffusion current and conductance of one junction.
    let junction = |v: Numeric| {
        if v > BJT_MIN_JUNCTION_VOLTAGE {
            let e = Numeric::exp((v / vte).min(MAX_JUNCTION_EXPONENT));
            (is * (e - Numeric::one()) * sign, is * e / vte)
        } else {
            (Numeric::zero(), is / vte)
        }
    };
    let (i_be, g_be) = junction(v_be);
    let (i_bc, g_bc) = junction(v_bc);

    // Leakage diodes (if parameters specified)
    let (i_le_be, g_le_be) = be_leakage(v_be, options.ise, options.ne, vt);
    let (i_le_bc, g_le_bc) = bc_leakage(v_bc, options.isc, options.nc, vt);

    BjtEvaluation {
        v_be,
        v_bc,
        i_be,
        i_bc,
        g_be,
        g_bc,
        i_le_be,
        i_le_bc,
        g_le_be,
        g_le_bc,
    }
}

/// Jacobian stamps for an evaluated bias point.
///
/// The conductance block is the exact Jacobian of the terminal currents;
/// outside the DC operating point the stated junction capacitances add
/// their C/dt companion conductances (a reactive-free device skips the
/// evaluation - see [`nonlinear_stamps_for`]).
fn triples_from(
    options: &Bjt0Options,
    terminals: [Option<usize>; 3],
    eval: &BjtEvaluation,
    coeffs: &CompanionCoeffs,
) -> Triples<Numeric, 20> {
    let companion = BjtCompanion::new(eval, options.beta, options.br);
    let mut entries = [(0usize, 0usize, Numeric::zero()); 20];
    let mut n = 0usize;
    let mut push = |row: usize, col: usize, value: Numeric| {
        entries[n] = (row, col, value);
        n += 1;
    };

    // The 3x3 conductance block, skipping grounded terminals.
    (0..9).for_each(|i| {
        let (row, col) = (i / 3, i % 3);
        if let (Some(r), Some(c)) = (terminals[row], terminals[col]) {
            push(r, c, companion.g[row][col]);
        }
    });

    // Junction capacitance companions outside the DC operating point: the
    // C/dt conductance between base and emitter/collector. The diffusion
    // part of C_be scales with the forward transconductance, matching the
    // AC hybrid-pi model (gm = beta * g_be there).
    if !coeffs.is_dc() && !bjt0_reactive_free(options) {
        let gm = options.beta * eval.g_be;
        let c_be = junction_capacitance(options.cje, options.vje, options.mje, 0.5, eval.v_be)
            + options.tf.map_or_else(Numeric::zero, |tf| tf * gm);
        let c_bc = junction_capacitance(options.cjc, options.vjc, options.mjc, 0.5, eval.v_bc);
        let [b_idx, c_idx, e_idx] = terminals;
        push_capacitance(&mut push, b_idx, e_idx, coeffs.capacitor_conductance(c_be));
        push_capacitance(&mut push, b_idx, c_idx, coeffs.capacitor_conductance(c_bc));
    }

    Triples::new(&entries[..n])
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

/// Companion-current stamps for an evaluated bias point.
///
/// Outside the DC operating point the stated junction capacitances add
/// their history currents (a reactive-free device skips the evaluation -
/// see [`nonlinear_stamps_for`]).
fn pairs_from(
    options: &Bjt0Options,
    terminals: [Option<usize>; 3],
    eval: &BjtEvaluation,
    coeffs: &CompanionCoeffs,
    previous: &[Numeric],
) -> Pairs<Numeric, 8> {
    let companion = BjtCompanion::new(eval, options.beta, options.br);
    let mut entries = [(0usize, Numeric::zero()); 8];
    let mut n = 0usize;
    let mut push = |node: usize, value: Numeric| {
        entries[n] = (node, value);
        n += 1;
    };
    terminals.iter().enumerate().for_each(|(terminal, node)| {
        if let Some(node) = *node {
            push(node, -companion.ieq[terminal]);
        }
    });

    // Junction capacitance history currents outside the DC operating point
    // (capacitors are open there). A reactive-free device skips the
    // re-evaluation: its capacitances are exactly zero, so the `c > 0`
    // filter emits nothing either way.
    if !coeffs.is_dc() && !bjt0_reactive_free(options) {
        let gm = options.beta * eval.g_be;
        let c_be = junction_capacitance(options.cje, options.vje, options.mje, 0.5, eval.v_be)
            + options.tf.map_or_else(Numeric::zero, |tf| tf * gm);
        let c_bc = junction_capacitance(options.cjc, options.vjc, options.mjc, 0.5, eval.v_bc);
        let voltage_at = |idx: Option<usize>| idx.map_or_else(Numeric::zero, |i| previous[i]);
        let history_of = |a: Option<usize>, b: Option<usize>, c: Numeric| {
            let v_previous = voltage_at(a) - voltage_at(b);
            coeffs.capacitor_history_current(c, &[v_previous], Numeric::zero())
        };
        let [b_idx, c_idx, e_idx] = terminals;
        [(b_idx, e_idx, c_be), (b_idx, c_idx, c_bc)]
            .into_iter()
            .filter(|&(_, _, c)| c > Numeric::zero())
            .for_each(|(a, b, c)| {
                push_history(&mut entries, &mut n, a, b, history_of(a, b, c));
            });
    }

    Pairs::new(&entries[..n])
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

/// The data-taking form of the BJT0's Newton stamps: the Jacobian
/// and companion-current stamps from one evaluation, for the given terminal
/// indices (order: base, collector, emitter) and options. The device store
/// calls this per BJT. Outside the DC operating point the stated junction
/// capacitances add their C/dt companion conductances and history currents
/// (2026-12-29: the transient capacitance gap fix); a reactive-free device
/// (no capacitance parameter stated) skips the capacitance evaluation - its
/// sub-model evaluates to exactly zero, so the emitted stamps are identical.
pub fn nonlinear_stamps_for(
    options: &Bjt0Options,
    terminals: [Option<usize>; 3],
    x_vec: &[Numeric],
    vt: Numeric,
    coeffs: &CompanionCoeffs,
    previous: &[Numeric],
) -> (Triples<Numeric, 20>, Pairs<Numeric, 8>) {
    let eval = evaluate(options, terminals, x_vec, previous, vt);
    (
        triples_from(options, terminals, &eval, coeffs),
        pairs_from(options, terminals, &eval, coeffs, previous),
    )
}
