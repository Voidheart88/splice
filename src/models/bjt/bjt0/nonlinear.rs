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
use crate::models::pnjlim;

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
fn triples_from(
    options: &Bjt0Options,
    terminals: [Option<usize>; 3],
    eval: &BjtEvaluation,
) -> Triples<Numeric, 16> {
    let companion = BjtCompanion::new(eval, options.beta, options.br);
    let entries: Vec<(usize, usize, Numeric)> = (0..terminals.len())
        .flat_map(|row| (0..terminals.len()).map(move |col| (row, col)))
        .filter_map(|(row, col)| Some((terminals[row]?, terminals[col]?, companion.g[row][col])))
        .collect();
    Triples::new(&entries)
}

/// Companion-current stamps for an evaluated bias point.
fn pairs_from(
    options: &Bjt0Options,
    terminals: [Option<usize>; 3],
    eval: &BjtEvaluation,
) -> Pairs<Numeric, 3> {
    let companion = BjtCompanion::new(eval, options.beta, options.br);
    let entries: Vec<(usize, Numeric)> = terminals
        .iter()
        .enumerate()
        .filter_map(|(terminal, node)| Some(((*node)?, -companion.ieq[terminal])))
        .collect();
    Pairs::new(&entries)
}

/// The data-taking form of [`Bjt0Bundle::nonlinear_stamps`]: the Jacobian
/// and companion-current stamps from one evaluation, for the given terminal
/// indices (order: base, collector, emitter) and options. The device store
/// calls this per BJT. The companion coefficients do not enter: BJT0
/// junction capacitances are stamped in the AC path only.
pub fn nonlinear_stamps_for(
    options: &Bjt0Options,
    terminals: [Option<usize>; 3],
    x_vec: &[Numeric],
    vt: Numeric,
    previous: &[Numeric],
) -> (Triples<Numeric, 16>, Pairs<Numeric, 3>) {
    let eval = evaluate(options, terminals, x_vec, previous, vt);
    (
        triples_from(options, terminals, &eval),
        pairs_from(options, terminals, &eval),
    )
}

impl Bjt0Bundle {
    /// Returns the Jacobian and companion-current stamps from one evaluation.
    ///
    /// In AC mode only the small-signal Jacobian is meaningful, so the pairs
    /// are empty. `vt` is the thermal voltage `k·T/q`.
    pub fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        vt: Numeric,
        _: &CompanionCoeffs,
        previous: &[Numeric],
    ) -> (Triples<Numeric, 16>, Pairs<Numeric, 3>) {
        if let Some(params) = &self.ac_mode {
            return (self.ac_triples(params), Pairs::new(&[]));
        }
        nonlinear_stamps_for(
            &self.value,
            [self.b_idx(), self.c_idx(), self.e_idx()],
            x_vec,
            vt,
            previous,
        )
    }

    /// Returns NR Jacobian stamps for Ebers-Moll BJT (supports both NPN and PNP).
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 16> {
        // Check for AC mode first
        if let Some(params) = &self.ac_mode {
            return self.ac_triples(params);
        }

        let terminals = [self.b_idx(), self.c_idx(), self.e_idx()];
        triples_from(
            &self.value,
            terminals,
            &evaluate(&self.value, terminals, x_vec, x_vec, UT),
        )
    }

    /// Returns Newton-Raphson RHS companion current sources for the Ebers-Moll BJT (NPN/PNP).
    /// Uses Ieq = I(v) - G(v)*v for each nonlinear element.
    pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, 3> {
        let terminals = [self.b_idx(), self.c_idx(), self.e_idx()];
        pairs_from(
            &self.value,
            terminals,
            &evaluate(&self.value, terminals, x_vec, x_vec, UT),
        )
    }
}
