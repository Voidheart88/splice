//! Constant MNA contributions of a current source.
//!
//! A current source is [`ModelKind::Linear`](crate::models::ModelKind): its
//! pair never depends on the solution, the frequency or the timestep.

use super::ISourceBundle;
use crate::models::Pairs;
use crate::spot::Numeric;

impl ISourceBundle {
    /// Returns the pair representing the current source contributions to the vector b.
    pub fn pairs(&self) -> Pairs<Numeric, 2> {
        match (&self.node0, &self.node1) {
            (None, None) => Pairs::new(&[]),
            (Some(node0), None) => Pairs::new(&[(node0.idx(), -self.value)]),
            (None, Some(node1)) => Pairs::new(&[(node1.idx(), self.value)]),
            (Some(node0), Some(node1)) => {
                Pairs::new(&[(node0.idx(), -self.value), (node1.idx(), self.value)])
            }
        }
    }
}
