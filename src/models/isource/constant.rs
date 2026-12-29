//! Constant MNA contributions of a current source.
//!
//! A current source is [`ModelKind::Linear`](crate::models::ModelKind): its
//! pair never depends on the solution, the frequency or the timestep.
//!
//! The stamp is data-taking: the shared [`isource_pairs`] works on the
//! terminal indices and the value, the device store calls it per source;
//! the [`ISourceBundle`] method delegates to it.

use super::ISourceBundle;
use crate::models::Pairs;
use crate::models::terminal_utils::isource_pairs;
use crate::spot::Numeric;

impl ISourceBundle {
    /// Returns the pair representing the current source contributions to the vector b.
    pub fn pairs(&self) -> Pairs<Numeric, 2> {
        isource_pairs([self.node0_idx(), self.node1_idx()], self.value)
    }
}
