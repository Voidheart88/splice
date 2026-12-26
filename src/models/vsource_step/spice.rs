/// The Step Source as Spice file:
/// `<Name> <Node0> <Node1> step <initial_value> <final_value> <step_time>`
use std::sync::Arc;

use crate::frontends::FrontendError;
use crate::frontends::get_variable;
use crate::frontends::spice::ProcessSpiceElement;
use crate::frontends::spice::Rule;
use crate::models::spice_utils::parse_spice_value;
use crate::models::vsource_step::VSourceStepBundle;
use crate::models::{Element, Unit, Variable};
use crate::spot::Numeric;

/// Parses one step-source value with SI suffix support (e.g. a `1u` step time).
fn parse_step_value(raw: &str, name: &str, field: &str) -> Result<Numeric, FrontendError> {
    parse_spice_value(raw).ok_or_else(|| {
        FrontendError::ParseError(format!(
            "Invalid {field} in step voltage source '{name}': must be a number"
        ))
    })
}

impl ProcessSpiceElement for VSourceStepBundle {
    fn process(
        element: pest::iterators::Pair<Rule>,
        variables: &mut Vec<Variable>,
        var_map: &mut std::collections::HashMap<std::sync::Arc<str>, usize>,
    ) -> Result<Element, FrontendError> {
        let ele = element.as_str();
        let offset = element.as_span().start();
        let mut inner = element.into_inner();

        let name = inner
            .next()
            .ok_or_else(|| {
                FrontendError::ParseError(format!("Missing name in step voltage source: {ele}"))
            })?
            .as_str();

        let node0 = inner
            .next()
            .ok_or_else(|| {
                FrontendError::ParseError(format!("Missing node0 in step voltage source: {name}"))
            })?
            .as_span();
        let node0_str = &ele[node0.start() - offset..node0.end() - offset];

        let node1 = inner
            .next()
            .ok_or_else(|| {
                FrontendError::ParseError(format!("Missing node1 in step voltage source: {name}"))
            })?
            .as_span();
        let node1_str = &ele[node1.start() - offset..node1.end() - offset];

        // Parse the 3 values (initial_value, final_value, step_time)
        let values: Vec<_> = inner.map(|pair| pair.as_str()).collect();

        // Ensure we have exactly 3 values
        if values.len() < 3 {
            return Err(FrontendError::ParseError(format!(
                "Insufficient values for step voltage source '{name}': expected 3 values (initial_value, final_value, step_time)"
            )));
        }

        // SI suffixes are valid on every field (e.g. a step time of `1u`)
        let initial_value = parse_step_value(values[0], name, "initial value")?;

        let final_value = parse_step_value(values[1], name, "final value")?;

        let step_time = parse_step_value(values[2], name, "step time")?;

        let branch = Variable::new(
            Arc::from(format!("branch_{name}")),
            Unit::Ampere,
            variables.len(),
        );
        variables.push(branch.clone());

        let node0_var = get_variable(node0_str, Unit::Volt, variables, var_map);
        let node1_var = get_variable(node1_str, Unit::Volt, variables, var_map);

        let vsource_step = Self::builder(Arc::from(name), branch)
            .nodes(node0_var, node1_var)
            .initial_value(initial_value)
            .final_value(final_value)
            .step_time(step_time)
            .build();

        Ok(Element::VSourceStep(vsource_step))
    }
}
