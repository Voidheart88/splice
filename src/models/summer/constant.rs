//! Constant MNA contributions of a summer.
//!
//! A summer is [`ModelKind::Linear`](crate::models::ModelKind): its stamps never
//! depend on the solution, the frequency or the timestep.

use super::SummerBundle;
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

impl SummerBundle {
    /// Returns the indices for the triples in matrix A.
    pub fn stamp_indices(&self) -> Option<StampIndices<4>> {
        let output_idx = self.output_idx()?;

        if self.inputs.is_empty() {
            return None;
        }

        // Create indices for output->output and all input->output relationships
        let mut indices = vec![(output_idx, output_idx)];
        indices.extend(self.inputs.iter().map(|input| (output_idx, input.idx())));

        Some(StampIndices::new(&indices))
    }

    /// Returns the triples representing the matrix A for the summer.
    ///
    /// For a summer: output - sum(gain[i] * input[i]) = 0
    ///
    /// Matrix form:
    /// [`output_idx`, `output_idx`] = 1
    /// [`output_idx`, `input_idx`[i]] = -gain[i] for each input
    pub fn triples(&self) -> Triples<Numeric, 4> {
        let inputs: Vec<(usize, Numeric)> = self
            .inputs
            .iter()
            .zip(self.gains.iter())
            .map(|(input, &gain)| (input.idx(), gain))
            .collect();
        summer_triples(self.output_idx(), &inputs)
    }

    /// Returns the pairs representing the vector b (RHS) for the summer.
    ///
    /// For a pure summer, there is no constant term, so b is zero.
    pub fn pairs(&self, _: &[Numeric]) -> Pairs<Numeric, 0> {
        Pairs::new(&[])
    }

    /// Returns the AC triples for small-signal analysis.
    ///
    /// The summer is linear and time-invariant, so AC triples are the same as DC triples.
    pub fn ac_triples(&self) -> Triples<ComplexNumeric, 4> {
        let output_idx = match self.output_idx() {
            Some(idx) => idx,
            None => return Triples::new(&[]),
        };

        if self.inputs.is_empty() {
            return Triples::new(&[]);
        }

        // Build complex triples
        let output_triple = (output_idx, output_idx, ComplexNumeric::one());

        let input_triples = self
            .inputs
            .iter()
            .zip(self.gains.iter())
            .map(|(input, &gain)| create_summer_triple(output_idx, input, gain));

        Triples::new(
            &std::iter::once(output_triple)
                .chain(input_triples)
                .collect::<Vec<_>>(),
        )
    }
}
/// Helper function to create summer triple data
/// Extracts tuple construction to reduce nesting
fn create_summer_triple(
    output_idx: usize,
    input: &Variable,
    gain: Numeric,
) -> (usize, usize, ComplexNumeric) {
    (
        output_idx,
        input.idx(),
        ComplexNumeric { re: -gain, im: 0.0 },
    )
}
