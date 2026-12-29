//! Current-Controlled Voltage Source (CCVS) - H source.
//!
//! The CCVS is a voltage source whose output voltage is proportional to the
//! current through a controlling branch: `V(pos) - V(neg) = gain * I(ctrl)`.
//!
//! SPICE syntax: `H{name} {pos} {neg} {ctrl_branch} {gain}`

pub mod constant;
use crate::frontends::spice::{ProcessSpiceElement, Rule};
use crate::models::Variable;
use crate::spot::Numeric;
use crate::{Element, FrontendError};
use pest::iterators::Pair;
use std::sync::Arc;

use crate::models::controlled_sources::spice::process_ccvs;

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
}

impl ProcessSpiceElement for CCVSBundle {
    fn process(
        element: Pair<Rule>,
        variables: &mut Vec<Variable>,
        var_map: &mut std::collections::HashMap<Arc<str>, usize>,
    ) -> Result<Element, FrontendError> {
        // Delegate to the module-level function
        process_ccvs(element, variables, var_map)
    }
}
