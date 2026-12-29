//! Reactive MNA contributions of the Gummel-Poon BJT: the small-signal AC
//! model.
//!
//! The AC stamp is the hybrid-π linearization of the Gummel-Poon terminal
//! model at the operating point; `Bjt1Options` has no junction capacitances
//! yet (tracked in `docs/todo.md`).

use super::Bjt1Bundle;
use crate::models::Triples;
use crate::models::bjt::BJTACParams;
use crate::spot::Numeric;

/// Small-signal hybrid-π parameters from the Gummel-Poon derivatives.
///
/// The Jacobian entry of the terminal model is the sum of the two
/// junction derivatives, so `gm`/`gpi` combine them and `go` is the
/// (negated) base-collector derivative of the collector current. The
/// PNP sign cancels between voltage and current, as in the terminal
/// model.
pub fn bjt1_ac_params(
    options: &crate::models::bjt::Bjt1Options,
    v_be: Numeric,
    v_bc: Numeric,
    vt: Numeric,
) -> BJTACParams {
    let sign = options.transistor_type.sign();
    let gp = crate::models::bjt::bjt1::nonlinear::evaluate(options, v_be * sign, v_bc * sign, vt);
    BJTACParams {
        gm: gp.d_ic_dvbe + gp.d_ic_dvbc,
        gpi: gp.d_ib_dvbe + gp.d_ib_dvbc,
        go: gp.d_ic_dvbc,
        ..BJTACParams::default()
    }
}

impl Bjt1Bundle {
    /// Set small-signal AC mode parameters
    pub const fn set_ac_mode(&mut self, params: BJTACParams) {
        self.ac_mode = Some(params);
    }

    /// Clear AC mode, returning to nonlinear operation
    pub const fn clear_ac_mode(&mut self) {
        self.ac_mode = None;
    }

    /// Check if the BJT is in AC mode
    pub const fn is_in_ac_mode(&self) -> bool {
        self.ac_mode.is_some()
    }

    /// Small-signal hybrid-π parameters from the Gummel-Poon derivatives.
    ///
    /// The Jacobian entry of the terminal model is the sum of the two
    /// junction derivatives, so `gm`/`gpi` combine them and `go` is the
    /// (negated) base-collector derivative of the collector current. The
    /// PNP sign cancels between voltage and current, as in the terminal
    /// model.
    pub fn ac_params(&self, v_be: Numeric, v_bc: Numeric, vt: Numeric) -> BJTACParams {
        bjt1_ac_params(&self.value, v_be, v_bc, vt)
    }

    /// AC small-signal triples of the hybrid-π model.
    pub fn ac_triples(&self, params: &BJTACParams) -> Triples<Numeric, 16> {
        crate::models::bjt::hybrid_pi_triples(self.b_idx(), self.c_idx(), self.e_idx(), params)
    }
}
