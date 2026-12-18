//! Constant MNA contributions of a voltage-controlled current source.
//!
//! A VCCS is [`ModelKind::Linear`](crate::models::ModelKind): its stamps never
//! depend on the solution, the frequency or the timestep.

use super::VCCSBundle;
use crate::models::*;
use crate::spot::*;

impl VCCSBundle {
    /// Returns the constant triples for the VCCS
    /// VCCS equation: I(out) = transconductance * (`V(ctrl_pos)` - `V(ctrl_neg)`)
    /// This contributes to the matrix as:
    /// pos * trans * `ctrl_pos`
    /// pos * -trans * `ctrl_neg`
    /// neg * -trans * `ctrl_pos`
    /// neg * trans * `ctrl_neg`
    ///
    /// Grounded terminals stamp independently: each output terminal is
    /// stamped against each connected control terminal.
    pub fn triples(&self) -> Triples<Numeric, 4> {
        let gm = self.options.transconductance;
        let ctrl_pos = self.controlling_positive.as_ref().map(|v| v.idx());
        let ctrl_neg = self.controlling_negative.as_ref().map(|v| v.idx());
        let mut data = [(0usize, 0usize, 0.0); 4];
        let mut n = 0usize;

        if let (Some(pos_idx), Some(cp)) = (self.positive.as_ref().map(|v| v.idx()), ctrl_pos) {
            data[n] = (pos_idx, cp, gm);
            n += 1;
        }
        if let (Some(pos_idx), Some(cn)) = (self.positive.as_ref().map(|v| v.idx()), ctrl_neg) {
            data[n] = (pos_idx, cn, -gm);
            n += 1;
        }
        if let (Some(neg_idx), Some(cp)) = (self.negative.as_ref().map(|v| v.idx()), ctrl_pos) {
            data[n] = (neg_idx, cp, -gm);
            n += 1;
        }
        if let (Some(neg_idx), Some(cn)) = (self.negative.as_ref().map(|v| v.idx()), ctrl_neg) {
            data[n] = (neg_idx, cn, gm);
            n += 1;
        }

        Triples::new(&data[..n])
    }

    /// Returns the triple indices for the VCCS.
    ///
    /// Mirrors the positions [`Self::triples`] can stamp, including
    /// partial (grounded-terminal) connections.
    pub fn stamp_indices(&self) -> Option<StampIndices<4>> {
        let ctrl_pos = self.controlling_positive.as_ref().map(|v| v.idx());
        let ctrl_neg = self.controlling_negative.as_ref().map(|v| v.idx());
        let mut data = [(0usize, 0usize); 4];
        let mut n = 0usize;

        if let (Some(pos_idx), Some(cp)) = (self.positive.as_ref().map(|v| v.idx()), ctrl_pos) {
            data[n] = (pos_idx, cp);
            n += 1;
        }
        if let (Some(pos_idx), Some(cn)) = (self.positive.as_ref().map(|v| v.idx()), ctrl_neg) {
            data[n] = (pos_idx, cn);
            n += 1;
        }
        if let (Some(neg_idx), Some(cp)) = (self.negative.as_ref().map(|v| v.idx()), ctrl_pos) {
            data[n] = (neg_idx, cp);
            n += 1;
        }
        if let (Some(neg_idx), Some(cn)) = (self.negative.as_ref().map(|v| v.idx()), ctrl_neg) {
            data[n] = (neg_idx, cn);
            n += 1;
        }

        if n == 0 {
            None
        } else {
            Some(StampIndices::new(&data[..n]))
        }
    }

    /// Returns the AC triples for the VCCS
    ///
    /// The VCCS is linear and frequency-independent, so the AC stamp is the
    /// DC stamp with complex entries - including the partial stamps of
    /// grounded terminals.
    pub fn ac_triples(&self) -> Triples<ComplexNumeric, 4> {
        let entries: Vec<(usize, usize, ComplexNumeric)> = self
            .triples()
            .as_slice()
            .iter()
            .map(|(row, col, value)| (*row, *col, Complex::new(*value, 0.0)))
            .collect();
        Triples::new(&entries)
    }
}
