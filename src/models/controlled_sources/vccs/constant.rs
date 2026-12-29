//! Constant MNA contributions of a voltage-controlled current source.
//!
//! A VCCS is [`ModelKind::Linear`](crate::models::ModelKind): its stamps never
//! depend on the solution, the frequency or the timestep.

use crate::models::*;
use crate::spot::*;

/// The VCCS MNA stamp: the transconductance entries between the output
/// nodes and the controlling voltage nodes.
///
/// Grounded terminals stamp independently: each output terminal is stamped
/// against each connected control terminal.
///
/// Data-taking: the device store calls this per VCCS.
pub fn vccs_triples(
    positive: Option<usize>,
    negative: Option<usize>,
    ctrl_pos: Option<usize>,
    ctrl_neg: Option<usize>,
    gm: Numeric,
) -> Triples<Numeric, 4> {
    let mut data = [(0usize, 0usize, 0.0); 4];
    let mut n = 0usize;

    if let (Some(pos_idx), Some(cp)) = (positive, ctrl_pos) {
        data[n] = (pos_idx, cp, gm);
        n += 1;
    }
    if let (Some(pos_idx), Some(cn)) = (positive, ctrl_neg) {
        data[n] = (pos_idx, cn, -gm);
        n += 1;
    }
    if let (Some(neg_idx), Some(cp)) = (negative, ctrl_pos) {
        data[n] = (neg_idx, cp, -gm);
        n += 1;
    }
    if let (Some(neg_idx), Some(cn)) = (negative, ctrl_neg) {
        data[n] = (neg_idx, cn, gm);
        n += 1;
    }

    Triples::new(&data[..n])
}
