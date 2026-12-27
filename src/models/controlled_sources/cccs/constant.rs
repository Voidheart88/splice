//! Constant MNA contributions of a current-controlled current source.
//!
//! A CCCS is [`ModelKind::Linear`](crate::models::ModelKind): its stamps never
//! depend on the solution, the frequency or the timestep.

use super::CCCSBundle;
use crate::models::*;
use crate::spot::*;

/// The CCCS MNA stamp: the gain entries from the controlling branch
/// current into the output nodes.
///
/// Grounded terminals stamp independently: a grounded output terminal needs
/// no equation row, and a missing controlling branch disables the element
/// entirely.
///
/// Data-taking: the device store calls this per CCCS; the [`CCCSBundle`]
/// method delegates to it.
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

impl CCCSBundle {
    /// Returns the constant triples for the CCCS
    /// CCCS equation: I(out) = gain * I(control)
    /// This contributes to the matrix as:
    /// pos * gain * `ctrl_branch`
    /// neg * -gain * `ctrl_branch`
    ///
    /// Grounded terminals stamp independently: a grounded output terminal
    /// needs no equation row, and a missing controlling branch disables
    /// the element entirely.
    pub fn triples(&self) -> Triples<Numeric, 4> {
        cccs_triples(
            self.positive().map(|v| v.idx()),
            self.negative().map(|v| v.idx()),
            self.controlling_branch().map(|v| v.idx()),
            self.options.gain,
        )
    }

    /// Returns the triple indices for the CCCS.
    ///
    /// Mirrors the positions [`Self::triples`] can stamp, including
    /// partial (grounded-terminal) connections.
    pub fn stamp_indices(&self) -> Option<StampIndices<4>> {
        let ctrl = self.controlling_branch.as_ref().map(|v| v.idx());
        let mut data = [(0usize, 0usize); 4];
        let mut n = 0usize;

        if let (Some(pos_idx), Some(ctrl_idx)) = (self.positive.as_ref().map(|v| v.idx()), ctrl) {
            data[n] = (pos_idx, ctrl_idx);
            n += 1;
        }
        if let (Some(neg_idx), Some(ctrl_idx)) = (self.negative.as_ref().map(|v| v.idx()), ctrl) {
            data[n] = (neg_idx, ctrl_idx);
            n += 1;
        }

        if n == 0 {
            None
        } else {
            Some(StampIndices::new(&data[..n]))
        }
    }

    /// Returns the AC triples for the CCCS
    /// For AC analysis, the CCCS behaves the same as in DC since it's a linear element
    pub fn ac_triples(&self) -> Triples<ComplexNumeric, 4> {
        let gain = ComplexNumeric::new(self.options.gain, 0.0);
        let ctrl = self.controlling_branch.as_ref().map(|v| v.idx());
        let mut data = [(0usize, 0usize, ComplexNumeric::new(0.0, 0.0)); 4];
        let mut n = 0usize;

        if let (Some(pos_idx), Some(ctrl_idx)) = (self.positive.as_ref().map(|v| v.idx()), ctrl) {
            data[n] = (pos_idx, ctrl_idx, gain);
            n += 1;
        }
        if let (Some(neg_idx), Some(ctrl_idx)) = (self.negative.as_ref().map(|v| v.idx()), ctrl) {
            data[n] = (neg_idx, ctrl_idx, -gain);
            n += 1;
        }

        Triples::new(&data[..n])
    }
}
