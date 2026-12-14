//! Extended BJT model: Gummel-Poon with normalized base charge.
//!
//! `Bjt0Bundle` uses an Ebers-Moll transport core. This model adds the
//! Gummel-Poon normalized base charge `q_b`, so the Early effect and
//! high-injection roll-off act on the transport current itself:
//!
//! ```text
//! q1 = 1 / (1 - v_bc/VAF - v_be/VAR)
//! q2 = IS/IKF·(e^(v_be/NF·VT) - 1) + IS/IKR·(e^(v_bc/NR·VT) - 1)
//! qb = q1/2 · (1 + sqrt(1 + 4·q2))
//! Icc = IS/qb · (e^(v_be/NF·VT) - e^(v_bc/NR·VT))
//! Ib  = IS/BF·(e^(v_be/NF·VT) - 1) + ISE·(e^(v_be/NE·VT) - 1) + (b-c terms)
//! ```

use super::super::*;
use crate::models::spice_utils::limited_exp;
use crate::models::terminal_utils::match_three_terminal;
use crate::spot::*;
use std::sync::Arc;

use super::bjt0::TransistorType;

/// Options for the extended BJT (Gummel-Poon) model.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Bjt1Options {
    /// NPN or PNP.
    pub transistor_type: TransistorType,
    /// IS - transport saturation current.
    pub is: Numeric,
    /// NF - forward emission coefficient.
    pub n: Numeric,
    /// BF - ideal forward beta.
    pub beta: Numeric,
    /// VAF - forward Early voltage.
    pub va: Numeric,
    /// BR - ideal reverse beta.
    pub br: Numeric,
    /// NR - reverse emission coefficient.
    pub nr: Numeric,
    /// VAR - reverse Early voltage.
    pub var: Numeric,
    /// IKF - forward knee current (high-injection roll-off).
    pub ikf: Option<Numeric>,
    /// IKR - reverse knee current.
    pub ikr: Option<Numeric>,
    /// ISE - B-E leakage saturation current.
    pub ise: Option<Numeric>,
    /// NE - B-E leakage emission coefficient.
    pub ne: Numeric,
    /// ISC - B-C leakage saturation current.
    pub isc: Option<Numeric>,
    /// NC - B-C leakage emission coefficient.
    pub nc: Numeric,
}

impl Default for Bjt1Options {
    fn default() -> Self {
        Self {
            transistor_type: TransistorType::default(),
            is: 1e-14,
            n: 1.0,
            beta: 100.0,
            va: 100.0,
            br: 1.0,
            nr: 1.0,
            var: 100.0,
            ikf: None,
            ikr: None,
            ise: None,
            ne: 1.5,
            isc: None,
            nc: 2.0,
        }
    }
}

/// Gummel-Poon evaluation at one bias point (NPN-normalized).
///
/// All values refer to the normalized junction voltages `v_be` and `v_bc`;
/// PNP polarity is applied by the caller.
#[derive(Debug, Clone, Copy)]
struct GpEvaluation {
    /// Base current into the device.
    i_b: Numeric,
    /// Collector current into the device.
    i_c: Numeric,
    /// d(I_b)/d(v_be)
    d_ib_dvbe: Numeric,
    /// d(I_b)/d(v_bc)
    d_ib_dvbc: Numeric,
    /// d(I_c)/d(v_be)
    d_ic_dvbe: Numeric,
    /// d(I_c)/d(v_bc)
    d_ic_dvbc: Numeric,
}

/// A Gummel-Poon bipolar transistor.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct Bjt1Bundle {
    name: Arc<str>,
    base: Option<Variable>,
    collector: Option<Variable>,
    emitter: Option<Variable>,
    value: Bjt1Options,
}

impl Bjt1Bundle {
    /// Create a new `Bjt1Bundle`. `value` may be `None` to use defaults.
    pub fn new(
        name: Arc<str>,
        base: Option<Variable>,
        collector: Option<Variable>,
        emitter: Option<Variable>,
        value: Option<Bjt1Options>,
    ) -> Self {
        Self {
            name,
            base,
            collector,
            emitter,
            value: value.unwrap_or_default(),
        }
    }

    /// The element name.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// The model options.
    pub const fn options(&self) -> &Bjt1Options {
        &self.value
    }

    /// Base node index.
    pub fn b_idx(&self) -> Option<usize> {
        self.base.as_ref().map(Variable::idx)
    }

    /// Collector node index.
    pub fn c_idx(&self) -> Option<usize> {
        self.collector.as_ref().map(Variable::idx)
    }

    /// Emitter node index.
    pub fn e_idx(&self) -> Option<usize> {
        self.emitter.as_ref().map(Variable::idx)
    }

    /// Returns the indices for the triples representing matrix A.
    /// Used for building the Jacobian matrix.
    pub fn triple_idx(&self) -> Option<TripleIdx<16>> {
        match (self.b_idx(), self.c_idx(), self.e_idx()) {
            (Some(b), Some(c), Some(e)) => Some(TripleIdx::new(&[
                (b, b),
                (b, c),
                (b, e),
                (c, b),
                (c, c),
                (c, e),
                (e, b),
                (e, c),
                (e, e),
            ])),
            (Some(b), Some(c), None) => Some(TripleIdx::new(&[(b, b), (b, c), (c, b), (c, c)])),
            (Some(b), None, Some(e)) => Some(TripleIdx::new(&[(b, b), (b, e), (e, b), (e, e)])),
            (None, Some(c), Some(e)) => Some(TripleIdx::new(&[(c, c), (c, e), (e, c), (e, e)])),
            (Some(b), None, None) => Some(TripleIdx::new(&[(b, b)])),
            (None, Some(c), None) => Some(TripleIdx::new(&[(c, c)])),
            (None, None, Some(e)) => Some(TripleIdx::new(&[(e, e)])),
            (None, None, None) => None,
        }
    }

    /// Evaluate the Gummel-Poon equations for NPN-normalized junction
    /// voltages.
    fn evaluate(&self, v_be: Numeric, v_bc: Numeric) -> GpEvaluation {
        let o = &self.value;
        let vt_f = o.n * UT;
        let vt_r = o.nr * UT;

        // Junction exponentials (arguments clamped like Bjt0).
        let e_be = Numeric::exp((v_be / vt_f).min(MAX_JUNCTION_EXPONENT));
        let e_bc = Numeric::exp((v_bc / vt_r).min(MAX_JUNCTION_EXPONENT));

        // Normalized base charge qb = q1/2 * (1 + sqrt(1 + 4*q2)).
        let q1 =
            Numeric::one() / (Numeric::one() - v_bc / o.va - v_be / o.var).max(NUMERIC_EPSILON);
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
        let (i_le_be, g_le_be) = leakage(v_be, o.ise, o.ne);
        let (i_le_bc, g_le_bc) = leakage(v_bc, o.isc, o.nc);

        GpEvaluation {
            i_b: i_be + i_bc + i_le_be + i_le_bc,
            i_c: i_cc - i_bc - i_le_bc,
            d_ib_dvbe: g_be + g_le_be,
            d_ib_dvbc: g_bc + g_le_bc,
            d_ic_dvbe: d_icc_dvbe,
            d_ic_dvbc: d_icc_dvbc - g_bc - g_le_bc,
        }
    }

    /// Physical terminal currents `[I_b, I_c, I_e]` and Jacobian
    /// `[[dI/dv_b, dI/dv_c, dI/dv_e]; 3]` at the solution `x_vec`.
    ///
    /// Missing nodes are treated as ground. For PNP the normalized model is
    /// evaluated at negated junction voltages, the currents are negated and
    /// the Jacobian is unchanged (the two sign flips cancel).
    pub(super) fn terminal_model(&self, x_vec: &[Numeric]) -> ([Numeric; 3], [[Numeric; 3]; 3]) {
        let sign = self.value.transistor_type.sign();
        let node_v = |node: Option<usize>| node.map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let (v_b, v_c, v_e) = (
            node_v(self.b_idx()),
            node_v(self.c_idx()),
            node_v(self.e_idx()),
        );

        let gp = self.evaluate((v_b - v_e) * sign, (v_b - v_c) * sign);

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

        ([i_b, i_c, i_e], jac)
    }

    /// Stamps the sub-matrix of `jac` for the connected terminals.
    ///
    /// `terminals` maps matrix slots (0 = base, 1 = collector, 2 = emitter)
    /// to node indices.
    fn stamp_block(jac: &[[Numeric; 3]; 3], terminals: &[(usize, usize)]) -> Triples<Numeric, 16> {
        let mut entries = Vec::with_capacity(terminals.len() * terminals.len());
        terminals.iter().for_each(|&(row_slot, row_node)| {
            let row = jac[row_slot];
            terminals.iter().for_each(|&(col_slot, col_node)| {
                entries.push((row_node, col_node, row[col_slot]));
            });
        });
        Triples::new(&entries)
    }

    /// Stamps the Newton companion currents for the connected terminals.
    ///
    /// `ieq[slot] = I(slot) - Σ_j J(slot, j)·v_j`; the MNA right-hand side
    /// receives `-ieq`.
    fn stamp_rhs(ieq: &[Numeric; 3], terminals: &[(usize, usize)]) -> Pairs<Numeric, 3> {
        let entries: Vec<(usize, Numeric)> = terminals
            .iter()
            .map(|&(slot, node)| (node, -ieq[slot]))
            .collect();
        Pairs::new(&entries)
    }

    /// Returns the Newton-Raphson Jacobian stamps (Gummel-Poon).
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 16> {
        let (_, jac) = self.terminal_model(x_vec);

        match_three_terminal(self.b_idx(), self.c_idx(), self.e_idx())
            .all(move |b, c, e| Self::stamp_block(&jac, &[(0, b), (1, c), (2, e)]))
            .first_second(move |b, c| Self::stamp_block(&jac, &[(0, b), (1, c)]))
            .first_third(move |b, e| Self::stamp_block(&jac, &[(0, b), (2, e)]))
            .second_third(move |c, e| Self::stamp_block(&jac, &[(1, c), (2, e)]))
            .first_only(move |b| Self::stamp_block(&jac, &[(0, b)]))
            .second_only(move |c| Self::stamp_block(&jac, &[(1, c)]))
            .third_only(move |e| Self::stamp_block(&jac, &[(2, e)]))
            .none(|| Triples::new(&[]))
            .build()
    }

    /// Returns the Newton-Raphson RHS companion currents (Gummel-Poon).
    pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, 3> {
        let (currents, jac) = self.terminal_model(x_vec);
        let node_v = |node: Option<usize>| node.map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let v = [
            node_v(self.b_idx()),
            node_v(self.c_idx()),
            node_v(self.e_idx()),
        ];

        let ieq = std::array::from_fn(|row| {
            currents[row] - (0..3).map(|col| jac[row][col] * v[col]).sum::<Numeric>()
        });

        match_three_terminal(self.b_idx(), self.c_idx(), self.e_idx())
            .all(move |b, c, e| Self::stamp_rhs(&ieq, &[(0, b), (1, c), (2, e)]))
            .first_second(move |b, c| Self::stamp_rhs(&ieq, &[(0, b), (1, c)]))
            .first_third(move |b, e| Self::stamp_rhs(&ieq, &[(0, b), (2, e)]))
            .second_third(move |c, e| Self::stamp_rhs(&ieq, &[(1, c), (2, e)]))
            .first_only(move |b| Self::stamp_rhs(&ieq, &[(0, b)]))
            .second_only(move |c| Self::stamp_rhs(&ieq, &[(1, c)]))
            .third_only(move |e| Self::stamp_rhs(&ieq, &[(2, e)]))
            .none(|| Pairs::new(&[]))
            .build()
    }
}

/// Leakage diode current and conductance (zero without the parameter).
fn leakage(v: Numeric, saturation: Option<Numeric>, emission: Numeric) -> (Numeric, Numeric) {
    saturation.map_or_else(
        || (Numeric::zero(), Numeric::zero()),
        |is_leak| {
            let exp_v = limited_exp(v / (emission * UT));
            let current = is_leak * (exp_v - Numeric::one());
            let conductance = is_leak * exp_v / (emission * UT);
            (current, conductance)
        },
    )
}
