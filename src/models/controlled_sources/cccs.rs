// Current-Controlled Current Source (CCCS) - F source

use crate::frontends::spice::{ProcessSpiceElement, Rule};
use crate::models::{StampIndices, Triples, Variable};
use crate::spot::Numeric;
use crate::{Element, FrontendError};
use pest::iterators::Pair;
use std::sync::Arc;

use crate::models::controlled_sources::spice::process_cccs;
use num::Complex;

type ComplexNumeric = Complex<Numeric>;

#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct CCCSOptions {
    pub gain: Numeric,
}

impl Default for CCCSOptions {
    fn default() -> Self {
        Self { gain: 1.0 }
    }
}

#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct CCCSBundle {
    name: Arc<str>,
    positive: Option<Variable>,
    negative: Option<Variable>,
    controlling_branch: Option<Variable>,
    options: CCCSOptions,
}

impl CCCSBundle {
    pub fn new(
        name: Arc<str>,
        positive: Option<Variable>,
        negative: Option<Variable>,
        controlling_branch: Option<Variable>,
        options: Option<CCCSOptions>,
    ) -> Self {
        Self {
            name,
            positive,
            negative,
            controlling_branch,
            options: options.unwrap_or_default(),
        }
    }

    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    pub fn positive(&self) -> Option<Variable> {
        self.positive.clone()
    }

    pub fn negative(&self) -> Option<Variable> {
        self.negative.clone()
    }

    pub fn controlling_branch(&self) -> Option<Variable> {
        self.controlling_branch.clone()
    }

    pub const fn options(&self) -> &CCCSOptions {
        &self.options
    }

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
        let gain = self.options.gain;
        let ctrl = self.controlling_branch.as_ref().map(|v| v.idx());
        let mut data = [(0usize, 0usize, 0.0); 4];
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

impl ProcessSpiceElement for CCCSBundle {
    fn process(
        element: Pair<Rule>,
        variables: &mut Vec<Variable>,
        var_map: &mut std::collections::HashMap<Arc<str>, usize>,
    ) -> Result<Element, FrontendError> {
        // Delegate to the module-level function
        process_cccs(element, variables, var_map)
    }
}
