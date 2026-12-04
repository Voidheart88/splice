use crate::frontends::spice::{ProcessSpiceElement, Rule};
use crate::models::{TripleIdx, Triples, Variable};
use crate::spot::Numeric;
use crate::{Element, FrontendError};
use pest::iterators::Pair;
use std::sync::Arc;

use num::Complex;

type ComplexNumeric = Complex<Numeric>;

/// Options for a voltage-controlled voltage source (VCVS)
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct VCVSOptions {
    /// Voltage gain (output voltage = gain * control voltage)
    pub gain: Numeric,
}

impl Default for VCVSOptions {
    fn default() -> Self {
        Self { gain: 1.0 }
    }
}

/// Voltage-Controlled Voltage Source (VCVS) - E source.
///
/// Output voltage is proportional to controlling voltage.
/// SPICE syntax: `E{name} {pos} {neg} {ctrl_pos} {ctrl_neg} {gain}`
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct VCVSBundle {
    name: Arc<str>,
    /// Branch current variable (MNA unknown)
    branch: Variable,
    /// Positive output node
    positive: Option<Variable>,
    /// Negative output node
    negative: Option<Variable>,
    /// Positive controlling node
    controlling_positive: Option<Variable>,
    /// Negative controlling node
    controlling_negative: Option<Variable>,
    /// Source options including gain
    options: VCVSOptions,
}

impl VCVSBundle {
    /// Creates a new VCVS bundle
    pub fn new(
        name: Arc<str>,
        branch: Variable,
        positive: Option<Variable>,
        negative: Option<Variable>,
        controlling_positive: Option<Variable>,
        controlling_negative: Option<Variable>,
        options: Option<VCVSOptions>,
    ) -> Self {
        Self {
            name,
            branch,
            positive,
            negative,
            controlling_positive,
            controlling_negative,
            options: options.unwrap_or_default(),
        }
    }

    /// Returns the name of the VCVS
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Returns the branch current variable index.
    pub const fn branch_idx(&self) -> usize {
        self.branch.idx()
    }

    /// Returns the constant triples for the VCVS.
    ///
    /// MNA formulation:
    /// - KCL: `I_branch` enters positive, leaves negative.
    /// - Branch equation: `V(pos)-V(neg) - gain*(V(ctrl+)-V(ctrl-)) = 0`.
    pub fn triples(&self) -> Triples<Numeric, 6> {
        let branch_idx = self.branch_idx();
        let gain = self.options.gain;
        let mut data = [(0usize, 0usize, 0.0f64); 6];
        let mut n = 0usize;

        // First: all KCL entries
        if let Some(pos_idx) = self.positive.as_ref().map(Variable::idx) {
            data[n] = (pos_idx, branch_idx, 1.0);
            n += 1;
        }
        if let Some(neg_idx) = self.negative.as_ref().map(Variable::idx) {
            data[n] = (neg_idx, branch_idx, -1.0);
            n += 1;
        }
        // Then: all branch equation entries
        if let Some(pos_idx) = self.positive.as_ref().map(Variable::idx) {
            data[n] = (branch_idx, pos_idx, 1.0);
            n += 1;
        }
        if let Some(neg_idx) = self.negative.as_ref().map(Variable::idx) {
            data[n] = (branch_idx, neg_idx, -1.0);
            n += 1;
        }
        if let Some(ctrl_pos_idx) = self.controlling_positive.as_ref().map(Variable::idx) {
            data[n] = (branch_idx, ctrl_pos_idx, -gain);
            n += 1;
        }
        if let Some(ctrl_neg_idx) = self.controlling_negative.as_ref().map(Variable::idx) {
            data[n] = (branch_idx, ctrl_neg_idx, gain);
            n += 1;
        }

        Triples::new(&data[..n])
    }

    /// Returns the triple indices for the VCVS
    pub fn triple_idx(&self) -> Option<TripleIdx<6>> {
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
            Some(TripleIdx::new(&data[..n]))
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

    /// Returns the node indices for the VCVS
    pub fn node_indices(&self) -> (Option<usize>, Option<usize>, Option<usize>, Option<usize>) {
        (
            self.positive.as_ref().map(|v| v.idx()),
            self.negative.as_ref().map(|v| v.idx()),
            self.controlling_positive.as_ref().map(|v| v.idx()),
            self.controlling_negative.as_ref().map(|v| v.idx()),
        )
    }

    /// Returns the positive output node
    pub fn positive(&self) -> Option<Variable> {
        self.positive.clone()
    }

    /// Returns the negative output node
    pub fn negative(&self) -> Option<Variable> {
        self.negative.clone()
    }

    /// Returns the positive controlling node
    pub fn control_positive(&self) -> Option<Variable> {
        self.controlling_positive.clone()
    }

    /// Returns the negative controlling node
    pub fn control_negative(&self) -> Option<Variable> {
        self.controlling_negative.clone()
    }

    /// Returns the VCVS options
    pub const fn options(&self) -> &VCVSOptions {
        &self.options
    }
}

impl ProcessSpiceElement for VCVSBundle {
    fn process(
        element: Pair<Rule>,
        variables: &mut Vec<Variable>,
        elements: &mut Vec<Element>,
        var_map: &mut std::collections::HashMap<Arc<str>, usize>,
    ) -> Result<(), FrontendError> {
        // Delegate to the module-level function
        crate::models::controlled_sources::spice::process_vcvs(
            element, variables, elements, var_map,
        )
    }
}
