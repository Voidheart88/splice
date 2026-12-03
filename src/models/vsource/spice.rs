use std::sync::Arc;

use crate::frontends::FrontendError;
use crate::frontends::get_variable;
use crate::frontends::spice::ProcessSpiceElement;
use crate::frontends::spice_parser_helpers::SpiceElementParser;
use crate::models::{Element, Unit, VSourceBundle};

impl ProcessSpiceElement for VSourceBundle {
    fn process(
        element: pest::iterators::Pair<crate::frontends::spice::Rule>,
        variables: &mut Vec<crate::models::Variable>,
        elements: &mut Vec<crate::models::Element>,
        var_map: &mut std::collections::HashMap<std::sync::Arc<str>, usize>,
    ) -> Result<(), FrontendError> {
        // Use the helper parser for common parsing logic
        let mut parser = SpiceElementParser::new(element);

        // Parse using the abstracted helper methods
        let name = parser.parse_name("voltage source")?;
        let node0 = parser.parse_node("voltage source", name, "node0")?;
        let node1 = parser.parse_node("voltage source", name, "node1")?;
        let value = parser.parse_value("voltage source", name, "value")?;

        // Parse optional AC value using the helper's optional value parser
        // SPICE format: Vxxx node+ node- value [AC ac_value]
        // The AC option is parsed as a compound token "AC <value>"
        let ac_value = if parser.has_more() {
            parser.parse_optional_value_with_keyword().transpose()?
        } else {
            None
        };

        // Create branch variable
        let branch_var = get_variable(&format!("{name}#branch"), Unit::Ampere, variables, var_map)
            .ok_or_else(|| {
                FrontendError::ParseError(format!(
                    "Failed to create branch variable for voltage source: {name}"
                ))
            })?;

        let src = Self::new(
            Arc::from(name),
            branch_var,
            get_variable(node0, Unit::Volt, variables, var_map),
            get_variable(node1, Unit::Volt, variables, var_map),
            value,
            ac_value,
        );

        elements.push(Element::VSource(src));
        Ok(())
    }
}
