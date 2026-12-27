pub mod constant;

// Current-Controlled Current Source (CCCS) - F source

use crate::frontends::spice::{ProcessSpiceElement, Rule};
use crate::models::Variable;
use crate::spot::Numeric;
use crate::{Element, FrontendError};
use pest::iterators::Pair;
use std::sync::Arc;

use crate::models::controlled_sources::spice::process_cccs;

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
