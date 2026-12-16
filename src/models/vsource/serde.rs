use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::frontends::{get_variable, serde::ProcessSerdeElement};
use crate::models::Variable;
use crate::models::{Element, Unit, VSourceBundle};
use crate::spot::Numeric;

#[derive(Debug, Deserialize, Serialize)]
pub struct SerdeVSource {
    pub name: String,
    pub node0: String,
    pub node1: String,
    pub value: Numeric,
    pub ac_value: Option<Numeric>,
}

impl ProcessSerdeElement for SerdeVSource {
    fn process(
        &self,
        variables: &mut Vec<Variable>,
        var_map: &mut std::collections::HashMap<std::sync::Arc<str>, usize>,
    ) -> Element {
        let name = self.name.as_str();
        // The process trait is infallible, so a failed branch-variable
        // lookup (only possible for a corrupted variable map) panics with
        // a clear message instead of an opaque unwrap.
        let branch = get_variable(&format!("{name}#branch"), Unit::Ampere, variables, var_map)
            .unwrap_or_else(|| panic!("failed to create branch variable for {name}"));
        let ele = VSourceBundle::new(
            Arc::from(name),
            branch,
            get_variable(&self.node0, Unit::Volt, variables, var_map),
            get_variable(&self.node1, Unit::Volt, variables, var_map),
            self.value,
            self.ac_value,
        );
        Element::VSource(ele)
    }
}
