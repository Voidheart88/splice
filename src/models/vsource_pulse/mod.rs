/// The `VSourcePulse` Module. This module encapsulates everything regarding a pulse voltage source bundle.
///
/// The stamps are grouped by contribution: [`constant`] holds the MNA
/// structure and the AC excitation, [`reactive`] the pulse waveform.
pub mod serde;
pub mod spice;

pub mod constant;
pub mod help;
pub mod reactive;

use super::*;
use std::sync::Arc;

/// A structure representing a pulse voltage source.
///
/// The pulse voltage source generates a pulsed voltage waveform with the following parameters:
/// - Starts at `initial_value`
/// - After `delay_time`, rises to `pulsed_value` over `rise_time`
/// - Stays at `pulsed_value` for `pulse_width`
/// - Falls back to `initial_value` over `fall_time`
/// - Repeats every period
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct VSourcePulseBundle {
    name: Arc<str>,
    branch: Variable,
    node0: Option<Variable>,
    node1: Option<Variable>,
    initial_value: Numeric,
    pulsed_value: Numeric,
    delay_time: Numeric,
    rise_time: Numeric,
    fall_time: Numeric,
    pulse_width: Numeric,
    period: Numeric,
    ac_value: Option<Numeric>,
}

/// Builder for VSourcePulseBundle
pub struct VSourcePulseBuilder {
    name: Arc<str>,
    branch: Variable,
    node0: Option<Variable>,
    node1: Option<Variable>,
    initial_value: Numeric,
    pulsed_value: Numeric,
    delay_time: Numeric,
    rise_time: Numeric,
    fall_time: Numeric,
    pulse_width: Numeric,
    period: Numeric,
    ac_value: Option<Numeric>,
}

impl VSourcePulseBundle {
    /// Creates a new VSourcePulseBuilder with required parameters
    // Cannot be const: takes Arc<str> and Variable parameters (not const-constructible)
    pub const fn builder(name: Arc<str>, branch: Variable) -> VSourcePulseBuilder {
        VSourcePulseBuilder {
            name,
            branch,
            node0: None,
            node1: None,
            initial_value: 0.0,
            pulsed_value: 0.0,
            delay_time: 0.0,
            rise_time: 0.0,
            fall_time: 0.0,
            pulse_width: 0.0,
            period: 0.0,
            ac_value: None,
        }
    }

    /// Returns the name of the pulse voltage source.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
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

    /// Returns the AC value for small-signal analysis.
    pub const fn ac_value(&self) -> Option<Numeric> {
        self.ac_value
    }

    /// The value before the pulse.
    pub const fn initial_value(&self) -> Numeric {
        self.initial_value
    }

    /// The value during the pulse top.
    pub const fn pulsed_value(&self) -> Numeric {
        self.pulsed_value
    }

    /// The pulse start delay.
    pub const fn delay_time(&self) -> Numeric {
        self.delay_time
    }

    /// The rise time.
    pub const fn rise_time(&self) -> Numeric {
        self.rise_time
    }

    /// The fall time.
    pub const fn fall_time(&self) -> Numeric {
        self.fall_time
    }

    /// The pulse width.
    pub const fn pulse_width(&self) -> Numeric {
        self.pulse_width
    }

    /// The pulse period (zero = single pulse).
    pub const fn period(&self) -> Numeric {
        self.period
    }
}

impl VSourcePulseBuilder {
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

    pub const fn pulsed_value(mut self, val: Numeric) -> Self {
        self.pulsed_value = val;
        self
    }

    pub const fn delay_time(mut self, val: Numeric) -> Self {
        self.delay_time = val;
        self
    }

    pub const fn rise_time(mut self, val: Numeric) -> Self {
        self.rise_time = val;
        self
    }

    pub const fn fall_time(mut self, val: Numeric) -> Self {
        self.fall_time = val;
        self
    }

    pub const fn pulse_width(mut self, val: Numeric) -> Self {
        self.pulse_width = val;
        self
    }

    pub const fn period(mut self, val: Numeric) -> Self {
        self.period = val;
        self
    }

    pub const fn ac_value(mut self, val: Option<Numeric>) -> Self {
        self.ac_value = val;
        self
    }

    pub fn build(self) -> VSourcePulseBundle {
        VSourcePulseBundle {
            name: self.name,
            branch: self.branch,
            node0: self.node0,
            node1: self.node1,
            initial_value: self.initial_value,
            pulsed_value: self.pulsed_value,
            delay_time: self.delay_time,
            rise_time: self.rise_time,
            fall_time: self.fall_time,
            pulse_width: self.pulse_width,
            period: self.period,
            ac_value: self.ac_value,
        }
    }
}

#[cfg(test)]
mod tests;
