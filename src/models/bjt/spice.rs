use std::sync::Arc;

use crate::frontends::get_variable;
use crate::frontends::spice::ProcessSpiceElement;
use crate::frontends::spice_parser_helpers::SpiceElementParser;
use crate::models::{Bjt0Bundle, Element, Unit};

impl ProcessSpiceElement for Bjt0Bundle {
    fn process(
        element: pest::iterators::Pair<crate::frontends::spice::Rule>,
        variables: &mut Vec<crate::models::Variable>,
        elements: &mut Vec<crate::models::Element>,
        var_map: &mut std::collections::HashMap<std::sync::Arc<str>, usize>,
    ) -> Result<(), crate::frontends::FrontendError> {
        let mut parser = SpiceElementParser::new(element);

        // SPICE BJT: Q<name> <collector> <base> <emitter> [model]
        let name = parser.parse_name("bjt")?;
        let collector = parser.parse_node("bjt", name, "collector")?;
        let base = parser.parse_node("bjt", name, "base")?;
        let emitter = parser.parse_node("bjt", name, "emitter")?;
        // Optional model name is ignored for now (BJT0 default options).
        let _model = if parser.has_more() {
            Some(parser.parse_node("bjt", name, "model")?)
        } else {
            None
        };

        let bjt = Self::new(
            Arc::from(name),
            get_variable(base, Unit::Volt, variables, var_map),
            get_variable(collector, Unit::Volt, variables, var_map),
            get_variable(emitter, Unit::Volt, variables, var_map),
            None,
        );
        elements.push(Element::Bjt0(bjt));
        Ok(())
    }
}
