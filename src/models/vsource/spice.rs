use std::sync::Arc;

use crate::frontends::FrontendError;
use crate::frontends::get_variable;
use crate::frontends::spice::ProcessSpiceElement;
use crate::frontends::spice::Rule;
use crate::frontends::spice_parser_helpers::SpiceElementParser;
use crate::models::Variable;
use crate::models::{Element, Unit, VSourceBundle};

impl ProcessSpiceElement for VSourceBundle {
    fn process(
        element: pest::iterators::Pair<Rule>,
        variables: &mut Vec<Variable>,
        var_map: &mut std::collections::HashMap<std::sync::Arc<str>, usize>,
    ) -> Result<Element, FrontendError> {
        // Use the helper parser for common parsing logic
        let mut parser = SpiceElementParser::new(element);

        // Parse using the abstracted helper methods
        let name = parser.parse_name("voltage source")?;
        let node0 = parser.parse_node("voltage source", name, "node0")?;
        let node1 = parser.parse_node("voltage source", name, "node1")?;

        // SPICE forms: Vxxx n+ n- [DC] value [AC magnitude]
        // and the pure AC source: Vxxx n+ n- AC magnitude (DC value 0).
        let (value, ac_value) = if parser
            .peek_more()
            .is_some_and(|token| token.to_ascii_lowercase().starts_with("ac"))
        {
            // Pure AC source: the DC value defaults to zero.
            let magnitude = parser
                .parse_optional_value_with_keyword()
                .transpose()?
                .unwrap_or(0.0);
            (0.0, Some(magnitude))
        } else {
            let value = parser.parse_value("voltage source", name, "value")?;
            // SPICE format: Vxxx node+ node- value [AC ac_value]
            // The AC option is parsed as a compound token "AC <value>"
            let ac_value = if parser.has_more() {
                parser.parse_optional_value_with_keyword().transpose()?
            } else {
                None
            };
            (value, ac_value)
        };

        // Create branch variable
        let error_msg = format!("Failed to create branch variable for voltage source: {name}");
        let branch_var = get_variable(&format!("{name}#branch"), Unit::Ampere, variables, var_map)
            .ok_or(FrontendError::ParseError(error_msg))?;

        let src = Self::new(
            Arc::from(name),
            branch_var,
            get_variable(node0, Unit::Volt, variables, var_map),
            get_variable(node1, Unit::Volt, variables, var_map),
            value,
            ac_value,
        );

        Ok(Element::VSource(src))
    }
}
