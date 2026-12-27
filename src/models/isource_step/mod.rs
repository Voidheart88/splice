/// The `ISourceStep` Module. This module encapsulates everything regarding a step current source bundle.
pub mod serde;
pub mod spice;

mod constant;
pub mod reactive;

use super::*;
use std::sync::Arc;

/// A structure representing a step current source.
/// The current steps from `initial_value` to `final_value` at `delay_time`.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct ISourceStepBundle {
    name: Arc<str>,
    node0: Option<Variable>,
    node1: Option<Variable>,
    initial_value: Numeric,
    final_value: Numeric,
    delay_time: Numeric,
}

impl ISourceStepBundle {
    /// Creates a new `ISourceStepBundle` object.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the step current source.
    /// * `node0` - The first node.
    /// * `node1` - The second node.
    /// * `initial_value` - The initial current value (before `delay_time`).
    /// * `final_value` - The final current value (after `delay_time`).
    /// * `delay_time` - The time at which the step occurs.
    ///
    /// # Returns
    ///
    /// A new `ISourceStepBundle` object.
    pub const fn new(
        name: Arc<str>,
        node0: Option<Variable>,
        node1: Option<Variable>,
        initial_value: Numeric,
        final_value: Numeric,
        delay_time: Numeric,
    ) -> Self {
        Self {
            name,
            node0,
            node1,
            initial_value,
            final_value,
            delay_time,
        }
    }

    /// Returns the name of the step current source.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Returns the index of node0 if it exists.
    pub fn node0_idx(&self) -> Option<usize> {
        self.node0.as_ref().map(|v| v.idx())
    }

    /// Returns the index of node1 if it exists.
    pub fn node1_idx(&self) -> Option<usize> {
        self.node1.as_ref().map(|v| v.idx())
    }

    /// The value before the step.
    pub const fn initial_value(&self) -> Numeric {
        self.initial_value
    }

    /// The value from `delay_time` on.
    pub const fn final_value(&self) -> Numeric {
        self.final_value
    }

    /// The time of the step.
    pub const fn delay_time(&self) -> Numeric {
        self.delay_time
    }
}

#[cfg(test)]
mod tests;
