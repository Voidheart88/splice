use crate::frontends::get_variable;
use crate::frontends::spice::ProcessSpiceElement;
use crate::frontends::spice_parser_helpers::SpiceElementParser;
use crate::models::{Element, ISourceBundle, Unit};

use crate::frontends::FrontendError;
use crate::frontends::spice::Rule;
use crate::models::Variable;
use std::sync::Arc;

impl ProcessSpiceElement for ISourceBundle {
    fn process(
        element: pest::iterators::Pair<Rule>,
        variables: &mut Vec<Variable>,
        var_map: &mut std::collections::HashMap<std::sync::Arc<str>, usize>,
    ) -> Result<Element, FrontendError> {
        // Use the helper parser for common parsing logic
        let mut parser = SpiceElementParser::new(element);

        // Parse using the abstracted helper methods
        let name = parser.parse_name("current source")?;
        let node0 = parser.parse_node("current source", name, "node0")?;
        let node1 = parser.parse_node("current source", name, "node1")?;
        let value = parser.parse_value("current source", name, "value")?;

        // Create the current source element
        let src = Self::new(
            Arc::from(name),
            get_variable(node0, Unit::Volt, variables, var_map),
            get_variable(node1, Unit::Volt, variables, var_map),
            value,
        );

        Ok(Element::ISource(src))
    }
}
