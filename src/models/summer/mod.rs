mod constant;

/// The Summer Module. This module encapsulates everything regarding a summing block.
pub(crate) mod serde;
pub(crate) mod spice;

use super::*;
use crate::spot::*;
use std::sync::Arc;

/// A structure representing a summing block (adder).
///
/// The summer computes a weighted sum of multiple inputs:
/// `output = gain[0] * input[0] + gain[1] * input[1] + ... + gain[n] * input[n]`
///
/// This is useful for combining signals in analog circuit models.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct SummerBundle {
    name: Arc<str>,
    inputs: Vec<Variable>,
    output: Option<Variable>,
    gains: Vec<Numeric>,
}

impl SummerBundle {
    /// Creates a new `SummerBundle` object.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the summer block.
    /// * `inputs` - The input variables.
    /// * `output` - The output variable.
    /// * `gains` - The gain for each input (default 1.0 if not specified).
    ///
    /// # Returns
    ///
    /// A new `SummerBundle` object.
    pub fn new(
        name: Arc<str>,
        inputs: Vec<Variable>,
        output: Option<Variable>,
        gains: Option<Vec<Numeric>>,
    ) -> Self {
        let gains = gains.unwrap_or_else(|| vec![Numeric::one(); inputs.len()]);

        Self {
            name,
            inputs,
            output,
            gains,
        }
    }

    /// Returns the name of the summer block.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Returns the number of inputs.
    pub const fn num_inputs(&self) -> usize {
        self.inputs.len()
    }

    /// Returns the indices of the input variables.
    pub fn input_indices(&self) -> Vec<usize> {
        self.inputs.iter().map(|v| v.idx()).collect()
    }

    /// Returns the index of the output variable.
    pub fn output_idx(&self) -> Option<usize> {
        self.output.as_ref().map(|v| v.idx())
    }





    /// Returns the gains for each input.
    pub fn gains(&self) -> &[Numeric] {
        &self.gains
    }

    /// Returns the inputs.
    pub fn inputs(&self) -> &[Variable] {
        &self.inputs
    }

    /// Adds an input with a specified gain.
    pub fn add_input(&mut self, input: Variable, gain: Numeric) {
        self.inputs.push(input);
        self.gains.push(gain);
    }

    /// Adds an input with unit gain (1.0).
    pub fn add_input_unit_gain(&mut self, input: Variable) {
        self.inputs.push(input);
        self.gains.push(Numeric::one());
    }
}


#[cfg(test)]
mod tests;
