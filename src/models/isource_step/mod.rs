/// The `ISourceStep` Module. This module encapsulates everything regarding a step current source bundle.
pub(crate) mod serde;
pub(crate) mod spice;

mod constant;
mod reactive;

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



}

#[cfg(test)]
mod tests;
