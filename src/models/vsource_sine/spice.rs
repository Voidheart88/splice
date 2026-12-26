/// The Sine Source as Spice file:
/// `<Name> <Node0> <Node1> sin[e] <dc_offset> <amplitude> <frequency> <phase>`
use std::sync::Arc;

use crate::frontends::FrontendError;
use crate::frontends::get_variable;
use crate::frontends::spice::ProcessSpiceElement;
use crate::frontends::spice::Rule;
use crate::models::spice_utils::parse_spice_value;
use crate::models::{Element, Unit, VSourceSinBundle, Variable};
use crate::spot::Numeric;

impl ProcessSpiceElement for VSourceSinBundle {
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
                FrontendError::ParseError(format!("Missing name in sine voltage source: {ele}"))
            })?
            .as_str();

        let node0 = inner
            .next()
            .ok_or_else(|| {
                FrontendError::ParseError(format!("Missing node0 in sine voltage source: {name}"))
            })?
            .as_span();
        let node0_str = &ele[node0.start() - offset..node0.end() - offset];

        let node1 = inner
            .next()
            .ok_or_else(|| {
                FrontendError::ParseError(format!("Missing node1 in sine voltage source: {name}"))
            })?
            .as_span();
        let node1_str = &ele[node1.start() - offset..node1.end() - offset];

        // Parse the 3 or 4 values (offset, amplitude, frequency, phase).
        // SI suffixes allowed (`SIN 0 3 100k`) - the SI-aware parser is the
        // one every other waveform source uses.
        let values: Vec<_> = inner.map(|pair| pair.as_str()).collect();

        // Ensure we have at least 3 values
        if values.len() < 3 {
            return Err(FrontendError::ParseError(format!(
                "Insufficient values for sine voltage source '{name}': expected at least 3 values (offset, amplitude, frequency)"
            )));
        }

        let dc_offset = sine_value(values[0], "DC offset", name)?;
        let amplitude = sine_value(values[1], "amplitude", name)?;
        let frequency = sine_value(values[2], "frequency", name)?;

        // Optional phase value
        let phase = match values.get(3) {
            Some(phase_str) => sine_value(phase_str, "phase", name)?,
            None => 0.0, // Default value when not specified
        };

        let branch = Variable::new(
            Arc::from(format!("branch_{name}")),
            Unit::Ampere,
            variables.len(),
        );
        variables.push(branch.clone());

        let node0_var = get_variable(node0_str, Unit::Volt, variables, var_map);
        let node1_var = get_variable(node1_str, Unit::Volt, variables, var_map);

        let vsource_sin = Self::builder(Arc::from(name), branch)
            .nodes(node0_var, node1_var)
            .dc_offset(dc_offset)
            .amplitude(amplitude)
            .frequency(frequency)
            .phase(phase)
            .build();

        Ok(Element::VSourceSin(vsource_sin))
    }
}

/// Parse one sine-source parameter with the SI-aware value parser
/// (`100k`, `1e3` and `0.001` all read).
fn sine_value(token: &str, what: &str, name: &str) -> Result<Numeric, FrontendError> {
    parse_spice_value(token).ok_or_else(|| {
        FrontendError::ParseError(format!(
            "Invalid {what} in sine voltage source '{name}': must be a number"
        ))
    })
}
