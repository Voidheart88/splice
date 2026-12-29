//! Constant MNA contributions of a gain element.
//!
//! A gain is [`ModelKind::Linear`](crate::models::ModelKind): its stamps never
//! depend on the solution, the frequency or the timestep.

use crate::models::*;
use crate::spot::*;

/// The gain's MNA stamp: `output = gain * input` as a single matrix entry.
///
/// A gain without both terminals stamps nothing.
pub fn gain_triples(
    input: Option<usize>,
    output: Option<usize>,
    value: Numeric,
) -> Triples<Numeric, 4> {
    match (input, output) {
        (Some(input_idx), Some(output_idx)) => Triples::new(&[(output_idx, input_idx, -value)]),
        _ => Triples::new(&[]),
    }
}
