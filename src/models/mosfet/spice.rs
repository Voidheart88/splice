use std::sync::Arc;

use crate::frontends::FrontendError;
use crate::frontends::get_variable;
use crate::frontends::spice::ProcessSpiceElement;
use crate::frontends::spice::Rule;
use crate::frontends::spice_parser_helpers::SpiceElementParser;
use crate::models::Variable;
use crate::models::{Element, Mos0Bundle, Unit};
use crate::spot::Numeric;

/// Classifies a single trailing MOSFET token as bulk node or model name.
fn classify_single_token(token: &str) -> (Option<&str>, Option<&str>) {
    if token.parse::<Numeric>().is_ok() {
        (Some(token), None)
    } else {
        (None, Some(token))
    }
}

impl ProcessSpiceElement for Mos0Bundle {
    fn process(
        element: pest::iterators::Pair<Rule>,
        variables: &mut Vec<Variable>,
        var_map: &mut std::collections::HashMap<std::sync::Arc<str>, usize>,
    ) -> Result<Element, FrontendError> {
        // Use the helper parser for common parsing logic
        let mut parser = SpiceElementParser::new(element);

        // Parse using the abstracted helper methods
        let name = parser.parse_name("MOSFET")?;
        let drain_node = parser.parse_node("MOSFET", name, "drain node")?;
        let gate_node = parser.parse_node("MOSFET", name, "gate node")?;
        let source_node = parser.parse_node("MOSFET", name, "source node")?;

        // Remaining tokens: [bulk] [model]. With a single token, a numeric
        // value is the bulk node, otherwise it is the model name.
        let remaining = parser.parse_remaining_values();
        let (bulk_name, model_name) = match remaining.as_slice() {
            [] => (None, None),
            [last] => classify_single_token(last),
            [bulk, model, ..] => (Some(*bulk), Some(*model)),
        };
        let bulk_node = bulk_name.map(ToString::to_string);

        // Create the MOSFET element with 4 terminals
        let mut mosfet = Self::new(
            Arc::from(name),
            get_variable(gate_node, Unit::Volt, variables, var_map),
            get_variable(drain_node, Unit::Volt, variables, var_map),
            get_variable(source_node, Unit::Volt, variables, var_map),
            bulk_node
                .as_ref()
                .and_then(|s| get_variable(s, Unit::Volt, variables, var_map)),
            None,
        );
        mosfet.set_model_name(model_name.map(Arc::from));
        Ok(Element::Mos0(mosfet))
    }
}

#[cfg(test)]
mod tests;
