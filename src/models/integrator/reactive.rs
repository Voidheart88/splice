//! Reactive MNA contributions of an integrator.
//!
//! The integrator is [`ModelKind::LinearReactive`](crate::models::ModelKind):
//! its stamps depend on the integration coefficients or the frequency.
//!
//! The BDF companion stamp is data-taking: the free function below works on
//! the terminal indices, the gain and the coefficients, the device store
//! calls it per integrator; the [`IntegratorBundle`] method delegates to
//! it. The integrator's `pairs` (the history right-hand side) is not part
//! of the production time-variant dispatch - the bundle keeps it for its
//! own tests.

use super::IntegratorBundle;
use crate::models::*;
use crate::sim::integration::CompanionCoeffs;
use crate::spot::*;

/// The integrator's BDF companion stamp: `output[n] - (Δt/a0)·gain·input[n]`
/// with the output row's diagonal one. Nothing in DC, nothing without both
/// terminals.
pub fn integrator_triples(
    input: Option<usize>,
    output: Option<usize>,
    gain: Numeric,
    coeffs: &CompanionCoeffs,
) -> Triples<Numeric, 4> {
    if coeffs.is_dc() {
        return Triples::new(&[]);
    }
    let (Some(input_idx), Some(output_idx)) = (input, output) else {
        return Triples::new(&[]);
    };

    // output[n] - (dt/a0) * gain * input[n] = history
    Triples::new(&[
        (output_idx, output_idx, Numeric::one()),
        (output_idx, input_idx, -coeffs.dt() / coeffs.a0() * gain),
    ])
}

/// The integrator's AC stamp: `V(out) - H(jω)·V(in) = 0` with
/// `H(jω) = gain/(jω)`, `ω = 2πf`. Nothing without both terminals, and
/// nothing at non-positive frequencies, where the gain is unbounded.
pub fn integrator_ac_triples(
    input: Option<usize>,
    output: Option<usize>,
    gain: Numeric,
    freq: Numeric,
) -> Triples<ComplexNumeric, 4> {
    let (Some(input_idx), Some(output_idx)) = (input, output) else {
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
            ComplexNumeric::new(NUMERIC_ZERO, gain / omega),
        ),
    ])
}

impl IntegratorBundle {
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
        integrator_triples(self.input_idx(), self.output_idx(), self.gain, coeffs)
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

    /// Returns the AC triples for small-signal analysis.
    ///
    /// In the frequency domain an integrator has transfer function
    /// `H(jω) = gain / (jω)` with `ω = 2πf`, so the MNA row is
    /// `V(out) - H·V(in) = 0`. Returns no triples for non-positive
    /// frequencies, where the integrator gain is unbounded.
    pub fn ac_triples(&self, freq: Numeric) -> Triples<ComplexNumeric, 4> {
        integrator_ac_triples(self.input_idx(), self.output_idx(), self.gain, freq)
    }
}
