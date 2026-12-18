//! Nonlinear MNA contributions of the Ebers-Moll BJT.
//!
//! The junction currents and their Jacobian depend on the solution, so they
//! are evaluated per Newton iteration.

use super::*;

impl Bjt0Bundle {
    /// Evaluates both junction diodes at the solution `x_vec`.
    ///
    /// `vt` is the thermal voltage `k·T/q` of the circuit temperature.
    fn evaluate(&self, x_vec: &[Numeric], vt: Numeric) -> BjtEvaluation {
        use num::Zero;

        let sign = self.value.transistor_type.sign();
        let v_base = self.b_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let v_collector = self.c_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let v_emitter = self.e_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);

        // For PNP: V_BE and V_BC are negative when forward-biased
        let v_be = (v_base - v_emitter) * sign;
        let v_bc = (v_base - v_collector) * sign;

        let is = self.value.is;
        let vte = self.value.n * vt;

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
        let (i_le_be, g_le_be) = be_leakage(v_be, self.value.ise, self.value.ne, vt);
        let (i_le_bc, g_le_bc) = bc_leakage(v_bc, self.value.isc, self.value.nc, vt);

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

    /// Returns the Jacobian and companion-current stamps from one evaluation.
    ///
    /// In AC mode only the small-signal Jacobian is meaningful, so the pairs
    /// are empty. `vt` is the thermal voltage `k·T/q`.
    pub fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        vt: Numeric,
        _: &CompanionCoeffs,
        _: &[Numeric],
    ) -> (Triples<Numeric, 16>, Pairs<Numeric, 3>) {
        if let Some(params) = &self.ac_mode {
            return (self.ac_triples(params), Pairs::new(&[]));
        }
        let eval = self.evaluate(x_vec, vt);
        (self.triples_from(&eval), self.pairs_from(&eval))
    }

    /// Returns NR Jacobian stamps for Ebers-Moll BJT (supports both NPN and PNP).
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 16> {
        // Check for AC mode first
        if let Some(params) = &self.ac_mode {
            return self.ac_triples(params);
        }

        self.triples_from(&self.evaluate(x_vec, UT))
    }

    /// Jacobian stamps for an evaluated bias point.
    fn triples_from(&self, eval: &BjtEvaluation) -> Triples<Numeric, 16> {
        let companion = BjtCompanion::new(eval, self.value.beta, self.value.br);
        let nodes = [self.b_idx(), self.c_idx(), self.e_idx()];
        let entries: Vec<(usize, usize, Numeric)> = (0..nodes.len())
            .flat_map(|row| (0..nodes.len()).map(move |col| (row, col)))
            .filter_map(|(row, col)| Some((nodes[row]?, nodes[col]?, companion.g[row][col])))
            .collect();
        Triples::new(&entries)
    }

    /// Returns Newton-Raphson RHS companion current sources for the Ebers-Moll BJT (NPN/PNP).
    /// Uses Ieq = I(v) - G(v)*v for each nonlinear element.
    pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, 3> {
        self.pairs_from(&self.evaluate(x_vec, UT))
    }

    /// Companion-current stamps for an evaluated bias point.
    fn pairs_from(&self, eval: &BjtEvaluation) -> Pairs<Numeric, 3> {
        let companion = BjtCompanion::new(eval, self.value.beta, self.value.br);
        let entries: Vec<(usize, Numeric)> = [self.b_idx(), self.c_idx(), self.e_idx()]
            .iter()
            .enumerate()
            .filter_map(|(terminal, node)| Some(((*node)?, -companion.ieq[terminal])))
            .collect();
        Pairs::new(&entries)
    }
}
