use std::sync::Arc;

use crate::frontends::get_variable;
use crate::frontends::spice::ProcessSpiceElement;
use crate::frontends::spice_parser_helpers::SpiceElementParser;
use crate::models::{DiodeBundle, Element, Unit};

impl ProcessSpiceElement for DiodeBundle {
    fn process(
        element: pest::iterators::Pair<crate::frontends::spice::Rule>,
        variables: &mut Vec<crate::models::Variable>,
        var_map: &mut std::collections::HashMap<std::sync::Arc<str>, usize>,
    ) -> Result<Element, crate::frontends::FrontendError> {
        let mut parser = SpiceElementParser::new(element);

        // Parse using the abstracted helper methods
        let name = parser.parse_name("diode")?;
        let node0 = parser.parse_node("diode", name, "node0")?;
        let node1 = parser.parse_node("diode", name, "node1")?;

        // Extract model name from remaining token if present
        let model_name = parser.peek_more().and_then(|model_str| {
            let model_str = model_str.trim();
            // If it looks like a model name (not starting with 'd' for inline params)
            if !model_str.is_empty() && !model_str.to_lowercase().starts_with('d') {
                Some(Arc::from(model_str))
            } else {
                None
            }
        });

        // Create the diode element
        let dio = Self::new(
            Arc::from(name),
            get_variable(node0, Unit::Volt, variables, var_map),
            get_variable(node1, Unit::Volt, variables, var_map),
            None,
            model_name,
        );
        Ok(Element::Diode(dio))
    }
}
