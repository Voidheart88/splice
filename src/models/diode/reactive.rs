//! Reactive MNA contributions of a diode.
//!
//! The junction and diffusion capacitance make the AC stamp frequency
//! dependent ([`ModelKind::NonlinearReactive`](crate::models::ModelKind)):
//! the small-signal model is linearized at the operating point and evaluated
//! per sweep point.

use super::nonlinear::limited_exp;
use super::{DiodeBundle, DiodeOptions};
use crate::models::Triples;
use crate::spot::{ComplexNumeric, Numeric};
use num::traits::FloatConst;
use num::{One, Zero};

/// Junction depletion capacitance.
///
/// Models the voltage-dependent depletion layer capacitance:
/// C_j = CJO / (1 - V_d/VJ)^M for V_d < FC*VJ
/// C_j = CJO / (1 - FC)^(1+M) * (1 - FC*(1+M) + M*V_d/VJ) for V_d >= FC*VJ
///
/// where FC is the forward bias depletion capacitance coefficient (default 0.5).
/// The linearized region for V_d >= FC*VJ prevents singularity at V_d = VJ.
fn junction_capacitance(v_diode: Numeric, cjo: Numeric, vj: Numeric, m: Numeric) -> Numeric {
    const FC: Numeric = 0.5; // Forward bias coefficient

    let v_ratio = v_diode / vj;

    if v_ratio < FC {
        // Standard depletion capacitance formula
        let denom = Numeric::one() - v_ratio;
        cjo / denom.powf(m)
    } else {
        // Linearized region to prevent singularity
        let fc_factor = Numeric::one() - FC;
        let cjo_fc = cjo / fc_factor.powf(Numeric::one() + m);
        cjo_fc * m.mul_add(-v_ratio, fc_factor * (Numeric::one() + m))
    }
}

/// Diffusion capacitance (charge storage).
///
/// Models minority carrier charge storage in forward bias:
/// C_d = TT * dI_D/dV_D = TT * g_d
///
/// where TT is the transit time and g_d is the diffusion conductance.
fn diffusion_capacitance(
    v_diode: Numeric,
    is: Numeric,
    n: Numeric,
    tt: Numeric,
    vt: Numeric,
) -> Numeric {
    if v_diode > Numeric::zero() {
        let exp_arg = v_diode / (n * vt);
        let exp_v = limited_exp(exp_arg);
        let g_d = (is * exp_v) / (n * vt);
        tt * g_d
    } else {
        Numeric::zero()
    }
}

/// Total diode capacitance (depletion + diffusion).
///
/// Combines voltage-dependent depletion capacitance with diffusion capacitance.
/// Used in AC small-signal analysis.
pub fn total_capacitance(v_diode: Numeric, options: &DiodeOptions, vt: Numeric) -> Numeric {
    let c_depletion = junction_capacitance(v_diode, options.cjo, options.vj, options.m);
    let c_diffusion = diffusion_capacitance(v_diode, options.is, options.n, options.tt, vt);

    c_depletion + c_diffusion
}

impl DiodeBundle {
    /// Set small-signal AC mode with given conductance and capacitance.
    pub const fn set_ac_mode(&mut self, g: Numeric, c: Numeric) {
        self.ac_mode = Some(super::DiodeACParams { g, c });
    }

    /// Clear AC mode, returning to nonlinear DC mode.
    pub const fn clear_ac_mode(&mut self) {
        self.ac_mode = None;
    }

    /// Check if diode is in AC small-signal mode.
    pub const fn is_in_ac_mode(&self) -> bool {
        self.ac_mode.is_some()
    }

    /// Frequency-independent AC conductance stamp (`G`).
    pub fn ac_conductance_triples(&self) -> Triples<ComplexNumeric, 4> {
        use num::Complex;

        self.ac_mode.as_ref().map_or_else(
            || Triples::new(&[]),
            |params| self.stamp_ac_admittance(Complex::new(params.g, Numeric::zero())),
        )
    }

    /// Frequency-dependent AC susceptance stamp (`jωC`).
    pub fn ac_susceptance_triples(&self, freq: Numeric) -> Triples<ComplexNumeric, 4> {
        use num::Complex;

        self.ac_mode.as_ref().map_or_else(
            || Triples::new(&[]),
            |params| {
                let pi: Numeric = FloatConst::PI();
                let omega = Numeric::from(2.0) * pi * freq;
                let susceptance = omega * params.c; // B = ωC
                self.stamp_ac_admittance(Complex::new(Numeric::zero(), susceptance))
            },
        )
    }

    /// Stamp AC admittance matrix for diode at operating point.
    fn stamp_ac_admittance(&self, y: ComplexNumeric) -> Triples<ComplexNumeric, 4> {
        // Create admittance matrix stamps
        let stamp_both = |a_idx, c_idx| {
            let neg_y = -y;
            Triples::new(&[
                (a_idx, a_idx, y),
                (c_idx, c_idx, y),
                (a_idx, c_idx, neg_y),
                (c_idx, a_idx, neg_y),
            ])
        };
        let stamp_single = |idx| Triples::new(&[(idx, idx, y)]);

        crate::models::terminal_utils::match_two_terminal(
            self.a_idx(),
            self.c_idx(),
            stamp_both,
            stamp_single,
            stamp_single,
            || Triples::new(&[]),
        )
    }
}
