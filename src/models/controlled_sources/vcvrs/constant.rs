//! Constant MNA contributions of a voltage-controlled voltage source.
//!
//! A VCVS is [`ModelKind::Linear`](crate::models::ModelKind): its stamps never
//! depend on the solution, the frequency or the timestep.

use crate::models::*;
use crate::spot::*;

/// The VCVS MNA stamp: the KCL rows of the output branch plus the branch
/// equation `V(pos)-V(neg) - gain*(V(ctrl+)-V(ctrl-)) = 0`.
///
/// Data-taking: the device store calls this per VCVS.
pub fn vcvs_triples(
    branch: usize,
    positive: Option<usize>,
    negative: Option<usize>,
    ctrl_pos: Option<usize>,
    ctrl_neg: Option<usize>,
    gain: Numeric,
) -> Triples<Numeric, 6> {
    // KCL rows: branch current enters the positive node, leaves the negative.
    let kcl = [(positive, 1.0), (negative, -1.0)];
    // Branch equation rows: output voltage minus gain-scaled control voltage.
    let branch_eq = [
        (positive, 1.0),
        (negative, -1.0),
        (ctrl_pos, -gain),
        (ctrl_neg, gain),
    ];

    let kcl_entries = kcl
        .into_iter()
        .filter_map(|(node, value)| Some((node?, branch, value)));
    let branch_entries = branch_eq
        .into_iter()
        .filter_map(|(node, value)| Some((branch, node?, value)));
    let data: Vec<(usize, usize, Numeric)> = kcl_entries.chain(branch_entries).collect();

    Triples::new(&data)
}
