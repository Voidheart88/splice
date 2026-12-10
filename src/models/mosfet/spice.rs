use std::sync::Arc;

use crate::frontends::get_variable;
use crate::frontends::spice::ProcessSpiceElement;
use crate::frontends::spice_parser_helpers::SpiceElementParser;
use crate::models::{Element, Mos0Bundle, Unit};

impl ProcessSpiceElement for Mos0Bundle {
    fn process(
        element: pest::iterators::Pair<crate::frontends::spice::Rule>,
        variables: &mut Vec<crate::models::Variable>,
        var_map: &mut std::collections::HashMap<std::sync::Arc<str>, usize>,
    ) -> Result<Element, crate::frontends::FrontendError> {
        // Use the helper parser for common parsing logic
        let mut parser = SpiceElementParser::new(element);

        // Parse using the abstracted helper methods
        let name = parser.parse_name("MOSFET")?;
        let drain_node = parser.parse_node("MOSFET", name, "drain node")?;
        let gate_node = parser.parse_node("MOSFET", name, "gate node")?;
        let source_node = parser.parse_node("MOSFET", name, "source node")?;
        // Bulk node is optional (4th terminal)
        let bulk_node = parser.peek_more().and_then(|s| {
            let s = s.trim();
            if !s.is_empty() && !s.starts_with('.') {
                Some(s.to_string())
            } else {
                None
            }
        });

        // Create the MOSFET element with 4 terminals
        let mosfet = Self::new(
            Arc::from(name),
            get_variable(gate_node, Unit::Volt, variables, var_map),
            get_variable(drain_node, Unit::Volt, variables, var_map),
            get_variable(source_node, Unit::Volt, variables, var_map),
            bulk_node
                .as_ref()
                .map(|s| get_variable(s, Unit::Volt, variables, var_map))
                .flatten(),
            None,
        );
        Ok(Element::Mos0(mosfet))
    }
}
