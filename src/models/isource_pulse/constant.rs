//! Constant MNA contributions of a pulse current source.
//!
//! The DC pair does not depend on the solution, the frequency or the
//! timestep; the time-dependent source value lives in [`super::reactive`].

use super::ISourcePulseBundle;
use crate::models::Pairs;
use crate::spot::Numeric;

impl ISourcePulseBundle {
    /// Returns the pairs representing the current source contributions to the vector b.
    /// For DC/OP analysis, uses the `initial_value`.
    pub fn pairs(&self) -> Pairs<Numeric, 2> {
        let value = self.initial_value;
        match (&self.node0, &self.node1) {
            (None, None) => Pairs::new(&[]),
            (Some(node0), None) => Pairs::new(&[(node0.idx(), -value)]),
            (None, Some(node1)) => Pairs::new(&[(node1.idx(), value)]),
            (Some(node0), Some(node1)) => {
                Pairs::new(&[(node0.idx(), -value), (node1.idx(), value)])
            }
        }
    }
}
