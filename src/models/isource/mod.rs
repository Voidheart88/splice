/// The Isource Module. As every module this module encapsulates everything regarding this bundle
/// This includes parsing from various formats as well as the conductance-behaviour.
///
/// The stamps are grouped by contribution in [`constant`] - a current source
/// has no reactive or nonlinear part.
pub(crate) mod serde;
pub(crate) mod spice;

mod constant;

use std::sync::Arc;

use super::*;

/// A structure representing a bundle of current sources.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct ISourceBundle {
    name: Arc<str>,
    node0: Option<Variable>,
    node1: Option<Variable>,
    value: Numeric,
}

impl ISourceBundle {
    /// Creates a new `CurrentSourceBundle` object.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the current source bundle.
    /// * `node0` - The first node of the current source.
    /// * `node1` - The second node of the current source.
    /// * `value` - The value of the current source.
    ///
    /// # Returns
    ///
    /// A new `CurrentSourceBundle` object.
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

    /// Returns the name of the current source bundle.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }
}

#[cfg(test)]
mod tests;
