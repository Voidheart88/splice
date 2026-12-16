use std::sync::Arc;

use crate::frontends::FrontendError;
use crate::frontends::get_variable;
use crate::frontends::spice::ProcessSpiceElement;
use crate::frontends::spice::Rule;
use crate::frontends::spice_parser_helpers::SpiceElementParser;
use crate::models::Variable;
use crate::models::{DiodeBundle, Element, Unit};

impl ProcessSpiceElement for DiodeBundle {
    fn process(
        element: pest::iterators::Pair<Rule>,
        variables: &mut Vec<Variable>,
        var_map: &mut std::collections::HashMap<std::sync::Arc<str>, usize>,
    ) -> Result<Element, FrontendError> {
        let mut parser = SpiceElementParser::new(element);

        // Parse using the abstracted helper methods
        let name = parser.parse_name("diode")?;
        let node0 = parser.parse_node("diode", name, "node0")?;
        let node1 = parser.parse_node("diode", name, "node1")?;

        // The trailing token is the model name (ngspice diode syntax:
        // Dxxx n+ n- mname [area]). Model names conventionally start with
        // 'D' (DMOD, D1N4148, DZENER, ...), so every non-empty token is
        // accepted; unknown names simply keep the default parameters.
        let model_name = parser
            .peek_more()
            .map(|model_str| model_str.trim())
            .filter(|model_str| !model_str.is_empty())
            .map(Arc::from);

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
