//! Constant MNA contributions of a current-controlled voltage source.
//!
//! A CCVS is [`ModelKind::Linear`](crate::models::ModelKind): its stamps never
//! depend on the solution, the frequency or the timestep.

use crate::models::*;
use crate::spot::*;

/// The CCVS MNA stamp: the KCL rows of the output branch plus the branch
/// equation `V(pos)-V(neg) - gain*I(ctrl) = 0`.
///
/// Data-taking: the device store calls this per CCVS.
pub fn ccvs_triples(
    branch: usize,
    positive: Option<usize>,
    negative: Option<usize>,
    ctrl: Option<usize>,
    gain: Numeric,
) -> Triples<Numeric, 6> {
    let mut data = [(0usize, 0usize, 0.0); 6];
    let mut n = 0usize;

    // KCL entries: the output branch current.
    if let Some(pos_idx) = positive {
        data[n] = (pos_idx, branch, 1.0);
        n += 1;
    }
    if let Some(neg_idx) = negative {
        data[n] = (neg_idx, branch, -1.0);
        n += 1;
    }
    // Branch equation entries.
    if let Some(pos_idx) = positive {
        data[n] = (branch, pos_idx, 1.0);
        n += 1;
    }
    if let Some(neg_idx) = negative {
        data[n] = (branch, neg_idx, -1.0);
        n += 1;
    }
    if let Some(ctrl_idx) = ctrl {
        data[n] = (branch, ctrl_idx, -gain);
        n += 1;
    }

    Triples::new(&data[..n])
}
