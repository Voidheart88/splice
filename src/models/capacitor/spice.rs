use crate::frontends::get_variable;
use crate::frontends::spice::ProcessSpiceElement;
use crate::frontends::spice_parser_helpers::SpiceElementParser;
use crate::models::{CapacitorBundle, Element, Unit};

use crate::frontends::FrontendError;
use crate::frontends::spice::Rule;
use crate::models::Variable;
use std::sync::Arc;

impl ProcessSpiceElement for CapacitorBundle {
    fn process(
        element: pest::iterators::Pair<Rule>,
        variables: &mut Vec<Variable>,
        var_map: &mut std::collections::HashMap<std::sync::Arc<str>, usize>,
    ) -> Result<Element, FrontendError> {
        // Use the helper parser for common parsing logic
        let mut parser = SpiceElementParser::new(element);

        // Parse using the abstracted helper methods
        let name = parser.parse_name("capacitor")?;
        let node0 = parser.parse_node("capacitor", name, "node0")?;
        let node1 = parser.parse_node("capacitor", name, "node1")?;
        let value = parser.parse_value("capacitor", name, "value")?;

        let n0_is_kelvin = var_map
            .get(node0)
            .and_then(|&i| variables.get(i))
            .is_some_and(|v| v.unit() == Unit::Kelvin);
        let n1_is_kelvin = var_map
            .get(node1)
            .and_then(|&i| variables.get(i))
            .is_some_and(|v| v.unit() == Unit::Kelvin);
        let n0_is_volt = var_map
            .get(node0)
            .and_then(|&i| variables.get(i))
            .is_some_and(|v| v.unit() == Unit::Volt);
        let n1_is_volt = var_map
            .get(node1)
            .and_then(|&i| variables.get(i))
            .is_some_and(|v| v.unit() == Unit::Volt);
        if (n0_is_kelvin && n1_is_volt) || (n0_is_volt && n1_is_kelvin) {
            return Err(FrontendError::ParseError(format!(
                "capacitor {name}: mixed electrical/thermal nodes"
            )));
        }
        let is_thermal = n0_is_kelvin || n1_is_kelvin;
        if is_thermal {
            let cap = crate::models::ThermalCapacitorBundle::new(
                Arc::from(name),
                crate::frontends::get_variable_checked(node0, Unit::Kelvin, variables, var_map)?,
                crate::frontends::get_variable_checked(node1, Unit::Kelvin, variables, var_map)?,
                value,
            );
            return Ok(Element::ThermalCapacitor(cap));
        }

        // Create the capacitor element
        let cap = Self::new(
            Arc::from(name),
            get_variable(node0, Unit::Volt, variables, var_map),
            get_variable(node1, Unit::Volt, variables, var_map),
            value,
        );
        Ok(Element::Capacitor(cap))
    }
}
