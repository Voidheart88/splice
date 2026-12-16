use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::frontends::{get_variable, serde::ProcessSerdeElement};
use crate::models::Variable;
use crate::models::{Element, ISourceBundle, Unit};
use crate::spot::*;

#[derive(Debug, Deserialize, Serialize)]
pub struct SerdeISource {
    pub name: String,
    pub node0: String,
    pub node1: String,
    pub value: Numeric,
}

impl ProcessSerdeElement for SerdeISource {
    fn process(
        &self,
        variables: &mut Vec<Variable>,
        var_map: &mut std::collections::HashMap<std::sync::Arc<str>, usize>,
    ) -> Element {
        let name = self.name.as_str();
        let ele = ISourceBundle::new(
            Arc::from(name),
            get_variable(&self.node0, Unit::Volt, variables, var_map),
            get_variable(&self.node1, Unit::Volt, variables, var_map),
            self.value,
        );
        Element::ISource(ele)
    }
}
