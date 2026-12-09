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

        // Extract model name from the element line (e.g., "D1 0 1 D1N4148")
        // The model name is the last token if it doesn't start with a digit that's a node
        let full_line = format!("{} {} {}", name, node0, node1);
        let parts: Vec<&str> = full_line.split_whitespace().collect();
        let model_name = if parts.len() > 3 {
            // Check if the last token looks like a model name (starts with letter, not a node number)
            let last = parts[parts.len() - 1];
            if last.chars().next().is_some_and(|c| c.is_alphabetic()) {
                Some(Arc::from(last))
            } else {
                None
            }
        } else {
            None
        };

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
