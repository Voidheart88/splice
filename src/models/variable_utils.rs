//! Variable creation utilities for MNA matrix assembly
//!
//! This module provides helper functions for creating and managing variables
//! in the Modified Nodal Analysis (MNA) framework. It eliminates code
//! duplication across frontends and models.
//!
//! # Usage
//!
//! ```ignore
//! use splice::models::variable_utils::VariableBuilder;
//! use splice::models::{Unit, Variable};
//! use std::collections::HashMap;
//! use std::sync::Arc;
//!
//! let mut builder = VariableBuilder::default();
//! // let mut var_map: HashMap<Arc<str>, usize> = HashMap::new();
//! // let mut variables = Vec::new();
//! // let var1 = builder.get_or_create("Vout", Unit::Volt, &mut var_map, &mut variables);
//! // let var2 = builder.create_branch("V1", Unit::Ampere, &mut var_map, &mut variables);
//! ```
//!
//! The module is crate-internal; its items are `pub` only within `pub(crate)`
//! visibility.

use std::collections::HashMap;
use std::sync::Arc;

use crate::models::{Unit, Variable};

/// Builder for creating MNA variables with consistent indexing
#[derive(Debug, Default)]
pub struct VariableBuilder {
    next_index: usize,
}

fn domain_conflict_msg(name: &str, existing: super::Unit, requested: super::Unit) -> String {
    format!("node '{name}' domain conflict: existing {existing:?}, requested {requested:?}")
}
impl VariableBuilder {
    /// Create a new variable builder with existing state
    pub const fn with_index(next_index: usize) -> Self {
        Self { next_index }
    }

    /// Get the next available index
    pub const fn next_index(&self) -> usize {
        self.next_index
    }

    /// Get or create a node variable.
    ///
    /// Returns `None` for the SPICE ground node "0".
    pub fn get_or_create(
        &mut self,
        name: &str,
        unit: Unit,
        var_map: &mut HashMap<Arc<str>, usize>,
        variables: &mut Vec<Variable>,
    ) -> Option<Variable> {
        self.get_or_create_checked(name, unit, var_map, variables)
            .expect("node domain conflict")
    }

    /// Get or create a node variable with domain/unit checking.
    ///
    /// Returns `None` for the SPICE ground node "0". Returns an error when an
    /// existing node is reused with a conflicting unit (e.g. electrical vs
    /// thermal).
    pub fn get_or_create_checked(
        &mut self,
        name: &str,
        unit: Unit,
        var_map: &mut HashMap<Arc<str>, usize>,
        variables: &mut Vec<Variable>,
    ) -> Result<Option<Variable>, String> {
        if name == "0" {
            return Ok(None);
        }
        let name_arc: Arc<str> = name.into();
        if let Some(&idx) = var_map.get(&name_arc) {
            let existing = variables[idx].clone();
            if existing.unit() != unit {
                return Err(domain_conflict_msg(name, existing.unit(), unit));
            }
            return Ok(Some(existing));
        }
        let idx = self.next_index;
        let var = Variable::new(name_arc.clone(), unit, idx);
        var_map.insert(name_arc, idx);
        self.next_index += 1;
        variables.push(var.clone());
        Ok(Some(var))
    }

    /// Create a branch variable for MNA (used by voltage sources, controlled sources).
    ///
    /// Branch variables are never ground nodes.
    pub fn create_branch(
        &mut self,
        element_ref: &str,
        unit: Unit,
        var_map: &mut HashMap<Arc<str>, usize>,
        variables: &mut Vec<Variable>,
    ) -> Variable {
        let branch_name = format!("{element_ref}#branch");
        self.get_or_create(&branch_name, unit, var_map, variables)
            .expect("branch variable must not be ground")
    }

    /// Get or create two node variables (for 2-terminal components).
    pub fn get_or_create_pair(
        &mut self,
        plus_name: &str,
        minus_name: &str,
        unit: Unit,
        var_map: &mut HashMap<Arc<str>, usize>,
        variables: &mut Vec<Variable>,
    ) -> (Option<Variable>, Option<Variable>) {
        let plus = self.get_or_create(plus_name, unit, var_map, variables);
        let minus = self.get_or_create(minus_name, unit, var_map, variables);
        (plus, minus)
    }

    /// Get or create three node variables (for 3-terminal components like BJT, MOSFET).
    pub fn get_or_create_triple(
        &mut self,
        name1: &str,
        name2: &str,
        name3: &str,
        unit: Unit,
        var_map: &mut HashMap<Arc<str>, usize>,
        variables: &mut Vec<Variable>,
    ) -> (Option<Variable>, Option<Variable>, Option<Variable>) {
        let var1 = self.get_or_create(name1, unit, var_map, variables);
        let var2 = self.get_or_create(name2, unit, var_map, variables);
        let var3 = self.get_or_create(name3, unit, var_map, variables);
        (var1, var2, var3)
    }

    /// Get or create four node variables (for 4-terminal components like VCVS, VCCS).
    pub fn get_or_create_quad(
        &mut self,
        names: [&str; 4],
        unit: Unit,
        var_map: &mut HashMap<Arc<str>, usize>,
        variables: &mut Vec<Variable>,
    ) -> (
        Option<Variable>,
        Option<Variable>,
        Option<Variable>,
        Option<Variable>,
    ) {
        let var1 = self.get_or_create(names[0], unit, var_map, variables);
        let var2 = self.get_or_create(names[1], unit, var_map, variables);
        let var3 = self.get_or_create(names[2], unit, var_map, variables);
        let var4 = self.get_or_create(names[3], unit, var_map, variables);
        (var1, var2, var3, var4)
    }

    /// Get or create nodes for a controlled source.
    ///
    /// # Returns
    /// Tuple of (`out_plus`, `out_minus`, `controlling_branch`) variables.
    pub fn get_or_create_controlled_source(
        &mut self,
        out_plus: &str,
        out_minus: &str,
        ctrl_name: &str,
        var_map: &mut HashMap<Arc<str>, usize>,
        variables: &mut Vec<Variable>,
    ) -> (Option<Variable>, Option<Variable>, Variable) {
        let out_plus_var = self.get_or_create(out_plus, Unit::Volt, var_map, variables);
        let out_minus_var = self.get_or_create(out_minus, Unit::Volt, var_map, variables);
        let ctrl_branch = self.create_branch(ctrl_name, Unit::Ampere, var_map, variables);
        (out_plus_var, out_minus_var, ctrl_branch)
    }
}
