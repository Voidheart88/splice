// SPICE parser support for controlled sources
// This module handles parsing of controlled sources from SPICE netlists

use super::{CCCSBundle, CCVSBundle, VCCSBundle, VCVSBundle};
use crate::frontends::spice::Rule;
use crate::frontends::spice_parser_helpers::SpiceElementParser;
use crate::models::Unit;
use crate::models::controlled_sources::cccs::CCCSOptions;
use crate::models::controlled_sources::ccvs::CCVSOptions;
use crate::models::controlled_sources::vccs::VCCSOptions;
use crate::models::controlled_sources::vcvrs::VCVSOptions;
use crate::models::variable_utils::VariableBuilder;
use crate::{Element, FrontendError};
use pest::iterators::Pair;
use std::collections::HashMap;
use std::sync::Arc;

/// Processes a VCVS (E) source from SPICE format
/// Syntax: E{name} {pos} {neg} {`ctrl_pos`} {`ctrl_neg`} {gain}
pub fn process_vcvs(
    element: Pair<Rule>,
    variables: &mut Vec<crate::models::Variable>,
    var_map: &mut HashMap<Arc<str>, usize>,
) -> Result<Element, FrontendError> {
    let mut parser = SpiceElementParser::new(element);

    // Parse name and nodes. `parse_name` keeps the type prefix (e.g. "E1")
    // so elements with the same numeric suffix stay distinguishable.
    let name = parser.parse_name("VCVS")?;
    let pos_node = parser.parse_node("VCVS", name, "positive")?;
    let neg_node = parser.parse_node("VCVS", name, "negative")?;
    let ctrl_pos_node = parser.parse_node("VCVS", name, "controlling positive")?;
    let ctrl_neg_node = parser.parse_node("VCVS", name, "controlling negative")?;
    let gain = parser.parse_value("VCVS", name, "gain")?;

    // Use VariableBuilder for clean variable creation
    let mut builder = VariableBuilder::with_index(variables.len());
    let branch_var = builder.create_branch(name, Unit::Ampere, var_map, variables);
    let (pos_var, neg_var, ctrl_pos_var, ctrl_neg_var) = builder.get_or_create_quad(
        [pos_node, neg_node, ctrl_pos_node, ctrl_neg_node],
        Unit::Volt,
        var_map,
        variables,
    );

    // Create VCVS bundle
    let vcvs = VCVSBundle::new(
        Arc::from(name),
        branch_var,
        pos_var,
        neg_var,
        ctrl_pos_var,
        ctrl_neg_var,
        Some(VCVSOptions { gain }),
    );

    Ok(Element::VCVS(vcvs))
}

/// Processes a VCCS (G) source from SPICE format
/// Syntax: G{name} {pos} {neg} {`ctrl_pos`} {`ctrl_neg`} {transconductance}
pub fn process_vccs(
    element: Pair<Rule>,
    variables: &mut Vec<crate::models::Variable>,
    var_map: &mut HashMap<Arc<str>, usize>,
) -> Result<Element, FrontendError> {
    let mut parser = SpiceElementParser::new(element);

    // Parse name and nodes (prefix-preserving, see `process_vcvs`).
    let name = parser.parse_name("VCCS")?;
    let pos_node = parser.parse_node("VCCS", name, "positive")?;
    let neg_node = parser.parse_node("VCCS", name, "negative")?;
    let ctrl_pos_node = parser.parse_node("VCCS", name, "controlling positive")?;
    let ctrl_neg_node = parser.parse_node("VCCS", name, "controlling negative")?;
    let transconductance = parser.parse_value("VCCS", name, "transconductance")?;

    // Use VariableBuilder for clean variable creation
    let mut builder = VariableBuilder::with_index(variables.len());
    let (pos_var, neg_var, ctrl_pos_var, ctrl_neg_var) = builder.get_or_create_quad(
        [pos_node, neg_node, ctrl_pos_node, ctrl_neg_node],
        Unit::Volt,
        var_map,
        variables,
    );

    // Create VCCS bundle
    let vccs = VCCSBundle::new(
        Arc::from(name),
        pos_var,
        neg_var,
        ctrl_pos_var,
        ctrl_neg_var,
        Some(VCCSOptions { transconductance }),
    );

    Ok(Element::VCCS(vccs))
}

/// Processes a CCCS (F) source from SPICE format
/// Syntax: F{name} {pos} {neg} {`ctrl_branch`} {gain}
pub fn process_cccs(
    element: Pair<Rule>,
    variables: &mut Vec<crate::models::Variable>,
    var_map: &mut HashMap<Arc<str>, usize>,
) -> Result<Element, FrontendError> {
    let mut parser = SpiceElementParser::new(element);

    // Parse name and nodes (prefix-preserving, see `process_vcvs`).
    let name = parser.parse_name("CCCS")?;
    let pos_node = parser.parse_node("CCCS", name, "positive")?;
    let neg_node = parser.parse_node("CCCS", name, "negative")?;
    let ctrl_branch = parser.parse_node("CCCS", name, "controlling branch")?;
    let gain = parser.parse_value("CCCS", name, "gain")?;

    // Use VariableBuilder for clean variable creation
    let mut builder = VariableBuilder::with_index(variables.len());
    let (pos_var, neg_var, ctrl_branch_var) = builder.get_or_create_controlled_source(
        pos_node,
        neg_node,
        ctrl_branch,
        var_map,
        variables,
    );

    // Create CCCS bundle
    let cccs = CCCSBundle::new(
        Arc::from(name),
        pos_var,
        neg_var,
        Some(ctrl_branch_var),
        Some(CCCSOptions { gain }),
    );

    Ok(Element::CCCS(cccs))
}

/// Processes a CCVS (H) source from SPICE format
/// Syntax: H{name} {pos} {neg} {`ctrl_branch`} {gain}
pub fn process_ccvs(
    element: Pair<Rule>,
    variables: &mut Vec<crate::models::Variable>,
    var_map: &mut HashMap<Arc<str>, usize>,
) -> Result<Element, FrontendError> {
    let mut parser = SpiceElementParser::new(element);

    // Parse name and nodes (prefix-preserving, see `process_vcvs`).
    let name = parser.parse_name("CCVS")?;
    let pos_node = parser.parse_node("CCVS", name, "positive")?;
    let neg_node = parser.parse_node("CCVS", name, "negative")?;
    let ctrl_branch = parser.parse_node("CCVS", name, "controlling branch")?;
    let gain = parser.parse_value("CCVS", name, "gain")?;

    // Use VariableBuilder for clean variable creation
    let mut builder = VariableBuilder::with_index(variables.len());
    let branch_var = builder.create_branch(name, Unit::Ampere, var_map, variables);
    let (pos_var, neg_var, ctrl_branch_var) = builder.get_or_create_controlled_source(
        pos_node,
        neg_node,
        ctrl_branch,
        var_map,
        variables,
    );

    // Create CCVS bundle
    let ccvs = CCVSBundle::new(
        Arc::from(name),
        branch_var,
        pos_var,
        neg_var,
        Some(ctrl_branch_var),
        Some(CCVSOptions { gain }),
    );

    Ok(Element::CCVS(ccvs))
}
