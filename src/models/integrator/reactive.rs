//! Reactive MNA contributions of an integrator.
//!
//! The integrator is [`ModelKind::LinearReactive`](crate::models::ModelKind):
//! its stamps depend on the integration coefficients or the frequency.
//!
//! The BDF companion stamp is data-taking: the free function below works on
//! the terminal indices, the gain and the coefficients, and the device store
//! calls it per integrator.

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
