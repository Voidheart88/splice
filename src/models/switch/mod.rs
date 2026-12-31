//! Voltage-controlled and Current-controlled Switch models
//!
//! Implements simple variable resistance switches with smooth transition
//! between ON and OFF states.
//!
//! The stamps are grouped by contribution in [`nonlinear`] - the switch
//! conductance depends on the control voltage or current.

pub mod spice;

pub mod help;
pub mod nonlinear;

use std::collections::HashMap;
use std::sync::Arc;

use crate::frontends::spice::ModelParams;
use crate::models::Variable;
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
    pub node1: Option<Variable>,
    pub node2: Option<Variable>,
    pub ctrl_p: Option<Variable>, // Positive control
    pub ctrl_n: Option<Variable>, // Negative control
    pub model_name: Option<Arc<str>>,
    pub options: SwitchOptions,
    /// Conductance frozen at the operating point for AC analysis
    /// (`SwACParams` equivalent: the switch is a pure conductance, so its
    /// small-signal stamp is the OP conductance).
    pub ac_mode: Option<Numeric>,
}

impl SwBundle {
    pub const fn new(name: Arc<str>, model_name: Option<Arc<str>>, options: SwitchOptions) -> Self {
        Self {
            name,
            node1: None,
            node2: None,
            ctrl_p: None,
            ctrl_n: None,
            model_name,
            options,
            ac_mode: None,
        }
    }

    pub const fn with_indices(
        name: Arc<str>,
        node1: Option<Variable>,
        node2: Option<Variable>,
        ctrl_p: Option<Variable>,
        ctrl_n: Option<Variable>,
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
            ac_mode: None,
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

    /// Resolve model parameters from SPICE .model directive
    /// Supports both ngspice (VT/VH) and legacy (VON/VOFF) parameter names
    pub fn resolve_model(&mut self, model_registry: &HashMap<String, ModelParams>) {
        sw_resolve_model(
            self.model_name.as_deref(),
            model_registry,
            &mut self.options,
        );
    }
}

/// Current-controlled switch bundle
#[derive(Debug, Clone, PartialEq)]
pub struct CswBundle {
    pub name: Arc<str>,
    pub node1: Option<Variable>,
    pub node2: Option<Variable>,
    pub control_vsource: Option<Arc<str>>, // Name of controlling voltage source
    pub control_branch_idx: Option<usize>, // Resolved MNA index of the control branch current
    pub model_name: Option<Arc<str>>,
    pub options: SwitchOptions,
    /// Conductance frozen at the operating point for AC analysis.
    pub ac_mode: Option<Numeric>,
}

impl CswBundle {
    pub const fn new(name: Arc<str>, model_name: Option<Arc<str>>, options: SwitchOptions) -> Self {
        Self {
            name,
            node1: None,
            node2: None,
            control_vsource: None,
            control_branch_idx: None,
            model_name,
            options,
            ac_mode: None,
        }
    }

    pub const fn with_indices(
        name: Arc<str>,
        node1: Option<Variable>,
        node2: Option<Variable>,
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
            ac_mode: None,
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

    /// Resolve model parameters from SPICE .model directive
    /// Supports both ngspice (VT/VH) and legacy (ION/IOFF) parameter names
    pub fn resolve_model(&mut self, model_registry: &HashMap<String, ModelParams>) {
        csw_resolve_model(
            self.model_name.as_deref(),
            model_registry,
            &mut self.options,
        );
    }

    /// Resolve the controlling voltage source branch to a variable index.
    pub const fn set_control_branch(&mut self, branch_idx: Option<usize>) {
        self.control_branch_idx = branch_idx;
    }
}

/// Resolves model parameters from the registry (free function).
///
/// The established free-function pattern: the device store's setup path
/// calls it per device, the bundle's `resolve_model` delegates to it.
pub fn sw_resolve_model(
    model_name: Option<&str>,
    model_registry: &HashMap<String, ModelParams>,
    options: &mut SwitchOptions,
) {
    if let Some(model_name) = model_name
        && let Some(model_params) = model_registry.get(model_name).or_else(|| {
            model_registry
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(model_name))
                .map(|(_, value)| value)
        })
    {
        if let Some(ron) = model_params.params.get("ron").copied() {
            options.on_resistance = ron;
        }
        if let Some(roff) = model_params.params.get("roff").copied() {
            options.off_resistance = roff;
        }
        // VT/VH (ngspice standard) takes precedence over VON/VOFF (legacy)
        if let Some(von) = model_params.params.get("von").copied() {
            options.vt = von;
        }
        if let Some(voff) = model_params.params.get("voff").copied() {
            options.vh = voff.abs();
        }
        if let Some(vt) = model_params.params.get("vt").copied() {
            options.vt = vt;
        }
        if let Some(vh) = model_params.params.get("vh").copied() {
            options.vh = vh;
        }
    }
}

/// Resolves model parameters from the registry (free function).
///
/// The established free-function pattern: the device store's setup path
/// calls it per device, the bundle's `resolve_model` delegates to it.
pub fn csw_resolve_model(
    model_name: Option<&str>,
    model_registry: &HashMap<String, ModelParams>,
    options: &mut SwitchOptions,
) {
    if let Some(model_name) = model_name
        && let Some(model_params) = model_registry.get(model_name).or_else(|| {
            model_registry
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(model_name))
                .map(|(_, value)| value)
        })
    {
        if let Some(ron) = model_params.params.get("ron").copied() {
            options.on_resistance = ron;
        }
        if let Some(roff) = model_params.params.get("roff").copied() {
            options.off_resistance = roff;
        }
        // VT/VH (ngspice standard) takes precedence over ION/IOFF (legacy)
        if let Some(ion) = model_params.params.get("ion").copied() {
            options.vt = ion;
        }
        if let Some(ioff) = model_params.params.get("ioff").copied() {
            options.vh = ioff.abs();
        }
        if let Some(vt) = model_params.params.get("vt").copied() {
            options.vt = vt;
        }
        if let Some(vh) = model_params.params.get("vh").copied() {
            options.vh = vh;
        }
        // IT/IH (ngspice CSW threshold/hysteresis current)
        if let Some(it) = model_params.params.get("it").copied() {
            options.vt = it;
        }
        if let Some(ih) = model_params.params.get("ih").copied() {
            options.vh = ih.abs();
        }
    }
}

#[cfg(test)]
mod tests;
