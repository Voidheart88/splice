/// The `VSourceStep` Module. This module encapsulates everything regarding a step voltage source bundle.
///
/// The stamps are grouped by contribution: [`constant`] holds the MNA
/// structure and the AC excitation, [`reactive`] the time-dependent source
/// value.
pub mod serde;
pub mod spice;

pub mod constant;
pub mod help;
pub mod reactive;

use super::*;
use std::sync::Arc;

/// A structure representing a step voltage source.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct VSourceStepBundle {
    name: Arc<str>,
    branch: Variable,
    node0: Option<Variable>,
    node1: Option<Variable>,
    initial_value: Numeric,
    final_value: Numeric,
    step_time: Numeric,
    ac_value: Option<Numeric>,
}

/// Builder for VSourceStepBundle
pub struct VSourceStepBuilder {
    name: Arc<str>,
    branch: Variable,
    node0: Option<Variable>,
    node1: Option<Variable>,
    initial_value: Numeric,
    final_value: Numeric,
    step_time: Numeric,
    ac_value: Option<Numeric>,
}

impl VSourceStepBundle {
    /// Creates a new VSourceStepBuilder with required parameters
    // Cannot be const: takes Arc<str> and Variable parameters (not const-constructible)
    pub const fn builder(name: Arc<str>, branch: Variable) -> VSourceStepBuilder {
        VSourceStepBuilder {
            name,
            branch,
            node0: None,
            node1: None,
            initial_value: 0.0,
            final_value: 0.0,
            step_time: 0.0,
            ac_value: None,
        }
    }

    /// Returns the name of the step voltage source.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Returns the AC excitation value, if specified.
    pub const fn ac_value(&self) -> Option<Numeric> {
        self.ac_value
    }

    /// Returns the index of the branch.
    pub const fn branch_idx(&self) -> usize {
        self.branch.idx()
    }

    /// Returns the index of node0 if it exists.
    pub fn node0_idx(&self) -> Option<usize> {
        self.node0.as_ref().map(|v| v.idx())
    }

    /// Returns the index of node1 if it exists.
    pub fn node1_idx(&self) -> Option<usize> {
        self.node1.as_ref().map(|v| v.idx())
    }

    /// Sets the voltage of the step voltage source.
    pub const fn set_voltage(&mut self, voltage: Numeric) {
        self.initial_value = voltage;
        self.final_value = voltage;
    }

    /// The value before the step.
    pub const fn initial_value(&self) -> Numeric {
        self.initial_value
    }

    /// The value from `step_time` on.
    pub const fn final_value(&self) -> Numeric {
        self.final_value
    }

    /// The time of the step.
    pub const fn step_time(&self) -> Numeric {
        self.step_time
    }
}

impl VSourceStepBuilder {
    // Cannot be const: Option<Variable> cannot be dropped in const contexts (Variable contains Arc)
    pub fn nodes(mut self, node0: Option<Variable>, node1: Option<Variable>) -> Self {
        self.node0 = node0;
        self.node1 = node1;
        self
    }

    pub const fn initial_value(mut self, val: Numeric) -> Self {
        self.initial_value = val;
        self
    }

    pub const fn final_value(mut self, val: Numeric) -> Self {
        self.final_value = val;
        self
    }

    pub const fn step_time(mut self, val: Numeric) -> Self {
        self.step_time = val;
        self
    }

    pub const fn ac_value(mut self, val: Option<Numeric>) -> Self {
        self.ac_value = val;
        self
    }

    pub fn build(self) -> VSourceStepBundle {
        VSourceStepBundle {
            name: self.name,
            branch: self.branch,
            node0: self.node0,
            node1: self.node1,
            initial_value: self.initial_value,
            final_value: self.final_value,
            step_time: self.step_time,
            ac_value: self.ac_value,
        }
    }
}

#[cfg(test)]
mod tests;
