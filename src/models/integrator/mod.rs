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

    /// Returns the indices for the triples in matrix A.
    pub fn stamp_indices(&self) -> Option<StampIndices<4>> {
        match (self.input_idx(), self.output_idx()) {
            (Some(input_idx), Some(output_idx)) => Some(StampIndices::new(&[
                (output_idx, output_idx),
                (output_idx, input_idx),
            ])),
            _ => None,
        }
    }

    /// Returns the triples representing the matrix A for the integrator.
    ///
    /// For the BDF family with coefficients `a0, a1, …`:
    /// `output[n] - (Δt/a0)·gain·input[n] = -(1/a0)·Σ a_i·output[n-i]`
    ///
    /// Matrix form:
    /// [`output_idx`, `output_idx`] = 1
    /// [`output_idx`, `input_idx`] = -(Δt/a0)·gain
    pub fn triples(&self, coeffs: &CompanionCoeffs) -> Triples<Numeric, 4> {
        if coeffs.is_dc() {
            return Triples::new(&[]);
        }
        let (Some(input_idx), Some(output_idx)) = (self.input_idx(), self.output_idx()) else {
            return Triples::new(&[]);
        };

        // output[n] - (dt/a0) * gain * input[n] = history
        Triples::new(&[
            (output_idx, output_idx, Numeric::one()),
            (
                output_idx,
                input_idx,
                -coeffs.dt() / coeffs.a0() * self.gain,
            ),
        ])
    }

    /// Returns the pairs representing the vector b (RHS) for the integrator.
    ///
    /// The RHS contains the BDF history term plus - for the trapezoidal rule -
    /// the previous input contribution.
    pub fn pairs(&self, coeffs: &CompanionCoeffs) -> Pairs<Numeric, 2> {
        let Some(output_idx) = self.output_idx() else {
            return Pairs::new(&[]);
        };

        let history = coeffs.bdf_history_current(&self.output_history);

        match self.input_idx() {
            Some(input_idx) if !coeffs.trapezoidal_weight().is_zero() => {
                let input_term = self.trapezoidal_input_term(coeffs);
                Pairs::new(&[(output_idx, history), (input_idx, input_term)])
            }
            _ => Pairs::new(&[(output_idx, history)]),
        }
    }

    /// Input history contribution of the trapezoidal rule.
    fn trapezoidal_input_term(&self, coeffs: &CompanionCoeffs) -> Numeric {
        coeffs.trapezoidal_weight() * (coeffs.dt() / NUMERIC_TWO) * self.gain * self.previous_input
    }

    /// Returns the AC triples for small-signal analysis.
    ///
    /// In the frequency domain an integrator has transfer function
    /// `H(jω) = gain / (jω)` with `ω = 2πf`, so the MNA row is
    /// `V(out) - H·V(in) = 0`. Returns no triples for non-positive
    /// frequencies, where the integrator gain is unbounded.
    pub fn ac_triples(&self, freq: Numeric) -> Triples<ComplexNumeric, 4> {
        let (Some(input_idx), Some(output_idx)) = (self.input_idx(), self.output_idx()) else {
            return Triples::new(&[]);
        };
        let omega = NUMERIC_TWO * NUMERIC_PI * freq;
        if omega <= NUMERIC_ZERO {
            return Triples::new(&[]);
        }

        // -H = -gain/(jω) = j·gain/ω
        Triples::new(&[
            (
                output_idx,
                output_idx,
                ComplexNumeric::new(NUMERIC_ONE, NUMERIC_ZERO),
            ),
            (
                output_idx,
                input_idx,
                ComplexNumeric::new(NUMERIC_ZERO, self.gain / omega),
            ),
        ])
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
