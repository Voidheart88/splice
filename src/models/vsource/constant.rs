//! Constant MNA contributions of a voltage source.
//!
//! A voltage source is [`ModelKind::Linear`](crate::models::ModelKind): its
//! stamps never depend on the solution, the frequency or the timestep.
//!
//! The stamps are data-taking: the free functions below work on the branch
//! index, the node indices and the value, and the device store calls them
//! per source.

use super::VSourceBundle;
use crate::models::*;
use crate::spot::*;
use num::{Complex, One, Zero};

/// The polarized branch-row stamp of a voltage source: `V(n+, n-) = value`
/// with the branch current entering n+ and leaving n-. A source whose n+
/// is grounded flips the sign (`V(0, n-) = -V(n-)`).
///
/// Distinct from the waveform sources' shared
/// [`vsource_branch_triples`](crate::models::terminal_utils::vsource_branch_triples),
/// which stamp the grounded-n+ case without the flip.
pub fn vsource_triples(
    branch: usize,
    node0: Option<usize>,
    node1: Option<usize>,
) -> Triples<Numeric, 4> {
    match (node0, node1) {
        (Some(node0_idx), Some(node1_idx)) => Triples::new(&[
            (branch, node0_idx, Numeric::one()),
            (node0_idx, branch, Numeric::one()),
            (branch, node1_idx, -Numeric::one()),
            (node1_idx, branch, -Numeric::one()),
        ]),
        (Some(node0_idx), None) => Triples::new(&[
            (branch, node0_idx, Numeric::one()),
            (node0_idx, branch, Numeric::one()),
        ]),
        (None, Some(node1_idx)) => Triples::new(&[
            (branch, node1_idx, -Numeric::one()),
            (node1_idx, branch, -Numeric::one()),
        ]),
        (None, None) => Triples::new(&[]),
    }
}

/// The voltage source's branch-row right-hand side: the source value on
/// the branch current variable.
pub fn vsource_value_pair(branch: usize, value: Numeric) -> Pairs<Numeric, 2> {
    Pairs::new(&[(branch, value)])
}

impl VSourceBundle {
    /// Returns a reference to the pair representing vector b.
    pub fn ac_pairs(&self) -> Pairs<ComplexNumeric, 2> {
        self.ac_value.map_or_else(
            || Pairs::new(&[]),
            |ac_val| Pairs::new(&[(self.branch_idx(), Complex::new(ac_val, Numeric::zero()))]),
        )
    }
}
