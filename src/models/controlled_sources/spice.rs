// SPICE parser support for controlled sources
// This module handles parsing of controlled sources from SPICE netlists

use super::{CCCSBundle, CCVSBundle, VCCSBundle, VCVSBundle};
use crate::frontends::spice::Rule;
use crate::models::spice_utils::SpiceParser;
use crate::models::variable_utils::VariableBuilder;
use crate::models::Unit;
use crate::models::controlled_sources::cccs::CCCSOptions;
use crate::models::controlled_sources::ccvs::CCVSOptions;
use crate::models::controlled_sources::vccs::VCCSOptions;
use crate::models::controlled_sources::vcvrs::VCVSOptions;
use crate::spot::Numeric;
use crate::{Element, FrontendError, Variable};
use pest::iterators::Pair;
use std::collections::HashMap;
use std::sync::Arc;

/// Processes a VCVS (E) source from SPICE format
/// Syntax: E{name} {pos} {neg} {ctrl_pos} {ctrl_neg} {gain}
pub fn process_vcvs(
    element: Pair<Rule>,
    variables: &mut Vec<Variable>,
    elements: &mut Vec<Element>,
    var_map: &mut std::collections::HashMap<Arc<str>, usize>,
) -> Result<(), FrontendError> {
    let mut parser = SpiceParser::new(element);

    // Parse name and nodes
    let name_str = parser.parse_name("VCVS")?;
    let pos_node = parser.parse_node("VCVS", "positive")?;
    let neg_node = parser.parse_node("VCVS", "negative")?;
    let ctrl_pos_node = parser.parse_node("VCVS", "controlling positive")?;
    let ctrl_neg_node = parser.parse_node("VCVS", "controlling negative")?;
    let gain = parser.parse_value("VCVS", "gain")?;

    // Use VariableBuilder for clean variable creation
    let mut builder = VariableBuilder::with_index(variables.len());
    let (pos_var, neg_var, ctrl_pos_var, ctrl_neg_var) = builder.get_or_create_quad(
        &pos_node,
        &neg_node,
        &ctrl_pos_node,
        &ctrl_neg_node,
        Unit::Volt,
        var_map,
        variables,
    );

    // Create VCVS bundle
    let vcvs = VCVSBundle::new(
        Arc::from(name_str),
        Some(pos_var),
        Some(neg_var),
        Some(ctrl_pos_var),
        Some(ctrl_neg_var),
        Some(VCVSOptions { gain }),
    );

    elements.push(Element::VCVS(vcvs));

    Ok(())
}

/// Processes a VCCS (G) source from SPICE format
/// Syntax: G{name} {pos} {neg} {ctrl_pos} {ctrl_neg} {transconductance}
pub fn process_vccs(
    element: Pair<Rule>,
    variables: &mut Vec<Variable>,
    elements: &mut Vec<Element>,
    var_map: &mut HashMap<Arc<str>, usize>,
) -> Result<(), FrontendError> {
    let mut parser = SpiceParser::new(element);

    // Parse name and nodes
    let name_str = parser.parse_name("VCCS")?;
    let pos_node = parser.parse_node("VCCS", "positive")?;
    let neg_node = parser.parse_node("VCCS", "negative")?;
    let ctrl_pos_node = parser.parse_node("VCCS", "controlling positive")?;
    let ctrl_neg_node = parser.parse_node("VCCS", "controlling negative")?;
    let transconductance = parser.parse_value("VCCS", "transconductance")?;

    // Use VariableBuilder for clean variable creation
    let mut builder = VariableBuilder::with_index(variables.len());
    let (pos_var, neg_var, ctrl_pos_var, ctrl_neg_var) = builder.get_or_create_quad(
        &pos_node,
        &neg_node,
        &ctrl_pos_node,
        &ctrl_neg_node,
        Unit::Volt,
        var_map,
        variables,
    );

    // Create VCCS bundle
    let vccs = VCCSBundle::new(
        Arc::from(name_str),
        Some(pos_var),
        Some(neg_var),
        Some(ctrl_pos_var),
        Some(ctrl_neg_var),
        Some(VCCSOptions { transconductance }),
    );

    elements.push(Element::VCCS(vccs));

    Ok(())
}

/// Processes a CCCS (F) source from SPICE format
/// Syntax: F{name} {pos} {neg} {ctrl_branch} {gain}
pub fn process_cccs(
    element: Pair<Rule>,
    variables: &mut Vec<Variable>,
    elements: &mut Vec<Element>,
    var_map: &mut HashMap<Arc<str>, usize>,
) -> Result<(), FrontendError> {
    let mut parser = SpiceParser::new(element);

    // Parse name and nodes
    let name_str = parser.parse_name("CCCS")?;
    let pos_node = parser.parse_node("CCCS", "positive")?;
    let neg_node = parser.parse_node("CCCS", "negative")?;
    let ctrl_branch = parser.parse_node("CCCS", "controlling branch")?;
    let gain = parser.parse_value("CCCS", "gain")?;

    // Use VariableBuilder for clean variable creation
    let mut builder = VariableBuilder::with_index(variables.len());
    let (pos_var, neg_var, ctrl_branch_var) = builder.get_or_create_controlled_source(
        &pos_node,
        &neg_node,
        &ctrl_branch,
        var_map,
        variables,
    );

    // Create CCCS bundle
    let cccs = CCCSBundle::new(
        Arc::from(name_str),
        Some(pos_var),
        Some(neg_var),
        Some(ctrl_branch_var),
        Some(CCCSOptions { gain }),
    );

    elements.push(Element::CCCS(cccs));

    Ok(())
}

/// Processes a CCVS (H) source from SPICE format
/// Syntax: H{name} {pos} {neg} {ctrl_branch} {gain}
pub fn process_ccvs(
    element: Pair<Rule>,
    variables: &mut Vec<Variable>,
    elements: &mut Vec<Element>,
    var_map: &mut HashMap<Arc<str>, usize>,
) -> Result<(), FrontendError> {
    let mut parser = SpiceParser::new(element);

    // Parse name and nodes
    let name_str = parser.parse_name("CCVS")?;
    let pos_node = parser.parse_node("CCVS", "positive")?;
    let neg_node = parser.parse_node("CCVS", "negative")?;
    let ctrl_branch = parser.parse_node("CCVS", "controlling branch")?;
    let gain = parser.parse_value("CCVS", "gain")?;

    // Use VariableBuilder for clean variable creation
    let mut builder = VariableBuilder::with_index(variables.len());
    let (pos_var, neg_var, ctrl_branch_var) = builder.get_or_create_controlled_source(
        &pos_node,
        &neg_node,
        &ctrl_branch,
        var_map,
        variables,
    );

    // Create CCVS bundle
    let ccvs = CCVSBundle::new(
        Arc::from(name_str),
        Some(pos_var),
        Some(neg_var),
        Some(ctrl_branch_var),
        Some(CCVSOptions { gain }),
    );

    elements.push(Element::CCVS(ccvs));

    Ok(())
}
