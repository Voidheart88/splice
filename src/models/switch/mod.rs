//! Voltage-controlled and Current-controlled Switch models
//!
//! Implements simple variable resistance switches with smooth transition
//! between ON and OFF states.

pub mod spice;
#[cfg(test)]
mod tests;

use num::Zero;
use std::collections::HashMap;
use std::sync::Arc;

use crate::frontends::spice::ModelParams;
use crate::models::pairs::Pairs;
use crate::models::triples::Triples;
use crate::spot::*;

/// Switch model parameters (ngspice compatible)
#[derive(Debug, Clone, PartialEq)]
pub struct SwitchOptions {
    pub on_resistance: Numeric,  // RON - ON resistance (Ω)
    pub off_resistance: Numeric, // ROFF - OFF resistance (Ω)
    pub vt: Numeric,             // VT - Threshold voltage (V)
    pub vh: Numeric,             // VH - Hysteresis voltage (V)
}

impl Default for SwitchOptions {
    fn default() -> Self {
        Self {
            on_resistance: 1.0,
            off_resistance: 1e12,
            vt: 0.0,
            vh: 0.0,
        }
    }
}

/// Voltage-controlled switch bundle
#[derive(Debug, Clone, PartialEq)]
pub struct SwBundle {
    pub name: Arc<str>,
    pub node1: Option<crate::models::Variable>,
    pub node2: Option<crate::models::Variable>,
    pub ctrl_p: Option<crate::models::Variable>, // Positive control
    pub ctrl_n: Option<crate::models::Variable>, // Negative control
    pub model_name: Option<Arc<str>>,
    pub options: SwitchOptions,
}

impl SwBundle {
    pub fn new(name: Arc<str>, model_name: Option<Arc<str>>, options: SwitchOptions) -> Self {
        Self {
            name,
            node1: None,
            node2: None,
            ctrl_p: None,
            ctrl_n: None,
            model_name,
            options,
        }
    }

    pub fn with_indices(
        name: Arc<str>,
        node1: Option<crate::models::Variable>,
        node2: Option<crate::models::Variable>,
        ctrl_p: Option<crate::models::Variable>,
        ctrl_n: Option<crate::models::Variable>,
        model_name: Option<Arc<str>>,
        options: SwitchOptions,
    ) -> Self {
        Self {
            name,
            node1,
            node2,
            ctrl_p,
            ctrl_n,
            model_name,
            options,
        }
    }

    /// Returns node1 index
    pub fn n1_idx(&self) -> Option<usize> {
        self.node1.as_ref().map(|v| v.idx())
    }

    /// Returns node2 index
    pub fn n2_idx(&self) -> Option<usize> {
        self.node2.as_ref().map(|v| v.idx())
    }

    /// Returns positive control index
    pub fn cp_idx(&self) -> Option<usize> {
        self.ctrl_p.as_ref().map(|v| v.idx())
    }

    /// Returns negative control index
    pub fn cn_idx(&self) -> Option<usize> {
        self.ctrl_n.as_ref().map(|v| v.idx())
    }

    /// Returns the element name
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Returns the triple indices for MNA stamping
    pub fn stamp_indices(&self) -> Option<crate::models::triples::StampIndices<4>> {
        use crate::models::triples::StampIndices;
        let n1 = self.n1_idx()?;
        let n2 = self.n2_idx()?;
        Some(StampIndices::new(&[(n1, n1), (n1, n2), (n2, n1), (n2, n2)]))
    }

    /// Resolve model parameters from SPICE .model directive
    /// Supports both ngspice (VT/VH) and legacy (VON/VOFF) parameter names
    pub fn resolve_model(&mut self, model_registry: &HashMap<String, ModelParams>) {
        if let Some(model_name) = &self.model_name
            && let Some(model_params) = model_registry.get(model_name.as_ref())
        {
            if let Some(ron) = model_params.extra.get("ron").copied() {
                self.options.on_resistance = ron;
            }
            if let Some(roff) = model_params.extra.get("roff").copied() {
                self.options.off_resistance = roff;
            }
            // VT/VH (ngspice standard) takes precedence over VON/VOFF (legacy)
            if let Some(von) = model_params.extra.get("von").copied() {
                self.options.vt = von;
            }
            if let Some(voff) = model_params.extra.get("voff").copied() {
                self.options.vh = voff.abs();
            }
            if let Some(vt) = model_params.extra.get("vt").copied() {
                self.options.vt = vt;
            }
            if let Some(vh) = model_params.extra.get("vh").copied() {
                self.options.vh = vh;
            }
        }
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
        crate::models::terminal_utils::match_two_terminal(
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

        crate::models::terminal_utils::match_two_terminal(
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
    pub fn nonlinear_stamps(&self, x_vec: &[Numeric]) -> (Triples<Numeric, 4>, Pairs<Numeric, 2>) {
        (self.triples(x_vec), self.pairs())
    }
}

/// Current-controlled switch bundle
#[derive(Debug, Clone, PartialEq)]
pub struct CswBundle {
    pub name: Arc<str>,
    pub node1: Option<crate::models::Variable>,
    pub node2: Option<crate::models::Variable>,
    pub control_vsource: Option<Arc<str>>, // Name of controlling voltage source
    pub control_branch_idx: Option<usize>, // Resolved MNA index of the control branch current
    pub model_name: Option<Arc<str>>,
    pub options: SwitchOptions,
}

impl CswBundle {
    pub fn new(name: Arc<str>, model_name: Option<Arc<str>>, options: SwitchOptions) -> Self {
        Self {
            name,
            node1: None,
            node2: None,
            control_vsource: None,
            control_branch_idx: None,
            model_name,
            options,
        }
    }

    pub fn with_indices(
        name: Arc<str>,
        node1: Option<crate::models::Variable>,
        node2: Option<crate::models::Variable>,
        control_vsource: Option<Arc<str>>,
        model_name: Option<Arc<str>>,
        options: SwitchOptions,
    ) -> Self {
        Self {
            name,
            node1,
            node2,
            control_vsource,
            control_branch_idx: None,
            model_name,
            options,
        }
    }

    /// Returns node1 index
    pub fn n1_idx(&self) -> Option<usize> {
        self.node1.as_ref().map(|v| v.idx())
    }

    /// Returns node2 index
    pub fn n2_idx(&self) -> Option<usize> {
        self.node2.as_ref().map(|v| v.idx())
    }

    /// Returns the element name
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Returns the triple indices for MNA stamping
    pub fn stamp_indices(&self) -> Option<crate::models::triples::StampIndices<4>> {
        use crate::models::triples::StampIndices;
        let n1 = self.n1_idx()?;
        let n2 = self.n2_idx()?;
        Some(StampIndices::new(&[(n1, n1), (n1, n2), (n2, n1), (n2, n2)]))
    }

    /// Resolve model parameters from SPICE .model directive
    /// Supports both ngspice (VT/VH) and legacy (ION/IOFF) parameter names
    pub fn resolve_model(&mut self, model_registry: &HashMap<String, ModelParams>) {
        if let Some(model_name) = &self.model_name
            && let Some(model_params) = model_registry.get(model_name.as_ref())
        {
            if let Some(ron) = model_params.extra.get("ron").copied() {
                self.options.on_resistance = ron;
            }
            if let Some(roff) = model_params.extra.get("roff").copied() {
                self.options.off_resistance = roff;
            }
            // VT/VH (ngspice standard) takes precedence over ION/IOFF (legacy)
            if let Some(ion) = model_params.extra.get("ion").copied() {
                self.options.vt = ion;
            }
            if let Some(ioff) = model_params.extra.get("ioff").copied() {
                self.options.vh = ioff.abs();
            }
            if let Some(vt) = model_params.extra.get("vt").copied() {
                self.options.vt = vt;
            }
            if let Some(vh) = model_params.extra.get("vh").copied() {
                self.options.vh = vh;
            }
            // IT/IH (ngspice CSW threshold/hysteresis current)
            if let Some(it) = model_params.extra.get("it").copied() {
                self.options.vt = it;
            }
            if let Some(ih) = model_params.extra.get("ih").copied() {
                self.options.vh = ih.abs();
            }
        }
    }

    /// Resolve the controlling voltage source branch to a variable index.
    pub fn set_control_branch(&mut self, branch_idx: Option<usize>) {
        self.control_branch_idx = branch_idx;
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
        crate::models::terminal_utils::match_two_terminal(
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

        crate::models::terminal_utils::match_two_terminal(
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
    pub fn nonlinear_stamps(&self, x_vec: &[Numeric]) -> (Triples<Numeric, 4>, Pairs<Numeric, 2>) {
        (self.triples(x_vec), self.pairs())
    }
}
