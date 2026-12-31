/// The Vsource Module. As every module this module encapsulates everything regarding a Vsource bundle
/// This includes parsing from various formats as well as the conductance-behaviour.
///
/// The stamps are grouped by contribution in [`constant`] - a voltage source
/// has no reactive or nonlinear part.
pub mod serde;
pub mod spice;

pub mod constant;
pub mod help;

use std::sync::Arc;

use super::*;

/// A structure representing a bundle of voltage sources.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct VSourceBundle {
    name: Arc<str>,
    branch: Variable,
    node0: Option<Variable>,
    node1: Option<Variable>,
    value: Numeric,
    ac_value: Option<Numeric>,
}

impl VSourceBundle {
    /// Creates a new `VSourceBundle` object.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the voltage source bundle.
    /// * `branch` - The name of the branch.
    /// * `node0` - The name of the first node.
    /// * `node1` - The name of the second node.
    /// * `value` - The value of the voltage source.
    /// * `ac_value` - The AC small-signal magnitude, if any.
    ///
    /// # Returns
    ///
    /// A new `VSourceBundle` object.
    pub const fn new(
        name: Arc<str>,
        branch: Variable,
        node0: Option<Variable>,
        node1: Option<Variable>,
        value: Numeric,
        ac_value: Option<Numeric>,
    ) -> Self {
        Self {
            name,
            branch,
            node0,
            node1,
            value,
            ac_value,
        }
    }

    /// Returns the name of the voltage source bundle.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Reassign the branch and node variable indices.
    pub(crate) fn resolve_variables(&mut self, resolve: &mut impl FnMut(&Variable) -> Variable) {
        self.branch = resolve(&self.branch);
        self.node0 = self.node0.as_ref().map(&mut *resolve);
        self.node1 = self.node1.as_ref().map(resolve);
    }

    /// Returns the index of the branch current.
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

    /// Returns the value of the voltage source.
    pub const fn value(&self) -> Numeric {
        self.value
    }

    /// Returns the AC small-signal magnitude of the voltage source.
    pub const fn ac_value(&self) -> Option<Numeric> {
        self.ac_value
    }

    pub const fn set_voltage(&mut self, voltage: Numeric) {
        self.value = voltage;
    }
}

#[cfg(test)]
mod tests;
