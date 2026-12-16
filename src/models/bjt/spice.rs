use std::sync::Arc;

use crate::frontends::FrontendError;
use crate::frontends::get_variable;
use crate::frontends::spice::ProcessSpiceElement;
use crate::frontends::spice::Rule;
use crate::frontends::spice_parser_helpers::SpiceElementParser;
use crate::models::Variable;
use crate::models::{Bjt0Bundle, Element, Unit};

impl ProcessSpiceElement for Bjt0Bundle {
    fn process(
        element: pest::iterators::Pair<Rule>,
        variables: &mut Vec<Variable>,
        var_map: &mut std::collections::HashMap<std::sync::Arc<str>, usize>,
    ) -> Result<Element, FrontendError> {
        let mut parser = SpiceElementParser::new(element);

        // SPICE BJT: Q<name> <collector> <base> <emitter> [model]
        let name = parser.parse_name("bjt")?;
        let collector = parser.parse_node("bjt", name, "collector")?;
        let base = parser.parse_node("bjt", name, "base")?;
        let emitter = parser.parse_node("bjt", name, "emitter")?;

        // Extract model name from remaining token if present
        let model_name = parser.peek_more().and_then(|model_str| {
            let model_str = model_str.trim();
            if !model_str.is_empty() {
                Some(Arc::from(model_str))
            } else {
                None
            }
        });

        let bjt = Self::new(
            Arc::from(name),
            get_variable(base, Unit::Volt, variables, var_map),
            get_variable(collector, Unit::Volt, variables, var_map),
            get_variable(emitter, Unit::Volt, variables, var_map),
            None,
            model_name,
        );
        Ok(Element::Bjt0(bjt))
    }
}
