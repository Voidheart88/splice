//! SPICE frontend support for switch models

use std::sync::Arc;

use crate::frontends::get_variable;
use crate::frontends::spice::ProcessSpiceElement;
use crate::frontends::spice_parser_helpers::SpiceElementParser;
use crate::models::{Element, Unit};
use super::{CswBundle, SwBundle, SwitchOptions};

impl ProcessSpiceElement for SwBundle {
    fn process(
        element: pest::iterators::Pair<crate::frontends::spice::Rule>,
        variables: &mut Vec<crate::models::Variable>,
        var_map: &mut std::collections::HashMap<std::sync::Arc<str>, usize>,
    ) -> Result<Element, crate::frontends::FrontendError> {
        let mut parser = SpiceElementParser::new(element);

        // SPICE voltage-controlled switch: S<name> <node1> <node2> <ctrl+> <ctrl-> [model]
        let name = parser.parse_name("switch")?;
        let node1 = parser.parse_node("switch", name, "node1")?;
        let node2 = parser.parse_node("switch", name, "node2")?;
        let ctrl_p = parser.parse_node("switch", name, "control+")?;
        let ctrl_n = parser.parse_node("switch", name, "control-")?;

        // Extract model name from remaining token if present
        let model_name = parser.peek_more().and_then(|model_str| {
            let model_str = model_str.trim();
            if !model_str.is_empty() {
                Some(Arc::from(model_str))
            } else {
                None
            }
        });

        let sw = Self::with_indices(
            Arc::from(name),
            get_variable(node1, Unit::Volt, variables, var_map),
            get_variable(node2, Unit::Volt, variables, var_map),
            get_variable(ctrl_p, Unit::Volt, variables, var_map),
            get_variable(ctrl_n, Unit::Volt, variables, var_map),
            model_name,
            SwitchOptions::default(),
        );

        Ok(Element::Sw(sw))
    }
}

impl ProcessSpiceElement for CswBundle {
    fn process(
        element: pest::iterators::Pair<crate::frontends::spice::Rule>,
        variables: &mut Vec<crate::models::Variable>,
        var_map: &mut std::collections::HashMap<std::sync::Arc<str>, usize>,
    ) -> Result<Element, crate::frontends::FrontendError> {
        let mut parser = SpiceElementParser::new(element);

        // SPICE current-controlled switch: W<name> <node1> <node2> <Vname> [model]
        let name = parser.parse_name("cswitch")?;
        let node1 = parser.parse_node("cswitch", name, "node1")?;
        let node2 = parser.parse_node("cswitch", name, "node2")?;
        
        // Control voltage source name (must start with V)
        let vname_pair = parser.peek_more().ok_or_else(|| {
            crate::frontends::FrontendError::ParseError(
                "Current-controlled switch requires controlling voltage source name".into()
            )
        })?;
        let vname = vname_pair.trim();
        if !vname.starts_with('V') && !vname.starts_with('v') {
            return Err(crate::frontends::FrontendError::ParseError(
                "Controlling source for CSW must be a voltage source (Vname)".into()
            ));
        }
        let control_vsource = Some(Arc::from(vname));

        // Extract model name from remaining token if present
        let model_name = parser.peek_more().and_then(|model_str| {
            let model_str = model_str.trim();
            if !model_str.is_empty() {
                Some(Arc::from(model_str))
            } else {
                None
            }
        });

        let csw = Self::with_indices(
            Arc::from(name),
            get_variable(node1, Unit::Volt, variables, var_map),
            get_variable(node2, Unit::Volt, variables, var_map),
            control_vsource,
            model_name,
            SwitchOptions::default(),
        );

        Ok(Element::Csw(csw))
    }
}
