pub mod help;
/// The Resistor Module. As every module this module encapsulates everything regarding a resistor bundle
/// This includes parsing from various formats as well as the conductance-behaviour.
///
/// The MNA stamps live in the `Elements` store (its resistor family stamps
/// conductances directly); a resistor has no reactive or nonlinear part.
pub mod serde;
pub mod spice;

use std::sync::Arc;

use super::*;

/// A structure representing a bundle of resistors.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct ResistorBundle {
    name: Arc<str>,
    node0: Option<Variable>,
    node1: Option<Variable>,
    value: Numeric,
}

impl ResistorBundle {
    /// Creates a new `ResistorBundle` object.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the resistor bundle.
    /// * `node0` - The name of the first node.
    /// * `node1` - The name of the second node.
    /// * `value` - The value of the resistor.
    ///
    /// # Returns
    ///
    /// A new `ResistorBundle` object.
    pub const fn new(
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
        }
    }

    /// Returns the name of the resistor bundle.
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

    /// Returns the value of the resistor.
    pub const fn value(&self) -> Numeric {
        self.value
    }
}

#[cfg(test)]
mod tests;
