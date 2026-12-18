mod reactive;

/// The Integrator Module. This module encapsulates everything regarding an integrator block.
pub(crate) mod serde;
pub(crate) mod spice;

use super::*;
use crate::sim::integration::{COMPANION_MAX_ORDER, CompanionCoeffs};
use crate::spot::*;
use std::sync::Arc;

/// A structure representing an integrator block.
///
/// The integrator performs time-domain integration:
/// output(t) = ∫ input(t) dt
///
/// In discrete time using backward Euler:
/// `output[n] = output[n-1] + dt * input[n]`
///
/// Rearranged for MNA stamp:
/// `output[n] - dt * input[n] = output[n-1]`
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct IntegratorBundle {
    name: Arc<str>,
    input: Option<Variable>,
    output: Option<Variable>,
    gain: Numeric,
    initial_condition: Numeric,
    previous_output: Numeric,
    /// Previous input value (trapezoidal integration).
    previous_input: Numeric,
    /// History of outputs for multi-step integration methods (BDF).
    output_history: Vec<Numeric>,
}

impl IntegratorBundle {
    /// Creates a new `IntegratorBundle` object.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the integrator block.
    /// * `input` - The input variable.
    /// * `output` - The output variable.
    /// * `gain` - The integration gain (default 1.0).
    /// * `initial_condition` - The initial output value at t=0.
    ///
    /// # Returns
    ///
    /// A new `IntegratorBundle` object.
    pub fn new(
        name: Arc<str>,
        input: Option<Variable>,
        output: Option<Variable>,
        gain: Numeric,
        initial_condition: Numeric,
    ) -> Self {
        Self {
            name,
            input,
            output,
            gain,
            initial_condition,
            previous_output: initial_condition,
            previous_input: 0.0,
            output_history: vec![initial_condition],
        }
    }

    /// Returns the name of the integrator block.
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




    /// Input history contribution of the trapezoidal rule.
    fn trapezoidal_input_term(&self, coeffs: &CompanionCoeffs) -> Numeric {
        coeffs.trapezoidal_weight() * (coeffs.dt() / NUMERIC_TWO) * self.gain * self.previous_input
    }


    /// Updates the previous output/input values for the next time step.
    ///
    /// # Arguments
    ///
    /// * `x_vec` - The current solution vector.
    pub fn update_previous_output(&mut self, x_vec: &[Numeric]) {
        if let Some(output_idx) = self.output_idx()
            && output_idx < x_vec.len()
        {
            self.previous_output = x_vec[output_idx];
            self.output_history.insert(0, self.previous_output);
            self.output_history.truncate(COMPANION_MAX_ORDER);
        }
        if let Some(input_idx) = self.input_idx()
            && input_idx < x_vec.len()
        {
            self.previous_input = x_vec[input_idx];
        }
    }

    /// Resets the integrator to its initial condition.
    pub fn reset(&mut self) {
        self.previous_output = self.initial_condition;
        self.previous_input = Numeric::zero();
        self.output_history = vec![self.initial_condition];
    }

    /// Returns the output history for multi-step methods (BDF).
    pub fn output_history(&self) -> &[Numeric] {
        &self.output_history
    }

    /// Returns the previous input value.
    pub const fn previous_input(&self) -> Numeric {
        self.previous_input
    }

    /// Returns the current gain value.
    pub const fn gain(&self) -> Numeric {
        self.gain
    }

    /// Returns the initial condition.
    pub const fn initial_condition(&self) -> Numeric {
        self.initial_condition
    }

    /// Returns the previous output value (history term).
    pub const fn previous_output(&self) -> Numeric {
        self.previous_output
    }
}

#[cfg(test)]
mod tests;
