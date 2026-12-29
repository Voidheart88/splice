//! Constant MNA contributions of a current-controlled voltage source.
//!
//! A CCVS is [`ModelKind::Linear`](crate::models::ModelKind): its stamps never
//! depend on the solution, the frequency or the timestep.

use super::CCVSBundle;
use crate::models::*;
use crate::spot::*;

/// The CCVS MNA stamp: the KCL rows of the output branch plus the branch
/// equation `V(pos)-V(neg) - gain*I(ctrl) = 0`.
///
/// Data-taking: the device store calls this per CCVS; the [`CCVSBundle`]
/// method delegates to it.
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

impl CCVSBundle {
    /// Returns the constant triples for the CCVS.
    ///
    /// MNA formulation:
    /// - KCL: `I_branch` enters positive, leaves negative.
    /// - Branch equation: `V(pos)-V(neg) - gain*I(ctrl) = 0`.
    pub fn triples(&self) -> Triples<Numeric, 6> {
        ccvs_triples(
            self.branch_idx(),
            self.positive().map(|v| v.idx()),
            self.negative().map(|v| v.idx()),
            self.controlling_branch().map(|v| v.idx()),
            self.options.gain,
        )
    }

    /// Returns the triple indices for the CCVS.
    pub fn stamp_indices(&self) -> Option<StampIndices<6>> {
        let branch_idx = self.branch_idx();
        let mut data = [(0usize, 0usize); 6];
        let mut n = 0usize;

        // KCL entries: the output branch current.
        if let Some(pos_idx) = self.positive.as_ref().map(Variable::idx) {
            data[n] = (pos_idx, branch_idx);
            n += 1;
        }
        if let Some(neg_idx) = self.negative.as_ref().map(Variable::idx) {
            data[n] = (neg_idx, branch_idx);
            n += 1;
        }
        // Branch equation entries.
        if let Some(pos_idx) = self.positive.as_ref().map(Variable::idx) {
            data[n] = (branch_idx, pos_idx);
            n += 1;
        }
        if let Some(neg_idx) = self.negative.as_ref().map(Variable::idx) {
            data[n] = (branch_idx, neg_idx);
            n += 1;
        }
        if let Some(ctrl_idx) = self.controlling_branch.as_ref().map(Variable::idx) {
            data[n] = (branch_idx, ctrl_idx);
            n += 1;
        }

        if n == 0 {
            None
        } else {
            Some(StampIndices::new(&data[..n]))
        }
    }

    /// Returns the AC triples for the CCVS.
    ///
    /// The CCVS is linear and frequency independent, so the AC stamp has the
    /// same structure as the DC stamp with real-valued complex entries.
    pub fn ac_triples(&self) -> Triples<ComplexNumeric, 6> {
        let branch_idx = self.branch_idx();
        let gain = self.options.gain;
        let one = Complex::new(1.0, 0.0);
        let minus_one = Complex::new(-1.0, 0.0);
        let mut data = [(0usize, 0usize, Complex::new(0.0, 0.0)); 6];
        let mut n = 0usize;

        // KCL entries: the output branch current.
        if let Some(pos_idx) = self.positive.as_ref().map(Variable::idx) {
            data[n] = (pos_idx, branch_idx, one);
            n += 1;
        }
        if let Some(neg_idx) = self.negative.as_ref().map(Variable::idx) {
            data[n] = (neg_idx, branch_idx, minus_one);
            n += 1;
        }
        // Branch equation entries.
        if let Some(pos_idx) = self.positive.as_ref().map(Variable::idx) {
            data[n] = (branch_idx, pos_idx, one);
            n += 1;
        }
        if let Some(neg_idx) = self.negative.as_ref().map(Variable::idx) {
            data[n] = (branch_idx, neg_idx, minus_one);
            n += 1;
        }
        if let Some(ctrl_idx) = self.controlling_branch.as_ref().map(Variable::idx) {
            data[n] = (branch_idx, ctrl_idx, Complex::new(-gain, 0.0));
            n += 1;
        }

        Triples::new(&data[..n])
    }
}
