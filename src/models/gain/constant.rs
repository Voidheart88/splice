//! Constant MNA contributions of a gain element.
//!
//! A gain is [`ModelKind::Linear`](crate::models::ModelKind): its stamps never
//! depend on the solution, the frequency or the timestep.

use super::GainBundle;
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

impl GainBundle {
    /// Returns the triples representing the matrix A for the gain.
    /// For a gain, the matrix A is typically a simple linear relationship:
    /// output = gain * input
    pub fn triples(&self) -> Triples<Numeric, 4> {
        gain_triples(self.input_idx(), self.output_idx(), self.value)
    }

    /// Returns the indices for the triples in matrix A.
    pub fn stamp_indices(&self) -> Option<StampIndices<4>> {
        match (self.input_idx(), self.output_idx()) {
            (Some(input_idx), Some(output_idx)) => {
                Some(StampIndices::new(&[(output_idx, input_idx)]))
            }
            _ => None,
        }
    }

    pub fn ac_triples(&self) -> Triples<ComplexNumeric, 4> {
        let input_idx = match self.input_idx() {
            Some(idx) => idx,
            None => return Triples::new(&[]),
        };
        let output_idx = match self.output_idx() {
            Some(idx) => idx,
            None => return Triples::new(&[]),
        };
        Triples::new(&[(
            output_idx,
            input_idx,
            ComplexNumeric {
                re: -self.value,
                im: 0.0,
            },
        )])
    }

    /// Returns the pairs representing the vector b for the gain.
    /// For a pure gain, there is no constant term, so b is zero.
    pub fn pairs(&self, _: &[Numeric]) -> Pairs<Numeric, 0> {
        Pairs::new(&[])
    }
}
