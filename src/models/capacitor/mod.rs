/// The Capacitor Module. As every module this module encapsulates everything regarding this bundle
/// This includes parsing from various formats as well as the conductance-behaviour.
///
/// The stamps are grouped by contribution in [`reactive`] - a capacitor has no
/// constant or nonlinear part.
pub mod serde;
pub mod spice;

pub mod help;
pub mod reactive;

use std::sync::Arc;

use num::Zero;

use super::*;
use crate::sim::integration::COMPANION_MAX_ORDER;

/// A structure representing a bundle of capacitors.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct CapacitorBundle {
    pub name: Arc<str>,
    pub node0: Option<Variable>,
    pub node1: Option<Variable>,
    pub value: Numeric,
    /// Previous voltage across the capacitor for transient simulation
    /// This stores the voltage from the last time step for proper integration
    pub previous_voltage: Numeric,
    /// Previous current through the capacitor (trapezoidal integration)
    pub previous_current: Numeric,
    /// History of voltages for multi-step integration methods (BDF)
    /// `history[0]` = most recent, `history[1]` = previous, etc.
    pub voltage_history: Vec<Numeric>,
}

impl CapacitorBundle {
    /// Creates a new `CapacitorBundle` object.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the capacitor bundle.
    /// * `node0` - The name of the first node.
    /// * `node1` - The name of the second node.
    /// * `value` - The value of the capacitor.
    ///
    /// # Returns
    ///
    /// A new `CapacitorBundle` object.
    pub fn new(
        name: Arc<str>,
        node0: Option<Variable>,
        node1: Option<Variable>,
        value: Numeric,
    ) -> Self {
        Self {
            name,
            node0,
            node1,
            value,
            previous_voltage: Numeric::zero(), // Initialize to 0V
            previous_current: Numeric::zero(), // Initialize to 0A
            voltage_history: Vec::new(),
        }
    }

    /// Returns the name of the capacitor bundle.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Reassign the node variable indices.
    pub(crate) fn resolve_variables(&mut self, resolve: &mut impl FnMut(&Variable) -> Variable) {
        self.node0 = self.node0.as_ref().map(&mut *resolve);
        self.node1 = self.node1.as_ref().map(resolve);
    }

    /// Returns the index of node0 if it exists.
    pub fn node0_idx(&self) -> Option<usize> {
        self.node0.as_ref().map(|v| v.idx())
    }

    /// Returns the index of node1 if it exists.
    pub fn node1_idx(&self) -> Option<usize> {
        self.node1.as_ref().map(|v| v.idx())
    }

    /// Returns the previous voltage across the capacitor
    pub const fn previous_voltage(&self) -> Numeric {
        self.previous_voltage
    }

    /// Returns the previous current through the capacitor
    pub const fn previous_current(&self) -> Numeric {
        self.previous_current
    }

    /// Returns the voltage history for multi-step methods (BDF)
    /// history[0] = most recent, history[1] = previous, etc.
    pub fn voltage_history(&self) -> &[Numeric] {
        &self.voltage_history
    }

    /// Records the solved state for the next timestep.
    ///
    /// Pushes the voltage into the BDF history (bounded by
    /// [`COMPANION_MAX_ORDER`]) and stores the current for trapezoidal
    /// integration.
    pub fn update_state(&mut self, voltage: Numeric, current: Numeric) {
        self.previous_voltage = voltage;
        self.previous_current = current;

        // For BDF multi-step methods, store the voltage in history
        self.voltage_history.insert(0, voltage);
        self.voltage_history.truncate(COMPANION_MAX_ORDER);
    }
}

#[cfg(test)]
mod tests;
