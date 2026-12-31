pub mod constant;

pub mod help;
pub mod serde;
pub mod spice;

use super::*;
use crate::spot::*;
use std::sync::Arc;

/// A structure representing a Gain with all its options.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct GainBundle {
    name: Arc<str>,
    input: Option<Variable>,
    output: Option<Variable>,
    value: Numeric,
}

impl GainBundle {
    /// Creates a new `GainBundle` object.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the gain bundle.
    /// * `input` - The input variable.
    /// * `output` - The output variable.
    /// * `value` - The gain value.
    ///
    /// # Returns
    ///
    /// A new `GainBundle` object.
    pub const fn new(
        name: Arc<str>,
        input: Option<Variable>,
        output: Option<Variable>,
        value: Numeric,
    ) -> Self {
        Self {
            name,
            input,
            output,
            value,
        }
    }

    /// Returns the name of the gain bundle.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Returns the index of the input variable.
    pub fn input_idx(&self) -> Option<usize> {
        self.input.as_ref().map(|v| v.idx())
    }

    /// Returns the index of the output variable.
    pub fn output_idx(&self) -> Option<usize> {
        self.output.as_ref().map(|v| v.idx())
    }

    /// Returns the gain value.
    pub const fn value(&self) -> Numeric {
        self.value
    }
}

#[cfg(test)]
mod tests;
