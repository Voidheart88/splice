// Serde support for controlled sources
// This module will handle serialization/deserialization of controlled sources
// from/to JSON/YAML formats

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

use super::{CCCSBundle, CCVSBundle, VCCSBundle, VCVSBundle};
use crate::frontends::serde::ProcessSerdeElement;
use crate::models::Unit;
use crate::models::controlled_sources::cccs::CCCSOptions;
use crate::models::controlled_sources::ccvs::CCVSOptions;
use crate::models::controlled_sources::vccs::VCCSOptions;
use crate::models::controlled_sources::vcvrs::VCVSOptions;
use crate::models::variable_utils::VariableBuilder;
use crate::spot::Numeric;
use crate::{Element, Variable};

/// Serde representation of a VCVS source
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerdeVCVS {
    pub name: String,
    pub positive: String,
    pub negative: String,
    pub controlling_positive: String,
    pub controlling_negative: String,
    pub gain: Numeric,
}

/// Serde representation of a VCCS source
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerdeVCCS {
    pub name: String,
    pub positive: String,
    pub negative: String,
    pub controlling_positive: String,
    pub controlling_negative: String,
    pub transconductance: Numeric,
}

/// Serde representation of a CCCS source
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerdeCCCS {
    pub name: String,
    pub positive: String,
    pub negative: String,
    pub controlling_branch: String,
    pub gain: Numeric,
}

/// Serde representation of a CCVS source
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerdeCCVS {
    pub name: String,
    pub positive: String,
    pub negative: String,
    pub controlling_branch: String,
    pub gain: Numeric,
}

impl ProcessSerdeElement for SerdeVCVS {
    fn process(
        &self,
        variables: &mut Vec<Variable>,
        elements: &mut Vec<Element>,
        var_map: &mut HashMap<Arc<str>, usize>,
    ) {
        // Use VariableBuilder for clean variable creation
        let mut builder = VariableBuilder::with_index(variables.len());
        let branch_var = builder.create_branch(&self.name, Unit::Ampere, var_map, variables);
        let (pos_var, neg_var, ctrl_pos_var, ctrl_neg_var) = builder.get_or_create_quad(
            [
                &self.positive,
                &self.negative,
                &self.controlling_positive,
                &self.controlling_negative,
            ],
            Unit::Volt,
            var_map,
            variables,
        );

        // Create VCVS bundle
        let vcvs = VCVSBundle::new(
            Arc::from(self.name.as_str()),
            branch_var,
            pos_var,
            neg_var,
            ctrl_pos_var,
            ctrl_neg_var,
            Some(VCVSOptions { gain: self.gain }),
        );

        elements.push(Element::VCVS(vcvs));
    }
}

impl ProcessSerdeElement for SerdeVCCS {
    fn process(
        &self,
        variables: &mut Vec<Variable>,
        elements: &mut Vec<Element>,
        var_map: &mut HashMap<Arc<str>, usize>,
    ) {
        // Use VariableBuilder for clean variable creation
        let mut builder = VariableBuilder::with_index(variables.len());
        let (pos_var, neg_var, ctrl_pos_var, ctrl_neg_var) = builder.get_or_create_quad(
            [
                &self.positive,
                &self.negative,
                &self.controlling_positive,
                &self.controlling_negative,
            ],
            Unit::Volt,
            var_map,
            variables,
        );

        // Create VCCS bundle
        let vccs = VCCSBundle::new(
            Arc::from(self.name.as_str()),
            pos_var,
            neg_var,
            ctrl_pos_var,
            ctrl_neg_var,
            Some(VCCSOptions {
                transconductance: self.transconductance,
            }),
        );

        elements.push(Element::VCCS(vccs));
    }
}

impl ProcessSerdeElement for SerdeCCCS {
    fn process(
        &self,
        variables: &mut Vec<Variable>,
        elements: &mut Vec<Element>,
        var_map: &mut HashMap<Arc<str>, usize>,
    ) {
        // Use VariableBuilder for clean variable creation
        let mut builder = VariableBuilder::with_index(variables.len());
        let (pos_var, neg_var, ctrl_branch_var) = builder.get_or_create_controlled_source(
            &self.positive,
            &self.negative,
            &self.controlling_branch,
            var_map,
            variables,
        );

        // Create CCCS bundle
        let cccs = CCCSBundle::new(
            Arc::from(self.name.as_str()),
            pos_var,
            neg_var,
            Some(ctrl_branch_var),
            Some(CCCSOptions { gain: self.gain }),
        );

        elements.push(Element::CCCS(cccs));
    }
}

impl ProcessSerdeElement for SerdeCCVS {
    fn process(
        &self,
        variables: &mut Vec<Variable>,
        elements: &mut Vec<Element>,
        var_map: &mut HashMap<Arc<str>, usize>,
    ) {
        // Use VariableBuilder for clean variable creation
        let mut builder = VariableBuilder::with_index(variables.len());
        let (pos_var, neg_var, ctrl_branch_var) = builder.get_or_create_controlled_source(
            &self.positive,
            &self.negative,
            &self.controlling_branch,
            var_map,
            variables,
        );

        // Create CCVS bundle
        let ccvs = CCVSBundle::new(
            Arc::from(self.name.as_str()),
            pos_var,
            neg_var,
            Some(ctrl_branch_var),
            Some(CCVSOptions { gain: self.gain }),
        );

        elements.push(Element::CCVS(ccvs));
    }
}
