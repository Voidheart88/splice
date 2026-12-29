//! Constant MNA contributions of a voltage-controlled voltage source.
//!
//! A VCVS is [`ModelKind::Linear`](crate::models::ModelKind): its stamps never
//! depend on the solution, the frequency or the timestep.

use super::VCVSBundle;
use crate::models::*;
use crate::spot::*;

/// The VCVS MNA stamp: the KCL rows of the output branch plus the branch
/// equation `V(pos)-V(neg) - gain*(V(ctrl+)-V(ctrl-)) = 0`.
///
/// Data-taking: the device store calls this per VCVS; the [`VCVSBundle`]
/// method delegates to it.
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

impl VCVSBundle {
    /// Returns the constant triples for the VCVS.
    ///
    /// MNA formulation:
    /// - KCL: `I_branch` enters positive, leaves negative.
    /// - Branch equation: `V(pos)-V(neg) - gain*(V(ctrl+)-V(ctrl-)) = 0`.
    pub fn triples(&self) -> Triples<Numeric, 6> {
        let (positive, negative, ctrl_pos, ctrl_neg) = self.node_indices();
        vcvs_triples(
            self.branch_idx(),
            positive,
            negative,
            ctrl_pos,
            ctrl_neg,
            self.options.gain,
        )
    }

    /// Returns the triple indices for the VCVS
    pub fn stamp_indices(&self) -> Option<StampIndices<6>> {
        let branch_idx = self.branch_idx();
        let mut data = [(0usize, 0usize); 6];
        let mut n = 0usize;

        // First: all KCL entries
        if let Some(pos_idx) = self.positive.as_ref().map(Variable::idx) {
            data[n] = (pos_idx, branch_idx);
            n += 1;
        }
        if let Some(neg_idx) = self.negative.as_ref().map(Variable::idx) {
            data[n] = (neg_idx, branch_idx);
            n += 1;
        }
        // Then: all branch equation entries
        if let Some(pos_idx) = self.positive.as_ref().map(Variable::idx) {
            data[n] = (branch_idx, pos_idx);
            n += 1;
        }
        if let Some(neg_idx) = self.negative.as_ref().map(Variable::idx) {
            data[n] = (branch_idx, neg_idx);
            n += 1;
        }
        if let Some(ctrl_pos_idx) = self.controlling_positive.as_ref().map(Variable::idx) {
            data[n] = (branch_idx, ctrl_pos_idx);
            n += 1;
        }
        if let Some(ctrl_neg_idx) = self.controlling_negative.as_ref().map(Variable::idx) {
            data[n] = (branch_idx, ctrl_neg_idx);
            n += 1;
        }

        if n == 0 {
            None
        } else {
            Some(StampIndices::new(&data[..n]))
        }
    }

    /// Returns the AC triples for the VCVS
    pub fn ac_triples(&self) -> Triples<ComplexNumeric, 6> {
        let branch_idx = self.branch_idx();
        let gain = self.options.gain;
        let one = Complex::new(1.0, 0.0);
        let minus_one = Complex::new(-1.0, 0.0);
        let mut data = [(0usize, 0usize, Complex::new(0.0, 0.0)); 6];
        let mut n = 0usize;

        if let Some(pos_idx) = self.positive.as_ref().map(Variable::idx) {
            data[n] = (pos_idx, branch_idx, one);
            n += 1;
            data[n] = (branch_idx, pos_idx, one);
            n += 1;
        }
        if let Some(neg_idx) = self.negative.as_ref().map(Variable::idx) {
            data[n] = (neg_idx, branch_idx, minus_one);
            n += 1;
            data[n] = (branch_idx, neg_idx, minus_one);
            n += 1;
        }
        if let Some(ctrl_pos_idx) = self.controlling_positive.as_ref().map(Variable::idx) {
            data[n] = (branch_idx, ctrl_pos_idx, Complex::new(-gain, 0.0));
            n += 1;
        }
        if let Some(ctrl_neg_idx) = self.controlling_negative.as_ref().map(Variable::idx) {
            data[n] = (branch_idx, ctrl_neg_idx, Complex::new(gain, 0.0));
            n += 1;
        }

        Triples::new(&data[..n])
    }
}
