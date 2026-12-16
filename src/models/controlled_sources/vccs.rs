use crate::frontends::spice::{ProcessSpiceElement, Rule};
use crate::models::{StampIndices, Triples, Variable};
use crate::spot::Numeric;
use crate::{Element, FrontendError};
use pest::iterators::Pair;
use std::sync::Arc;

use crate::models::controlled_sources::spice::process_vccs;
use num::Complex;

type ComplexNumeric = Complex<Numeric>;

/// Four-terminal transconductance pattern for a VCCS.
fn vccs_triples(
    pos: usize,
    neg: usize,
    ctrl_pos: usize,
    ctrl_neg: usize,
    gm: Numeric,
) -> Triples<ComplexNumeric, 4> {
    Triples::new(&[
        (pos, ctrl_pos, Complex::new(gm, 0.0)),
        (pos, ctrl_neg, Complex::new(-gm, 0.0)),
        (neg, ctrl_pos, Complex::new(-gm, 0.0)),
        (neg, ctrl_neg, Complex::new(gm, 0.0)),
    ])
}

/// Options for a voltage-controlled current source (VCCS)
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct VCCSOptions {
    /// Transconductance (output current = transconductance * control voltage)
    pub transconductance: Numeric,
}

impl Default for VCCSOptions {
    fn default() -> Self {
        Self {
            transconductance: 1.0,
        }
    }
}

/// Voltage-Controlled Current Source (VCCS) - G source.
///
/// Output current is proportional to controlling voltage.
/// SPICE syntax: `G{name} {pos} {neg} {ctrl_pos} {ctrl_neg} {transconductance}`
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct VCCSBundle {
    name: Arc<str>,
    /// Positive output node
    positive: Option<Variable>,
    /// Negative output node  
    negative: Option<Variable>,
    /// Positive controlling node
    controlling_positive: Option<Variable>,
    /// Negative controlling node
    controlling_negative: Option<Variable>,
    /// Source options including transconductance
    options: VCCSOptions,
}

impl VCCSBundle {
    /// Creates a new VCCS bundle
    pub fn new(
        name: Arc<str>,
        positive: Option<Variable>,
        negative: Option<Variable>,
        controlling_positive: Option<Variable>,
        controlling_negative: Option<Variable>,
        options: Option<VCCSOptions>,
    ) -> Self {
        Self {
            name,
            positive,
            negative,
            controlling_positive,
            controlling_negative,
            options: options.unwrap_or_default(),
        }
    }

    /// Returns the name of the VCCS
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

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

    /// Returns the node indices for the VCCS
    pub fn node_indices(&self) -> (Option<usize>, Option<usize>, Option<usize>, Option<usize>) {
        (
            self.positive.as_ref().map(|v| v.idx()),
            self.negative.as_ref().map(|v| v.idx()),
            self.controlling_positive.as_ref().map(|v| v.idx()),
            self.controlling_negative.as_ref().map(|v| v.idx()),
        )
    }

    /// Returns the AC triples for the VCCS
    /// For AC analysis, the VCCS behaves the same as in DC since it's a linear element
    pub fn ac_triples(&self) -> Triples<ComplexNumeric, 4> {
        let terminals = (
            self.positive.as_ref().map(|v| v.idx()),
            self.negative.as_ref().map(|v| v.idx()),
            self.controlling_positive.as_ref().map(|v| v.idx()),
            self.controlling_negative.as_ref().map(|v| v.idx()),
        );
        let gm = self.options.transconductance;
        match terminals {
            // VCCS AC contributions (same as DC since it's linear and frequency-independent)
            (Some(pos), Some(neg), Some(ctrl_pos), Some(ctrl_neg)) => {
                vccs_triples(pos, neg, ctrl_pos, ctrl_neg, gm)
            }
            _ => Triples::new(&[]),
        }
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

    /// Returns the VCCS options
    pub const fn options(&self) -> &VCCSOptions {
        &self.options
    }
}

impl ProcessSpiceElement for VCCSBundle {
    fn process(
        element: Pair<Rule>,
        variables: &mut Vec<Variable>,
        var_map: &mut std::collections::HashMap<Arc<str>, usize>,
    ) -> Result<Element, FrontendError> {
        // Delegate to the module-level function
        process_vccs(element, variables, var_map)
    }
}
