//! Nonlinear MNA contributions of the switches.
//!
//! The switch conductance follows the control voltage (or control current),
//! so it depends on the solution and is evaluated per Newton iteration.
//!
//! The evaluation is data-taking: the free functions below work on the
//! terminal indices and the packed [`SwitchOptions`], the device store
//! calls them per switch; the bundle methods delegate to them. The two
//! switches share the conductance law and the stamp shapes - Sw reads a
//! control voltage between two nodes, Csw the branch current of a
//! controlling voltage source.

use super::{CswBundle, SwBundle, SwitchOptions};
use crate::models::pairs::Pairs;
use crate::models::terminal_utils::match_two_terminal;
use crate::models::triples::StampIndices;
use crate::models::triples::Triples;
use crate::sim::integration::CompanionCoeffs;
use crate::spot::*;
use num::Zero;

/// The switch conductance law: GON above the threshold+hysteresis window,
/// GOFF below it, a log-interpolated transition in between.
///
/// `control` is the control voltage (Sw) or the control current (Csw).
pub fn conductance(options: &SwitchOptions, control: Numeric) -> Numeric {
    let ron = options.on_resistance;
    let roff = options.off_resistance;
    let vt = options.vt;
    let vh = options.vh;

    let gon = 1.0 / ron;
    let goff = 1.0 / roff;

    if vh == 0.0 {
        // No hysteresis - sharp transition at VT
        if control > vt {
            return gon;
        } else {
            return goff;
        }
    }

    // Transition region: [VT - VH, VT + VH]
    let v_low = vt - vh;
    let v_high = vt + vh;

    if control <= v_low {
        goff
    } else if control >= v_high {
        gon
    } else {
        // Linear interpolation in transition region
        let t = (control - v_low) / (v_high - v_low);
        // Use log interpolation for numerical stability with large RON/ROFF ratios
        let log_gon = Numeric::ln(gon.max(1e-30));
        let log_goff = Numeric::ln(goff.max(1e-30));
        let log_g = t.mul_add(log_gon - log_goff, log_goff);
        // Exponentiate and add minimum conductance floor for numerical stability
        Numeric::exp(log_g).max(1e-15)
    }
}

/// The conductance stamp between the two switch nodes.
pub fn conductance_triples(nodes: [Option<usize>; 2], g: Numeric) -> Triples<Numeric, 4> {
    let [n1, n2] = nodes;
    match_two_terminal(
        n1,
        n2,
        |n1, n2| Triples::new(&[(n1, n1, g), (n1, n2, -g), (n2, n1, -g), (n2, n2, g)]),
        |n1| Triples::new(&[(n1, n1, g)]),
        |n2| Triples::new(&[(n2, n2, g)]),
        || Triples::new(&[]),
    )
}

/// The zero companion-current pairs of a switch (pure conductance).
fn zero_pairs(nodes: [Option<usize>; 2]) -> Pairs<Numeric, 2> {
    let [n1, n2] = nodes;
    match_two_terminal(
        n1,
        n2,
        |n1, n2| Pairs::new(&[(n1, Numeric::zero()), (n2, Numeric::zero())]),
        |n1| Pairs::new(&[(n1, Numeric::zero())]),
        |n2| Pairs::new(&[(n2, Numeric::zero())]),
        || Pairs::new(&[]),
    )
}

/// The control voltage between the two control terminals of a Sw.
fn control_voltage(ctrl: [Option<usize>; 2], x_vec: &[Numeric]) -> Numeric {
    let [cp, cn] = ctrl;
    let v_cp = cp.map_or_else(Numeric::zero, |idx| x_vec[idx]);
    let v_cn = cn.map_or_else(Numeric::zero, |idx| x_vec[idx]);
    v_cp - v_cn
}

/// The control current of the controlling voltage source branch of a Csw.
fn control_current(control_branch: Option<usize>, x_vec: &[Numeric]) -> Numeric {
    control_branch.map_or_else(Numeric::zero, |idx| x_vec[idx])
}

/// The data-taking form of [`SwBundle::nonlinear_stamps`]: the conductance
/// stamps from one evaluation, for the given switch nodes `(node1, node2)`,
/// control terminals `(ctrl_p, ctrl_n)` and options. The device store
/// calls this per switch.
pub fn sw_nonlinear_stamps_for(
    options: &SwitchOptions,
    nodes: [Option<usize>; 2],
    ctrl: [Option<usize>; 2],
    x_vec: &[Numeric],
) -> (Triples<Numeric, 4>, Pairs<Numeric, 2>) {
    let g = conductance(options, control_voltage(ctrl, x_vec));
    (conductance_triples(nodes, g), zero_pairs(nodes))
}

/// The data-taking form of [`CswBundle::nonlinear_stamps`]: the
/// conductance stamps from one evaluation, for the given switch nodes
/// `(node1, node2)`, the controlling voltage source branch and options.
/// The device store calls this per switch.
pub fn csw_nonlinear_stamps_for(
    options: &SwitchOptions,
    nodes: [Option<usize>; 2],
    control_branch: Option<usize>,
    x_vec: &[Numeric],
) -> (Triples<Numeric, 4>, Pairs<Numeric, 2>) {
    let g = conductance(options, control_current(control_branch, x_vec));
    (conductance_triples(nodes, g), zero_pairs(nodes))
}

impl SwBundle {
    /// Returns the triple indices for MNA stamping
    pub fn stamp_indices(&self) -> Option<StampIndices<4>> {
        let n1 = self.n1_idx()?;
        let n2 = self.n2_idx()?;
        Some(StampIndices::new(&[(n1, n1), (n1, n2), (n2, n1), (n2, n2)]))
    }

    /// Get control voltage from control terminals (see the free function).
    fn control_voltage(&self, x_vec: &[Numeric]) -> Numeric {
        control_voltage([self.cp_idx(), self.cn_idx()], x_vec)
    }

    /// Compute switch conductance based on control voltage
    /// Uses smooth transition for Newton-Raphson convergence
    /// (see the free function).
    fn switch_conductance(&self, v_ctrl: Numeric) -> Numeric {
        conductance(&self.options, v_ctrl)
    }

    /// Compute switch current for Newton-Raphson
    /// For a voltage-controlled resistor: I_eq = I(V) - G(V)*V = 0
    /// The nonlinearity is handled via triples (conductance stamping)
    pub fn pairs(&self) -> Pairs<Numeric, 2> {
        zero_pairs([self.n1_idx(), self.n2_idx()])
    }

    /// Compute switch conductances for Newton-Raphson
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 4> {
        let v_ctrl = self.control_voltage(x_vec);
        let g = self.switch_conductance(v_ctrl);
        conductance_triples([self.n1_idx(), self.n2_idx()], g)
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
        sw_nonlinear_stamps_for(
            &self.options,
            [self.n1_idx(), self.n2_idx()],
            [self.cp_idx(), self.cn_idx()],
            x_vec,
        )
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

    /// Conductance triples for a given conductance value
    /// (see the free function).
    fn conductance_triples(&self, g: Numeric) -> Triples<Numeric, 4> {
        conductance_triples([self.n1_idx(), self.n2_idx()], g)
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
    /// (see the free function).
    fn control_current(&self, x_vec: &[Numeric]) -> Numeric {
        control_current(self.control_branch_idx, x_vec)
    }

    /// Compute switch conductance based on control current
    /// Uses smooth transition for Newton-Raphson convergence
    /// (see the free function).
    fn switch_conductance(&self, i_ctrl: Numeric) -> Numeric {
        conductance(&self.options, i_ctrl)
    }

    /// Compute switch current for Newton-Raphson
    /// For a current-controlled resistor: I_eq = I(V) - G(V)*V = 0
    /// The nonlinearity is handled via triples (conductance stamping)
    pub fn pairs(&self) -> Pairs<Numeric, 2> {
        zero_pairs([self.n1_idx(), self.n2_idx()])
    }

    /// Compute switch conductances for Newton-Raphson
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 4> {
        let i_ctrl = self.control_current(x_vec);
        let g = self.switch_conductance(i_ctrl);
        conductance_triples([self.n1_idx(), self.n2_idx()], g)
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
        csw_nonlinear_stamps_for(
            &self.options,
            [self.n1_idx(), self.n2_idx()],
            self.control_branch_idx,
            x_vec,
        )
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

    /// Conductance triples for a given conductance value
    /// (see the free function).
    fn conductance_triples(&self, g: Numeric) -> Triples<Numeric, 4> {
        conductance_triples([self.n1_idx(), self.n2_idx()], g)
    }
}

#[cfg(test)]
mod tests;
