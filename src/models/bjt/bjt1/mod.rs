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

mod nonlinear;
mod reactive;
use super::super::*;
use super::BJTACParams;
use crate::models::pnjlim;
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
    ac_mode: Option<BJTACParams>,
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
            ac_mode: None,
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

    /// The base terminal, if connected.
    pub const fn base(&self) -> Option<&Variable> {
        self.base.as_ref()
    }

    /// The collector terminal, if connected.
    pub const fn collector(&self) -> Option<&Variable> {
        self.collector.as_ref()
    }

    /// The emitter terminal, if connected.
    pub const fn emitter(&self) -> Option<&Variable> {
        self.emitter.as_ref()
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

    /// Physical terminal currents `[I_b, I_c, I_e]`, Jacobian
    /// `[[dI/dv_b, dI/dv_c, dI/dv_e]; 3]` and node voltages at `x_vec`.
    ///
    /// Missing nodes are treated as ground. For PNP the normalized model is
    /// evaluated at negated junction voltages, the currents are negated and
    /// the Jacobian is unchanged (the two sign flips cancel).
    pub(super) fn terminal_model(
        &self,
        x_vec: &[Numeric],
        previous: &[Numeric],
        vt: Numeric,
    ) -> ([Numeric; 3], [[Numeric; 3]; 3], [Numeric; 3]) {
        let sign = self.value.transistor_type.sign();
        let at = |node: Option<usize>, values: &[Numeric]| {
            node.map_or_else(Numeric::zero, |idx| values[idx])
        };
        let (v_b, v_c, v_e) = (
            at(self.b_idx(), x_vec),
            at(self.c_idx(), x_vec),
            at(self.e_idx(), x_vec),
        );
        let (p_b, p_c, p_e) = (
            at(self.b_idx(), previous),
            at(self.c_idx(), previous),
            at(self.e_idx(), previous),
        );

        // Limit the junction voltages against the previous iterate (pnjlim).
        let is = self.value.is;
        let v_be = pnjlim(
            (v_b - v_e) * sign,
            (p_b - p_e) * sign,
            self.value.n * vt,
            is,
        );
        let v_bc = pnjlim(
            (v_b - v_c) * sign,
            (p_b - p_c) * sign,
            self.value.nr * vt,
            is,
        );
        let gp = self.evaluate(v_be, v_bc, vt);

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

        ([i_b, i_c, i_e], jac, [v_b, v_c, v_e])
    }
}

/// Leakage diode current and conductance (zero without the parameter).
fn leakage(
    v: Numeric,
    saturation: Option<Numeric>,
    emission: Numeric,
    vt: Numeric,
) -> (Numeric, Numeric) {
    saturation.map_or_else(
        || (Numeric::zero(), Numeric::zero()),
        |is_leak| {
            let exp_v = limited_exp(v / (emission * vt));
            let current = is_leak * (exp_v - Numeric::one());
            let conductance = is_leak * exp_v / (emission * vt);
            (current, conductance)
        },
    )
}

#[cfg(test)]
mod tests;
