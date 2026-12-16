use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::frontends::{get_variable, serde::ProcessSerdeElement};
use crate::models::Variable;
use crate::models::{Element, Mos0Bundle, Unit};

#[derive(Debug, Deserialize, Serialize)]
pub struct SerdeMos0 {
    pub name: String,
    pub gate: String,
    pub drain: String,
    pub source: String,
}

impl ProcessSerdeElement for SerdeMos0 {
    fn process(
        &self,
        variables: &mut Vec<Variable>,
        var_map: &mut std::collections::HashMap<std::sync::Arc<str>, usize>,
    ) -> Element {
        let name = self.name.as_str();
        let ele = Mos0Bundle::new(
            Arc::from(name),
            get_variable(&self.gate, Unit::Volt, variables, var_map),
            get_variable(&self.drain, Unit::Volt, variables, var_map),
            get_variable(&self.source, Unit::Volt, variables, var_map),
            None,
            None,
        );
        Element::Mos0(ele)
    }
}
