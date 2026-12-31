/// The Inductor Module. As every module this module encapsulates everything regarding an inductor bundle
/// This includes parsing from various formats as well as the conductance-behaviour.
///
/// The stamps are grouped by contribution in [`reactive`] - an inductor has
/// no constant or nonlinear part.
pub mod serde;
pub mod spice;

pub mod help;
pub mod reactive;

use std::sync::Arc;

use super::*;
use crate::sim::integration::COMPANION_MAX_ORDER;

/// A structure representing a bundle of inductors.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct InductorBundle {
    pub name: Arc<str>,
    pub node0: Option<Variable>,
    pub node1: Option<Variable>,
    pub value: Numeric,
    /// Previous current through the inductor for transient simulation
    /// This stores the current from the last time step for proper integration
    pub previous_current: Numeric,
    /// Previous voltage across the inductor for trapezoidal integration
    /// This stores the voltage from the last time step for proper integration
    pub previous_voltage: Numeric,
    /// History of currents for multi-step integration methods (BDF)
    /// `history[0]` = most recent, `history[1]` = previous, etc.
    pub current_history: Vec<Numeric>,
    /// When true, this inductor's MNA stamps are owned by a coupled-inductor
    /// element and must not be stamped independently.
    pub coupled: bool,
}

impl InductorBundle {
    /// Creates a new `InductorBundle` object.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the inductor bundle.
    /// * `node0` - The first node of the inductor.
    /// * `node1` - The second node of the inductor.
    /// * `value` - The value of the inductor.
    ///
    /// # Returns
    ///
    /// A new `InductorBundle` object.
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
            previous_current: Numeric::zero(), // Initialize to 0A
            previous_voltage: Numeric::zero(), // Initialize to 0V
            current_history: Vec::new(),
            coupled: false,
        }
    }

    /// Returns the name of the inductor bundle.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Reassign the node variable indices.
    pub(crate) fn resolve_variables(&mut self, resolve: &mut impl FnMut(&Variable) -> Variable) {
        self.node0 = self.node0.as_ref().map(&mut *resolve);
        self.node1 = self.node1.as_ref().map(resolve);
    }

    /// Returns the previous current through the inductor
    pub const fn previous_current(&self) -> Numeric {
        self.previous_current
    }

    /// Returns the previous voltage across the inductor
    pub const fn previous_voltage(&self) -> Numeric {
        self.previous_voltage
    }

    /// Updates the previous voltage for trapezoidal integration
    /// This should be called after each time step with the current voltage
    pub const fn set_previous_voltage(&mut self, v: Numeric) {
        self.previous_voltage = v;
    }

    /// Returns the current history for multi-step methods (BDF)
    /// history[0] = most recent, history[1] = previous, etc.
    pub fn current_history(&self) -> &[Numeric] {
        &self.current_history
    }

    /// Updates the previous current for transient simulation
    /// This should be called after each time step with the current current
    pub fn update_previous_current(&mut self, current: Numeric) {
        self.previous_current = current;

        // For BDF multi-step methods, store the current in history
        self.current_history.insert(0, current);
        self.current_history.truncate(COMPANION_MAX_ORDER);
    }

    /// Returns the index of node0 if it exists.
    pub fn node0_idx(&self) -> Option<usize> {
        self.node0.as_ref().map(|v| v.idx())
    }

    /// Returns the index of node1 if it exists.
    pub fn node1_idx(&self) -> Option<usize> {
        self.node1.as_ref().map(|v| v.idx())
    }
}

#[cfg(test)]
mod tests;
