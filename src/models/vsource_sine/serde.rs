use crate::frontends::{get_variable, serde::ProcessSerdeElement};
use crate::models::{Element, Unit, VSourceSinBundle, Variable};
use crate::spot::Numeric;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Deserialize, Serialize)]
pub struct SerdeVSourceSin {
    /// Name of the sinusoidal voltage source.
    pub name: String,
    /// Node 0 of the sinusoidal voltage source.
    pub node0: String,
    /// Node 1 of the sinusoidal voltage source.
    pub node1: String,
    /// DC offset of the sinusoidal voltage source.
    #[serde(rename = "dc-offset")]
    pub dc_offset: Numeric,
    /// Amplitude of the sinusoidal voltage source.
    pub amplitude: Numeric,
    /// Frequency of the sinusoidal voltage source.
    pub frequency: Numeric,
    /// Phase of the sinusoidal voltage source.
    pub phase: Numeric,
    /// AC value of the sinusoidal voltage source.
    #[serde(rename = "ac-value")]
    pub ac_value: Option<Numeric>,
}

impl ProcessSerdeElement for SerdeVSourceSin {
    fn process(
        &self,
        variables: &mut Vec<Variable>,
        elements: &mut Vec<Element>,
        var_map: &mut HashMap<Arc<str>, usize>,
    ) {
        let branch = Variable::new(
            Arc::from(format!("branch_{}", self.name)),
            Unit::Ampere,
            variables.len(),
        );
        variables.push(branch.clone());

        let node0 = get_variable(self.node0.as_str(), Unit::Volt, variables, var_map);
        let node1 = get_variable(self.node1.as_str(), Unit::Volt, variables, var_map);

        let vsource_sin = VSourceSinBundle::builder(Arc::from(self.name.as_str()), branch)
            .nodes(node0, node1)
            .dc_offset(self.dc_offset)
            .amplitude(self.amplitude)
            .frequency(self.frequency)
            .phase(self.phase)
            .ac_value(self.ac_value)
            .build();

        elements.push(Element::VSourceSin(vsource_sin));
    }
}
