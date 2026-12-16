/// The Diode - yaml parsing module
use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::frontends::{get_variable, serde::ProcessSerdeElement};
use crate::models::Variable;
use crate::models::{DiodeBundle, Element, Unit};

#[derive(Debug, Deserialize, Serialize)]
pub struct SerdeDiode {
    pub name: String,
    pub anode: String,
    pub cathode: String,
}

impl ProcessSerdeElement for SerdeDiode {
    fn process(
        &self,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<std::sync::Arc<str>, usize>,
    ) -> Element {
        let res = DiodeBundle::new(
            Arc::from(self.name.as_str()),
            get_variable(self.anode.as_str(), Unit::Volt, variables, var_map),
            get_variable(self.cathode.as_str(), Unit::Volt, variables, var_map),
            None,
            None,
        );
        Element::Diode(res)
    }
}
