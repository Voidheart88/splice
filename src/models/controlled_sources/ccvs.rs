//! Current-Controlled Voltage Source (CCVS) - H source.
//!
//! The CCVS is a voltage source whose output voltage is proportional to the
//! current through a controlling branch: `V(pos) - V(neg) = gain * I(ctrl)`.
//!
//! SPICE syntax: `H{name} {pos} {neg} {ctrl_branch} {gain}`

use crate::frontends::spice::{ProcessSpiceElement, Rule};
use crate::models::{StampIndices, Triples, Variable};
use crate::spot::Numeric;
use crate::{Element, FrontendError};
use pest::iterators::Pair;
use std::sync::Arc;

use num::Complex;

type ComplexNumeric = Complex<Numeric>;

/// Options for a current-controlled voltage source (CCVS).
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct CCVSOptions {
    /// Transresistance gain (output voltage = gain * controlling current).
    pub gain: Numeric,
}

impl Default for CCVSOptions {
    fn default() -> Self {
        Self { gain: 1.0 }
    }
}

/// Current-Controlled Voltage Source (CCVS) - H source.
///
/// The output is a voltage source (with its own MNA branch unknown) whose
/// voltage is controlled by the current through another element's branch.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct CCVSBundle {
    name: Arc<str>,
    /// Branch current variable of the output voltage source (MNA unknown).
    branch: Variable,
    positive: Option<Variable>,
    negative: Option<Variable>,
    controlling_branch: Option<Variable>,
    options: CCVSOptions,
}

impl CCVSBundle {
    /// Creates a new CCVS bundle.
    pub fn new(
        name: Arc<str>,
        branch: Variable,
        positive: Option<Variable>,
        negative: Option<Variable>,
        controlling_branch: Option<Variable>,
        options: Option<CCVSOptions>,
    ) -> Self {
        Self {
            name,
            branch,
            positive,
            negative,
            controlling_branch,
            options: options.unwrap_or_default(),
        }
    }

    /// Returns the name of the CCVS.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Returns the branch current variable index of the output source.
    pub const fn branch_idx(&self) -> usize {
        self.branch.idx()
    }

    /// Returns the positive output node.
    pub fn positive(&self) -> Option<Variable> {
        self.positive.clone()
    }

    /// Returns the negative output node.
    pub fn negative(&self) -> Option<Variable> {
        self.negative.clone()
    }

    /// Returns the controlling branch.
    pub fn controlling_branch(&self) -> Option<Variable> {
        self.controlling_branch.clone()
    }

    /// Returns the CCVS options.
    pub const fn options(&self) -> &CCVSOptions {
        &self.options
    }

    /// Returns the constant triples for the CCVS.
    ///
    /// MNA formulation:
    /// - KCL: `I_branch` enters positive, leaves negative.
    /// - Branch equation: `V(pos)-V(neg) - gain*I(ctrl) = 0`.
    pub fn triples(&self) -> Triples<Numeric, 6> {
        let branch_idx = self.branch_idx();
        let gain = self.options.gain;
        let mut data = [(0usize, 0usize, 0.0); 6];
        let mut n = 0usize;

        // CHECK: This could be a Match
        // KCL entries: the output branch current.
        if let Some(pos_idx) = self.positive.as_ref().map(Variable::idx) {
            data[n] = (pos_idx, branch_idx, 1.0);
            n += 1;
        }
        if let Some(neg_idx) = self.negative.as_ref().map(Variable::idx) {
            data[n] = (neg_idx, branch_idx, -1.0);
            n += 1;
        }
        // Branch equation entries.
        if let Some(pos_idx) = self.positive.as_ref().map(Variable::idx) {
            data[n] = (branch_idx, pos_idx, 1.0);
            n += 1;
        }
        if let Some(neg_idx) = self.negative.as_ref().map(Variable::idx) {
            data[n] = (branch_idx, neg_idx, -1.0);
            n += 1;
        }
        if let Some(ctrl_idx) = self.controlling_branch.as_ref().map(Variable::idx) {
            data[n] = (branch_idx, ctrl_idx, -gain);
            n += 1;
        }

        Triples::new(&data[..n])
    }

    /// Returns the triple indices for the CCVS.
    pub fn stamp_indices(&self) -> Option<StampIndices<6>> {
        let branch_idx = self.branch_idx();
        let mut data = [(0usize, 0usize); 6];
        let mut n = 0usize;

        // CHECK: This could be a Match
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

        // CHECK: This could be a Match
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

impl ProcessSpiceElement for CCVSBundle {
    fn process(
        element: Pair<Rule>,
        variables: &mut Vec<Variable>,
        var_map: &mut std::collections::HashMap<Arc<str>, usize>,
    ) -> Result<Element, FrontendError> {
        // Delegate to the module-level function
        crate::models::controlled_sources::spice::process_ccvs(element, variables, var_map)
    }
}
