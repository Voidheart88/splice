use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::models::vsource_step::VSourceStepBundle;
use crate::models::{Element, Unit, Variable};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SerdeVSourceStep {
    pub name: String,
    pub node0: Option<String>,
    pub node1: Option<String>,
    pub initial_value: Numeric,
    pub final_value: Numeric,
    pub step_time: Numeric,
    pub ac_value: Option<Numeric>,
}

impl From<SerdeVSourceStep> for Element {
    fn from(value: SerdeVSourceStep) -> Self {
        let branch = Variable::new(
            Arc::from(format!("branch_{}", value.name)),
            Unit::Ampere,
            0, // Will be updated during processing
        );

        let node0 = value
            .node0
            .map(|n| Variable::new(Arc::from(n), Unit::Volt, 0));
        let node1 = value
            .node1
            .map(|n| Variable::new(Arc::from(n), Unit::Volt, 0));

        Self::VSourceStep(
            VSourceStepBundle::builder(Arc::from(value.name), branch)
                .nodes(node0, node1)
                .initial_value(value.initial_value)
                .final_value(value.final_value)
                .step_time(value.step_time)
                .ac_value(value.ac_value)
                .build(),
        )
    }
}

impl From<VSourceStepBundle> for SerdeVSourceStep {
    fn from(value: VSourceStepBundle) -> Self {
        Self {
            name: value.name().to_string(),
            node0: value.node0.map(|v| v.name().to_string()),
            node1: value.node1.map(|v| v.name().to_string()),
            initial_value: value.initial_value,
            final_value: value.final_value,
            step_time: value.step_time,
            ac_value: None, // AC value not stored in bundle
        }
    }
}

use crate::frontends::get_variable;
use crate::frontends::serde::ProcessSerdeElement;
use crate::spot::Numeric;
use std::collections::HashMap;

impl ProcessSerdeElement for SerdeVSourceStep {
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

        let node0 = get_variable(
            self.node0.as_deref().unwrap_or(""),
            Unit::Volt,
            variables,
            var_map,
        );
        let node1 = get_variable(
            self.node1.as_deref().unwrap_or(""),
            Unit::Volt,
            variables,
            var_map,
        );

        let vsource_step = VSourceStepBundle::builder(Arc::from(self.name.as_str()), branch)
            .nodes(node0, node1)
            .initial_value(self.initial_value)
            .final_value(self.final_value)
            .step_time(self.step_time)
            .ac_value(self.ac_value)
            .build();

        elements.push(Element::VSourceStep(vsource_step));
    }
}
