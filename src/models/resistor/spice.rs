use std::sync::Arc;

use crate::frontends::FrontendError;
use crate::frontends::get_variable;
use crate::frontends::spice::ProcessSpiceElement;
use crate::frontends::spice::Rule;
use crate::models::Variable;
use crate::models::{Element, ResistorBundle, Unit};

fn apply_resistor_param(
    p: pest::iterators::Pair<Rule>,
    thermal_node: &mut Option<String>,
    tc1: &mut crate::spot::Numeric,
    tc2: &mut crate::spot::Numeric,
) {
    if p.as_rule() != Rule::PARAM_ASSIGNMENT {
        return;
    }
    let mut kv = p.into_inner();
    let k = kv
        .next()
        .map(|x| x.as_str().to_ascii_lowercase())
        .unwrap_or_default();
    let v = kv.next().map(|x| x.as_str()).unwrap_or("0");
    match k.as_str() {
        "tnode" => *thermal_node = Some(v.to_string()),
        "tc1" => *tc1 = crate::models::spice_utils::parse_spice_value(v).unwrap_or(0.0),
        "tc2" => *tc2 = crate::models::spice_utils::parse_spice_value(v).unwrap_or(0.0),
        _ => {}
    }
}
impl ProcessSpiceElement for ResistorBundle {
    fn process(
        element: pest::iterators::Pair<Rule>,
        variables: &mut Vec<Variable>,
        var_map: &mut std::collections::HashMap<std::sync::Arc<str>, usize>,
    ) -> Result<Element, FrontendError> {
        let ele = element.as_str();
        let offset = element.as_span().start();
        let mut inner = element.into_inner();
        let name_pair = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("resistor: missing name".into()))?;
        let name_end = name_pair.as_span().end() - offset;
        let name = &ele[0..name_end];
        let node0 = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("resistor: missing node0".into()))?
            .as_str();
        let node1 = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("resistor: missing node1".into()))?
            .as_str();
        let value_pair = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("resistor: missing value".into()))?;
        let value = crate::models::spice_utils::parse_spice_value(value_pair.as_str())
            .ok_or_else(|| FrontendError::ParseError(format!("resistor {name}: invalid value")))?;

        // Optional: thermal node + tc1/tc2 params
        let mut thermal_node: Option<String> = None;
        let mut tc1 = 0.0;
        let mut tc2 = 0.0;
        inner.for_each(|p| apply_resistor_param(p, &mut thermal_node, &mut tc1, &mut tc2));

        // Domain inference for plain 2-terminal resistor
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
                "resistor {name}: mixed electrical/thermal nodes"
            )));
        }
        let is_thermal_domain = n0_is_kelvin || n1_is_kelvin;
        if is_thermal_domain {
            let res = crate::models::ThermalResistorBundle::new(
                Arc::from(name),
                crate::frontends::get_variable_checked(node0, Unit::Kelvin, variables, var_map)?,
                crate::frontends::get_variable_checked(node1, Unit::Kelvin, variables, var_map)?,
                value,
            );
            return Ok(Element::ThermalResistor(res));
        }

        if let Some(tnode) = thermal_node {
            let res = Self::new_thermal(
                Arc::from(name),
                get_variable(node0, Unit::Volt, variables, var_map),
                get_variable(node1, Unit::Volt, variables, var_map),
                value,
                crate::frontends::get_variable_checked(&tnode, Unit::Kelvin, variables, var_map)?,
                tc1,
                tc2,
            );
            return Ok(Element::Resistor(res));
        }

        let res = Self::new(
            Arc::from(name),
            get_variable(node0, Unit::Volt, variables, var_map),
            get_variable(node1, Unit::Volt, variables, var_map),
            value,
        );
        Ok(Element::Resistor(res))
    }
}
