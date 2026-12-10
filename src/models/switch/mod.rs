//! Voltage-controlled and Current-controlled Switch models
//!
//! Implements simple variable resistance switches with smooth transition
//! between ON and OFF states.

pub mod spice;
#[cfg(test)]
mod tests;

/// Current-controlled switch bundle
#[derive(Debug, Clone, PartialEq)]
pub struct CswBundle {
    pub name: Arc<str>,
    pub node1: Option<crate::models::Variable>,
    pub node2: Option<crate::models::Variable>,
    pub control_vsource: Option<Arc<str>>,  // Name of controlling voltage source
    pub model_name: Option<Arc<str>>,
    pub options: SwitchOptions,
}

impl CswBundle {
    pub fn new(
        name: Arc<str>,
        model_name: Option<Arc<str>>,
        options: SwitchOptions,
    ) -> Self {
        Self {
            name,
            node1: None,
            node2: None,
            control_vsource: None,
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
    pub fn triple_idx(&self) -> Option<crate::models::triples::TripleIdx<4>> {
        use crate::models::triples::TripleIdx;
        let n1 = self.n1_idx()?;
        let n2 = self.n2_idx()?;
        Some(TripleIdx::new(&[
            (n1, n1), (n1, n2),
            (n2, n1), (n2, n2),
        ]))
    }

    /// Resolve model parameters from SPICE .model directive
    pub fn resolve_model(
        &mut self,
        model_registry: &HashMap<String, ModelParams>,
    ) {
        if let Some(model_name) = &self.model_name
            && let Some(model_params) = model_registry.get(model_name.as_ref())
        {
            if let Some(ron) = model_params.extra.get("ron").copied() {
                self.options.on_resistance = ron;
            }
            if let Some(roff) = model_params.extra.get("roff").copied() {
                self.options.off_resistance = roff;
            }
            if let Some(ion) = model_params.extra.get("ion").copied() {
                self.options.on_voltage = ion;  // Reuse on_voltage for ion
            }
            if let Some(ioff) = model_params.extra.get("ioff").copied() {
                self.options.off_voltage = ioff;  // Reuse off_voltage for ioff
            }
        }
    }

    /// Compute switch conductance based on control current
    fn switch_conductance(&self, i_ctrl: Numeric) -> Numeric {
        let ron = self.options.on_resistance;
        let roff = self.options.off_resistance;
        let ion = self.options.on_voltage;  // Reused for ion
        let ioff = self.options.off_voltage;  // Reused for ioff

        let gon = 1.0 / ron;
        let goff = 1.0 / roff;

        if ion == ioff {
            return gon;
        }

        let i_ratio = (i_ctrl - ioff) / (ion - ioff);
        let t = i_ratio.max(0.0).min(1.0);
        goff + t * (gon - goff)
    }

    /// Compute switch current and conductance
    pub fn pairs(&self, x_vec: &[Numeric], i_ctrl: Numeric) -> Pairs<Numeric, 2> {
        let n1_voltage = self.n1_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let n2_voltage = self.n2_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        
        let g = self.switch_conductance(i_ctrl);
        
        let v_switch = n1_voltage - n2_voltage;
        let i = g * v_switch;

        crate::models::terminal_utils::match_two_terminal(
            self.n1_idx(),
            self.n2_idx(),
            |n1, n2| Pairs::new(&[(n1, i), (n2, -i)]),
            |n1| Pairs::new(&[(n1, i)]),
            |n2| Pairs::new(&[(n2, -i)]),
            || Pairs::new(&[]),
        )
    }

    /// Compute switch conductances for Newton-Raphson
    pub fn triples(&self, x_vec: &[Numeric], i_ctrl: Numeric) -> Triples<Numeric, 4> {
        let _n1_voltage = self.n1_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let _n2_voltage = self.n2_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        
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
}

use num::Zero;
use std::collections::HashMap;
use std::sync::Arc;

use crate::frontends::spice::ModelParams;
use crate::models::pairs::Pairs;
use crate::models::triples::Triples;
use crate::spot::*;

/// Switch model parameters
#[derive(Debug, Clone, PartialEq)]
pub struct SwitchOptions {
    pub on_resistance: Numeric,    // RON - ON resistance (Ω)
    pub off_resistance: Numeric,   // ROFF - OFF resistance (Ω)
    pub on_voltage: Numeric,       // VON - Control voltage for ON state (V)
    pub off_voltage: Numeric,      // VOFF - Control voltage for OFF state (V)
}

impl Default for SwitchOptions {
    fn default() -> Self {
        Self {
            on_resistance: 1.0,
            off_resistance: 1e12,
            on_voltage: 0.0,
            off_voltage: 0.0,
        }
    }
}

/// Voltage-controlled switch bundle
#[derive(Debug, Clone, PartialEq)]
pub struct SwBundle {
    pub name: Arc<str>,
    pub node1: Option<crate::models::Variable>,
    pub node2: Option<crate::models::Variable>,
    pub ctrl_p: Option<crate::models::Variable>,  // Positive control
    pub ctrl_n: Option<crate::models::Variable>,  // Negative control
    pub model_name: Option<Arc<str>>,
    pub options: SwitchOptions,
}

impl SwBundle {
    pub fn new(
        name: Arc<str>,
        model_name: Option<Arc<str>>,
        options: SwitchOptions,
    ) -> Self {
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
    pub fn triple_idx(&self) -> Option<crate::models::triples::TripleIdx<4>> {
        use crate::models::triples::TripleIdx;
        let n1 = self.n1_idx()?;
        let n2 = self.n2_idx()?;
        Some(TripleIdx::new(&[
            (n1, n1), (n1, n2),
            (n2, n1), (n2, n2),
        ]))
    }

    /// Resolve model parameters from SPICE .model directive
    pub fn resolve_model(
        &mut self,
        model_registry: &HashMap<String, ModelParams>,
    ) {
        if let Some(model_name) = &self.model_name
            && let Some(model_params) = model_registry.get(model_name.as_ref())
        {
            if let Some(ron) = model_params.extra.get("ron").copied() {
                self.options.on_resistance = ron;
            }
            if let Some(roff) = model_params.extra.get("roff").copied() {
                self.options.off_resistance = roff;
            }
            if let Some(von) = model_params.extra.get("von").copied() {
                self.options.on_voltage = von;
            }
            if let Some(voff) = model_params.extra.get("voff").copied() {
                self.options.off_voltage = voff;
            }
        }
    }

    /// Compute switch conductance based on control voltage
    /// Uses smooth transition for Newton-Raphson convergence
    fn switch_conductance(&self, v_ctrl: Numeric) -> Numeric {
        let ron = self.options.on_resistance;
        let roff = self.options.off_resistance;
        let von = self.options.on_voltage;
        let voff = self.options.off_voltage;

        let gon = 1.0 / ron;
        let goff = 1.0 / roff;

        if von == voff {
            // Degenerate case - constant conductance
            return gon;
        }

        // Smooth transition using sigmoid-like function
        let v_ratio = (v_ctrl - voff) / (von - voff);
        
        // Clamp to [0, 1] range
        let t = v_ratio.max(0.0).min(1.0);
        
        // Interpolate conductance smoothly
        goff + t * (gon - goff)
    }

    /// Compute switch current and conductance
    pub fn pairs(&self, x_vec: &[Numeric]) -> Pairs<Numeric, 2> {
        let n1_voltage = self.n1_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let n2_voltage = self.n2_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        
        let v_ctrl = self.control_voltage(x_vec);
        let g = self.switch_conductance(v_ctrl);
        
        let v_switch = n1_voltage - n2_voltage;
        let i = g * v_switch;

        crate::models::terminal_utils::match_two_terminal(
            self.n1_idx(),
            self.n2_idx(),
            |n1, n2| Pairs::new(&[(n1, i), (n2, -i)]),
            |n1| Pairs::new(&[(n1, i)]),
            |n2| Pairs::new(&[(n2, -i)]),
            || Pairs::new(&[]),
        )
    }

    /// Compute switch conductances for Newton-Raphson
    pub fn triples(&self, x_vec: &[Numeric]) -> Triples<Numeric, 4> {
        let _n1_voltage = self.n1_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let _n2_voltage = self.n2_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        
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

    /// Get control voltage
    fn control_voltage(&self, x_vec: &[Numeric]) -> Numeric {
        let v_cp = self.cp_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        let v_cn = self.cn_idx().map_or_else(Numeric::zero, |idx| x_vec[idx]);
        v_cp - v_cn
    }
}
