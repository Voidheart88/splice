//! Constant MNA contributions of a summer.
//!
//! A summer is [`ModelKind::Linear`](crate::models::ModelKind): its stamps never
//! depend on the solution, the frequency or the timestep.

use crate::models::*;
use crate::spot::*;

/// The summer's MNA stamp: the output row `out - sum(gain[i] * in[i]) = 0`.
///
/// A summer without an output or without inputs stamps nothing.
pub fn summer_triples(output: Option<usize>, inputs: &[(usize, Numeric)]) -> Triples<Numeric, 4> {
    let output_idx = match output {
        Some(idx) => idx,
        None => return Triples::new(&[]),
    };
    if inputs.is_empty() {
        return Triples::new(&[]);
    }

    // Build triples: output - sum(gain[i] * input[i]) = 0
    let output_triple = (output_idx, output_idx, Numeric::one());
    let input_triples = inputs
        .iter()
        .map(|&(input_idx, gain)| (output_idx, input_idx, -gain));

    Triples::new(
        &std::iter::once(output_triple)
            .chain(input_triples)
            .collect::<Vec<_>>(),
    )
}
