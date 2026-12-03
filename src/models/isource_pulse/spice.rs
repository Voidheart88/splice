// SPICE parsing for pulse current sources
// Syntax: Ixxx n+ n- PULSE(initial pulsed delay risetime falltime pulsewidth period)

use crate::frontends::get_variable;
use crate::frontends::spice::{ProcessSpiceElement, Rule};
use crate::frontends::spice_parser_helpers::SpiceElementParser;
use crate::models::{Element, ISourcePulseBundle, Unit};
use crate::{FrontendError, Variable};
use pest::iterators::Pair;
use std::sync::Arc;

impl ProcessSpiceElement for ISourcePulseBundle {
    fn process(
        element: Pair<Rule>,
        variables: &mut Vec<Variable>,
        elements: &mut Vec<crate::Element>,
        var_map: &mut std::collections::HashMap<Arc<str>, usize>,
    ) -> Result<(), FrontendError> {
        // Use the helper parser for common parsing logic
        let mut parser = SpiceElementParser::new(element);

        // Parse name and nodes
        let name = parser.parse_name("pulse current source")?;
        let node0_str = parser.parse_node("pulse current source", name, "node0")?;
        let node1_str = parser.parse_node("pulse current source", name, "node1")?;

        // Parse pulse parameters
        let initial_value = parser.parse_value("pulse current source", name, "initial_value")?;
        let pulsed_value = parser.parse_value("pulse current source", name, "pulsed_value")?;
        let delay_time = parser.parse_value("pulse current source", name, "delay_time")?;
        let rise_time = parser.parse_value("pulse current source", name, "rise_time")?;
        let fall_time = parser.parse_value("pulse current source", name, "fall_time")?;
        let pulse_width = parser.parse_value("pulse current source", name, "pulse_width")?;
        let period = parser.parse_value("pulse current source", name, "period")?;

        // Create node variables
        let node0 = get_variable(node0_str, Unit::Ampere, variables, var_map);
        let node1 = get_variable(node1_str, Unit::Ampere, variables, var_map);

        // Create the pulse current source
        let isource = Self::builder(Arc::from(name))
            .nodes(node0, node1)
            .initial_value(initial_value)
            .pulsed_value(pulsed_value)
            .delay_time(delay_time)
            .rise_time(rise_time)
            .fall_time(fall_time)
            .pulse_width(pulse_width)
            .period(period)
            .build();

        elements.push(Element::ISourcePulse(isource));
        Ok(())
    }
}
