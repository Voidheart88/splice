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
use crate::{Element, Variable};

/// Serde representation of a VCVS source
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerdeVCVS {
    pub name: String,
    pub positive: String,
    pub negative: String,
    pub controlling_positive: String,
    pub controlling_negative: String,
    pub gain: f64,
}

/// Serde representation of a VCCS source
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerdeVCCS {
    pub name: String,
    pub positive: String,
    pub negative: String,
    pub controlling_positive: String,
    pub controlling_negative: String,
    pub transconductance: f64,
}

/// Serde representation of a CCCS source
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerdeCCCS {
    pub name: String,
    pub positive: String,
    pub negative: String,
    pub controlling_branch: String,
    pub gain: f64,
}

/// Serde representation of a CCVS source
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerdeCCVS {
    pub name: String,
    pub positive: String,
    pub negative: String,
    pub controlling_branch: String,
    pub gain: f64,
}

impl ProcessSerdeElement for SerdeVCVS {
    fn process(
        &self,
        variables: &mut Vec<Variable>,
        elements: &mut Vec<Element>,
        var_map: &mut HashMap<Arc<str>, usize>,
    ) {
        // Create variables for output nodes
        let pos_idx = variables.len();
        let pos_var = Variable::new(Arc::from(self.positive.as_str()), Unit::Volt, pos_idx);
        variables.push(pos_var.clone());
        var_map.insert(Arc::from(self.positive.as_str()), pos_idx);

        let neg_idx = variables.len();
        let neg_var = Variable::new(Arc::from(self.negative.as_str()), Unit::Volt, neg_idx);
        variables.push(neg_var.clone());
        var_map.insert(Arc::from(self.negative.as_str()), neg_idx);

        // Create variables for controlling nodes
        let ctrl_pos_idx = variables.len();
        let ctrl_pos_var = Variable::new(Arc::from(self.controlling_positive.as_str()), Unit::Volt, ctrl_pos_idx);
        variables.push(ctrl_pos_var.clone());
        var_map.insert(Arc::from(self.controlling_positive.as_str()), ctrl_pos_idx);

        let ctrl_neg_idx = variables.len();
        let ctrl_neg_var = Variable::new(Arc::from(self.controlling_negative.as_str()), Unit::Volt, ctrl_neg_idx);
        variables.push(ctrl_neg_var.clone());
        var_map.insert(Arc::from(self.controlling_negative.as_str()), ctrl_neg_idx);

        // Create VCVS bundle
        let vcvs = VCVSBundle::new(
            Arc::from(self.name.as_str()),
            Some(pos_var),
            Some(neg_var),
            Some(ctrl_pos_var),
            Some(ctrl_neg_var),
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
        // Create variables for output nodes
        let pos_idx = variables.len();
        let pos_var = Variable::new(Arc::from(self.positive.as_str()), Unit::Volt, pos_idx);
        variables.push(pos_var.clone());
        var_map.insert(Arc::from(self.positive.as_str()), pos_idx);

        let neg_idx = variables.len();
        let neg_var = Variable::new(Arc::from(self.negative.as_str()), Unit::Volt, neg_idx);
        variables.push(neg_var.clone());
        var_map.insert(Arc::from(self.negative.as_str()), neg_idx);

        // Create variables for controlling nodes
        let ctrl_pos_idx = variables.len();
        let ctrl_pos_var = Variable::new(Arc::from(self.controlling_positive.as_str()), Unit::Volt, ctrl_pos_idx);
        variables.push(ctrl_pos_var.clone());
        var_map.insert(Arc::from(self.controlling_positive.as_str()), ctrl_pos_idx);

        let ctrl_neg_idx = variables.len();
        let ctrl_neg_var = Variable::new(Arc::from(self.controlling_negative.as_str()), Unit::Volt, ctrl_neg_idx);
        variables.push(ctrl_neg_var.clone());
        var_map.insert(Arc::from(self.controlling_negative.as_str()), ctrl_neg_idx);

        // Create VCCS bundle
        let vccs = VCCSBundle::new(
            Arc::from(self.name.as_str()),
            Some(pos_var),
            Some(neg_var),
            Some(ctrl_pos_var),
            Some(ctrl_neg_var),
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
        // Create variables for output nodes
        let pos_idx = variables.len();
        let pos_var = Variable::new(Arc::from(self.positive.as_str()), Unit::Volt, pos_idx);
        variables.push(pos_var.clone());
        var_map.insert(Arc::from(self.positive.as_str()), pos_idx);

        let neg_idx = variables.len();
        let neg_var = Variable::new(Arc::from(self.negative.as_str()), Unit::Volt, neg_idx);
        variables.push(neg_var.clone());
        var_map.insert(Arc::from(self.negative.as_str()), neg_idx);

        // Create variable for controlling branch
        let ctrl_branch_idx = variables.len();
        let ctrl_branch_var = Variable::new(Arc::from(self.controlling_branch.as_str()), Unit::Volt, ctrl_branch_idx);
        variables.push(ctrl_branch_var.clone());
        var_map.insert(Arc::from(self.controlling_branch.as_str()), ctrl_branch_idx);

        // Create CCCS bundle
        let cccs = CCCSBundle::new(
            Arc::from(self.name.as_str()),
            Some(pos_var),
            Some(neg_var),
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
        // Create variables for output nodes
        let pos_idx = variables.len();
        let pos_var = Variable::new(Arc::from(self.positive.as_str()), Unit::Volt, pos_idx);
        variables.push(pos_var.clone());
        var_map.insert(Arc::from(self.positive.as_str()), pos_idx);

        let neg_idx = variables.len();
        let neg_var = Variable::new(Arc::from(self.negative.as_str()), Unit::Volt, neg_idx);
        variables.push(neg_var.clone());
        var_map.insert(Arc::from(self.negative.as_str()), neg_idx);

        // Create variable for controlling branch
        let ctrl_branch_idx = variables.len();
        let ctrl_branch_var = Variable::new(Arc::from(self.controlling_branch.as_str()), Unit::Volt, ctrl_branch_idx);
        variables.push(ctrl_branch_var.clone());
        var_map.insert(Arc::from(self.controlling_branch.as_str()), ctrl_branch_idx);

        // Create CCVS bundle
        let ccvs = CCVSBundle::new(
            Arc::from(self.name.as_str()),
            Some(pos_var),
            Some(neg_var),
            Some(ctrl_branch_var),
            Some(CCVSOptions { gain: self.gain }),
        );

        elements.push(Element::CCVS(ccvs));
    }
}
