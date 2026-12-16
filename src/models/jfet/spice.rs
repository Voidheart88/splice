//! SPICE frontend support for JFET models

use std::sync::Arc;

use super::{ChannelType, Jfet0Bundle, JfetOptions};
use crate::frontends::FrontendError;
use crate::frontends::get_variable;
use crate::frontends::spice::ProcessSpiceElement;
use crate::frontends::spice::Rule;
use crate::frontends::spice_parser_helpers::SpiceElementParser;
use crate::models::Variable;
use crate::models::{Element, Unit};

impl ProcessSpiceElement for Jfet0Bundle {
    fn process(
        element: pest::iterators::Pair<Rule>,
        variables: &mut Vec<Variable>,
        var_map: &mut std::collections::HashMap<std::sync::Arc<str>, usize>,
    ) -> Result<Element, FrontendError> {
        let mut parser = SpiceElementParser::new(element);

        // SPICE JFET: J<name> <drain> <gate> <source> [model]
        let name = parser.parse_name("jfet")?;
        let drain = parser.parse_node("jfet", name, "drain")?;
        let gate = parser.parse_node("jfet", name, "gate")?;
        let source = parser.parse_node("jfet", name, "source")?;

        // Extract model name from remaining token if present
        let model_name = parser.peek_more().and_then(|model_str| {
            let model_str = model_str.trim();
            if !model_str.is_empty() {
                Some(Arc::from(model_str))
            } else {
                None
            }
        });

        let jfet = Self::with_indices(
            Arc::from(name),
            get_variable(drain, Unit::Volt, variables, var_map),
            get_variable(gate, Unit::Volt, variables, var_map),
            get_variable(source, Unit::Volt, variables, var_map),
            ChannelType::NChannel,
            JfetOptions::default(),
            model_name,
        );

        Ok(Element::Jfet0(jfet))
    }
}
