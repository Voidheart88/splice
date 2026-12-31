/// The `VSourceSin` Module. This module encapsulates everything regarding a sinusoidal voltage source bundle.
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

/// A structure representing a sinusoidal voltage source.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct VSourceSinBundle {
    name: Arc<str>,
    branch: Variable,
    node0: Option<Variable>,
    node1: Option<Variable>,
    dc_offset: Numeric,
    amplitude: Numeric,
    frequency: Numeric,
    phase: Numeric,
    ac_value: Option<Numeric>,
}

/// Builder for VSourceSinBundle
pub struct VSourceSinBuilder {
    name: Arc<str>,
    branch: Variable,
    node0: Option<Variable>,
    node1: Option<Variable>,
    dc_offset: Numeric,
    amplitude: Numeric,
    frequency: Numeric,
    phase: Numeric,
    ac_value: Option<Numeric>,
}

impl VSourceSinBundle {
    /// Creates a new VSourceSinBuilder with required parameters
    // Cannot be const: takes Arc<str> and Variable parameters (not const-constructible)
    pub const fn builder(name: Arc<str>, branch: Variable) -> VSourceSinBuilder {
        VSourceSinBuilder {
            name,
            branch,
            node0: None,
            node1: None,
            dc_offset: 0.0,
            amplitude: 0.0,
            frequency: 0.0,
            phase: 0.0,
            ac_value: None,
        }
    }

    /// Returns the name of the sinusoidal voltage source.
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

    /// Sets the voltage of the sinusoidal voltage source.
    pub const fn set_voltage(&mut self, voltage: Numeric) {
        self.dc_offset = voltage;
    }

    /// The DC offset of the sinusoidal source.
    pub const fn dc_offset(&self) -> Numeric {
        self.dc_offset
    }

    /// The amplitude of the sinusoidal source.
    pub const fn amplitude(&self) -> Numeric {
        self.amplitude
    }

    /// The frequency of the sinusoidal source.
    pub const fn frequency(&self) -> Numeric {
        self.frequency
    }

    /// The phase of the sinusoidal source (radians).
    pub const fn phase(&self) -> Numeric {
        self.phase
    }
}

impl VSourceSinBuilder {
    // Cannot be const: Option<Variable> cannot be dropped in const contexts (Variable contains Arc)
    pub fn nodes(mut self, node0: Option<Variable>, node1: Option<Variable>) -> Self {
        self.node0 = node0;
        self.node1 = node1;
        self
    }

    pub const fn dc_offset(mut self, val: Numeric) -> Self {
        self.dc_offset = val;
        self
    }

    pub const fn amplitude(mut self, val: Numeric) -> Self {
        self.amplitude = val;
        self
    }

    pub const fn frequency(mut self, val: Numeric) -> Self {
        self.frequency = val;
        self
    }

    pub const fn phase(mut self, val: Numeric) -> Self {
        self.phase = val;
        self
    }

    pub const fn ac_value(mut self, val: Option<Numeric>) -> Self {
        self.ac_value = val;
        self
    }

    pub fn build(self) -> VSourceSinBundle {
        VSourceSinBundle {
            name: self.name,
            branch: self.branch,
            node0: self.node0,
            node1: self.node1,
            dc_offset: self.dc_offset,
            amplitude: self.amplitude,
            frequency: self.frequency,
            phase: self.phase,
            ac_value: self.ac_value,
        }
    }
}

#[cfg(test)]
mod tests;
