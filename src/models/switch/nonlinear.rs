//! Nonlinear MNA contributions of the switches.
//!
//! The switch conductance follows the control voltage (or control current),
//! so it depends on the solution and is evaluated per Newton iteration.

use super::{CswBundle, SwBundle};
use crate::models::pairs::Pairs;
use crate::models::terminal_utils::match_two_terminal;
use crate::models::triples::StampIndices;
use crate::models::triples::Triples;
use crate::sim::integration::CompanionCoeffs;
use crate::spot::*;
use num::Zero;

impl SwBundle {
    /// Returns the triple indices for MNA stamping
    pub fn stamp_indices(&self) -> Option<StampIndices<4>> {
        let n1 = self.n1_idx()?;
        let n2 = self.n2_idx()?;
        Some(StampIndices::new(&[(n1, n1), (n1, n2), (n2, n1), (n2, n2)]))
    }

    /// Get control voltage from control terminals
    fn control_voltage(&self, x_vec: &[Numeric]) -> Numeric {
        let v_cp = self.cp_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let v_cn = self.cn_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        v_cp - v_cn
    }

    /// Compute switch conductance based on control voltage
    /// Uses smooth transition for Newton-Raphson convergence
    ///
    /// ngspice switch model:
    /// - g = GON when Vctrl > VT + VH
    /// - g = GOFF when Vctrl < VT - VH
    /// - Linear transition in between
    fn switch_conductance(&self, v_ctrl: Numeric) -> Numeric {
        let ron = self.options.on_resistance;
        let roff = self.options.off_resistance;
        let vt = self.options.vt;
        let vh = self.options.vh;

        let gon = 1.0 / ron;
        let goff = 1.0 / roff;

        if vh == 0.0 {
            // No hysteresis - sharp transition at VT
            if v_ctrl > vt {
                return gon;
            } else {
                return goff;
            }
        }

        // Transition region: [VT - VH, VT + VH]
        let v_low = vt - vh;
        let v_high = vt + vh;

        if v_ctrl <= v_low {
            goff
        } else if v_ctrl >= v_high {
            gon
        } else {
            // Linear interpolation in transition region
            let t = (v_ctrl - v_low) / (v_high - v_low);
            // Use log interpolation for numerical stability with large RON/ROFF ratios
            let log_gon = Numeric::ln(gon.max(1e-30));
            let log_goff = Numeric::ln(goff.max(1e-30));
            let log_g = t.mul_add(log_gon - log_goff, log_goff);
            // Exponentiate and add minimum conductance floor for numerical stability
            Numeric::exp(log_g).max(1e-15)
        }
    }

    /// Compute switch current for Newton-Raphson
    /// For a voltage-controlled resistor: I_eq = I(V) - G(V)*V = 0
    /// The nonlinearity is handled via triples (conductance stamping)
    pub fn pairs(&self) -> Pairs<Numeric, 2> {
        // Newton-Raphson companion model for linear resistor: I_eq = 0
        // The conductance is stamped separately via triples()
        match_two_terminal(
            self.n1_idx(),
            self.n2_idx(),
            |n1, n2| Pairs::new(&[(n1, Numeric::zero()), (n2, Numeric::zero())]),
            |n1| Pairs::new(&[(n1, Numeric::zero())]),
            |n2| Pairs::new(&[(n2, Numeric::zero())]),
            || Pairs::new(&[]),
        )
    }

    /// Compute switch conductances for Newton-Raphson
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 4> {
        let v_ctrl = self.control_voltage(x_vec);
        let g = self.switch_conductance(v_ctrl);

        match_two_terminal(
            self.n1_idx(),
            self.n2_idx(),
            |n1, n2| Triples::new(&[(n1, n1, g), (n1, n2, -g), (n2, n1, -g), (n2, n2, g)]),
            |n1| Triples::new(&[(n1, n1, g)]),
            |n2| Triples::new(&[(n2, n2, g)]),
            || Triples::new(&[]),
        )
    }

    /// Returns the Jacobian and companion-current stamps.
    ///
    /// The companion currents of the switch are zero (pure conductance), so
    /// only the conductance needs the solution.
    pub fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        _: &CompanionCoeffs,
        _: &[Numeric],
    ) -> (Triples<Numeric, 4>, Pairs<Numeric, 2>) {
        (self.triples(x_vec), self.pairs())
    }

    /// Small-signal parameter: the conductance at the control voltage `v_ctrl`.
    pub fn ac_params(&self, v_ctrl: Numeric) -> Numeric {
        self.switch_conductance(v_ctrl)
    }

    /// Freeze the conductance extracted at the operating point.
    pub const fn set_ac_mode(&mut self, conductance: Numeric) {
        self.ac_mode = Some(conductance);
    }

    /// Conductance triples for AC analysis: the OP-frozen conductance.
    ///
    /// Without an extracted operating point (direct calls outside the AC
    /// flow) the zero-control conductance keeps the previous behaviour.
    pub fn ac_triples(&self) -> Triples<Numeric, 4> {
        let g = self
            .ac_mode
            .unwrap_or_else(|| self.switch_conductance(Numeric::zero()));
        self.conductance_triples(g)
    }

    /// Conductance triples for a given conductance value.
    fn conductance_triples(&self, g: Numeric) -> Triples<Numeric, 4> {
        match_two_terminal(
            self.n1_idx(),
            self.n2_idx(),
            |n1, n2| Triples::new(&[(n1, n1, g), (n1, n2, -g), (n2, n1, -g), (n2, n2, g)]),
            |n1| Triples::new(&[(n1, n1, g)]),
            |n2| Triples::new(&[(n2, n2, g)]),
            || Triples::new(&[]),
        )
    }
}

impl CswBundle {
    /// Returns the triple indices for MNA stamping
    pub fn stamp_indices(&self) -> Option<StampIndices<4>> {
        let n1 = self.n1_idx()?;
        let n2 = self.n2_idx()?;
        Some(StampIndices::new(&[(n1, n1), (n1, n2), (n2, n1), (n2, n2)]))
    }

    /// Get control current from the controlling voltage source branch
    fn control_current(&self, x_vec: &[Numeric]) -> Numeric {
        self.control_branch_idx
            .map_or_else(Numeric::zero, |idx| x_vec[idx])
    }

    /// Compute switch conductance based on control current
    /// Uses smooth transition for Newton-Raphson convergence
    fn switch_conductance(&self, i_ctrl: Numeric) -> Numeric {
        let ron = self.options.on_resistance;
        let roff = self.options.off_resistance;
        let vt = self.options.vt;
        let vh = self.options.vh;

        let gon = 1.0 / ron;
        let goff = 1.0 / roff;

        if vh == 0.0 {
            if i_ctrl > vt {
                return gon;
            } else {
                return goff;
            }
        }

        let i_low = vt - vh;
        let i_high = vt + vh;

        if i_ctrl <= i_low {
            goff
        } else if i_ctrl >= i_high {
            gon
        } else {
            let t = (i_ctrl - i_low) / (i_high - i_low);
            let log_gon = Numeric::ln(gon.max(1e-30));
            let log_goff = Numeric::ln(goff.max(1e-30));
            let log_g = t.mul_add(log_gon - log_goff, log_goff);
            Numeric::exp(log_g).max(1e-15)
        }
    }

    /// Compute switch current for Newton-Raphson
    /// For a current-controlled resistor: I_eq = I(V) - G(V)*V = 0
    /// The nonlinearity is handled via triples (conductance stamping)
    pub fn pairs(&self) -> Pairs<Numeric, 2> {
        // Newton-Raphson companion model for linear resistor: I_eq = 0
        // The conductance is stamped separately via triples()
        match_two_terminal(
            self.n1_idx(),
            self.n2_idx(),
            |n1, n2| Pairs::new(&[(n1, Numeric::zero()), (n2, Numeric::zero())]),
            |n1| Pairs::new(&[(n1, Numeric::zero())]),
            |n2| Pairs::new(&[(n2, Numeric::zero())]),
            || Pairs::new(&[]),
        )
    }

    /// Compute switch conductances for Newton-Raphson
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 4> {
        let i_ctrl = self.control_current(x_vec);
        let g = self.switch_conductance(i_ctrl);

        match_two_terminal(
            self.n1_idx(),
            self.n2_idx(),
            |n1, n2| Triples::new(&[(n1, n1, g), (n1, n2, -g), (n2, n1, -g), (n2, n2, g)]),
            |n1| Triples::new(&[(n1, n1, g)]),
            |n2| Triples::new(&[(n2, n2, g)]),
            || Triples::new(&[]),
        )
    }

    /// Returns the Jacobian and companion-current stamps.
    ///
    /// The companion currents of the switch are zero (pure conductance), so
    /// only the conductance needs the solution.
    pub fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        _: &CompanionCoeffs,
        _: &[Numeric],
    ) -> (Triples<Numeric, 4>, Pairs<Numeric, 2>) {
        (self.triples(x_vec), self.pairs())
    }

    /// Small-signal parameter: the conductance at the control current `i_ctrl`.
    pub fn ac_params(&self, i_ctrl: Numeric) -> Numeric {
        self.switch_conductance(i_ctrl)
    }

    /// Freeze the conductance extracted at the operating point.
    pub const fn set_ac_mode(&mut self, conductance: Numeric) {
        self.ac_mode = Some(conductance);
    }

    /// Conductance triples for AC analysis: the OP-frozen conductance.
    ///
    /// Without an extracted operating point (direct calls outside the AC
    /// flow) the zero-control conductance keeps the previous behaviour.
    pub fn ac_triples(&self) -> Triples<Numeric, 4> {
        let g = self
            .ac_mode
            .unwrap_or_else(|| self.switch_conductance(Numeric::zero()));
        self.conductance_triples(g)
    }

    /// Conductance triples for a given conductance value.
    fn conductance_triples(&self, g: Numeric) -> Triples<Numeric, 4> {
        match_two_terminal(
            self.n1_idx(),
            self.n2_idx(),
            |n1, n2| Triples::new(&[(n1, n1, g), (n1, n2, -g), (n2, n1, -g), (n2, n2, g)]),
            |n1| Triples::new(&[(n1, n1, g)]),
            |n2| Triples::new(&[(n2, n2, g)]),
            || Triples::new(&[]),
        )
    }
}

#[cfg(test)]
mod tests;
