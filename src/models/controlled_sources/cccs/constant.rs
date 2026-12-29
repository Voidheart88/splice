//! Constant MNA contributions of a current-controlled current source.
//!
//! A CCCS is [`ModelKind::Linear`](crate::models::ModelKind): its stamps never
//! depend on the solution, the frequency or the timestep.

use crate::models::*;
use crate::spot::*;

/// The CCCS MNA stamp: the gain entries from the controlling branch
/// current into the output nodes.
///
/// Grounded terminals stamp independently: a grounded output terminal needs
/// no equation row, and a missing controlling branch disables the element
/// entirely.
///
/// Data-taking: the device store calls this per CCCS.
pub fn cccs_triples(
    positive: Option<usize>,
    negative: Option<usize>,
    ctrl: Option<usize>,
    gain: Numeric,
) -> Triples<Numeric, 4> {
    let mut data = [(0usize, 0usize, 0.0); 4];
    let mut n = 0usize;

    if let (Some(pos_idx), Some(ctrl_idx)) = (positive, ctrl) {
        data[n] = (pos_idx, ctrl_idx, gain);
        n += 1;
    }
    if let (Some(neg_idx), Some(ctrl_idx)) = (negative, ctrl) {
        data[n] = (neg_idx, ctrl_idx, -gain);
        n += 1;
    }

    Triples::new(&data[..n])
}
