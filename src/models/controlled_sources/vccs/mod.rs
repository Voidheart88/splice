pub mod constant;

use crate::frontends::spice::{ProcessSpiceElement, Rule};
use crate::models::Variable;
use crate::spot::Numeric;
use crate::{Element, FrontendError};
use pest::iterators::Pair;
use std::sync::Arc;

use crate::models::controlled_sources::spice::process_vccs;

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

    /// Returns the node indices for the VCCS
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
