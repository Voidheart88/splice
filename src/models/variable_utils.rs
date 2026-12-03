//! Variable creation utilities for MNA matrix assembly
//!
//! This module provides helper functions for creating and managing variables
//! in the Modified Nodal Analysis (MNA) framework. It eliminates code
//! duplication across frontends and models.
//!
//! # Usage
//!
//! ```no_run
//! use splice::models::variable_utils::VariableBuilder;
//! use splice::models::{Unit, Variable};
//! use std::collections::HashMap;
//! use std::sync::Arc;
//!
//! let mut builder = VariableBuilder::new();
//! // let mut var_map: HashMap<Arc<str>, usize> = HashMap::new();
//! // let mut variables = Vec::new();
//! // let var1 = builder.get_or_create("Vout", Unit::Volt, &mut var_map, &mut variables);
//! // let var2 = builder.create_branch("V1", Unit::Ampere, &mut var_map, &mut variables);
//! ```

use std::collections::HashMap;
use std::sync::Arc;

use crate::models::{Unit, Variable};

/// Builder for creating MNA variables with consistent indexing
#[derive(Debug, Default)]
pub struct VariableBuilder {
    next_index: usize,
}

impl VariableBuilder {
    /// Create a new variable builder
    pub const fn new() -> Self {
        Self { next_index: 0 }
    }

    /// Create a new variable builder with existing state
    pub const fn with_index(next_index: usize) -> Self {
        Self { next_index }
    }

    /// Get the next available index
    pub const fn next_index(&self) -> usize {
        self.next_index
    }

    /// Get or create a node variable
    ///
    /// # Arguments
    /// * `name` - Node name (e.g., "Vout", "GND")
    /// * `unit` - Physical unit (Volt or Ampere)
    /// * `var_map` - `HashMap` mapping names to indices
    /// * `variables` - Vector of all variables
    ///
    /// # Returns
    /// Cloned variable (either existing or newly created)
    pub fn get_or_create(
        &mut self,
        name: &str,
        unit: Unit,
        var_map: &mut HashMap<Arc<str>, usize>,
        variables: &mut Vec<Variable>,
    ) -> Variable {
        let name_arc: Arc<str> = name.into();
        if let Some(&idx) = var_map.get(&name_arc) {
            variables[idx].clone()
        } else {
            let idx = self.next_index;
            let var = Variable::new(name_arc.clone(), unit, idx);
            var_map.insert(name_arc, idx);
            self.next_index += 1;
            variables.push(var.clone());
            var
        }
    }

    /// Create a branch variable for MNA (used by voltage sources, controlled sources)
    ///
    /// # Arguments
    /// * `element_ref` - Element reference (e.g., "V1", "E2")
    /// * `unit` - Physical unit (typically Ampere for branch currents)
    /// * `var_map` - `HashMap` mapping names to indices
    /// * `variables` - Vector of all variables
    ///
    /// # Returns
    /// Newly created branch variable with name "{`element_ref}#branch`"
    pub fn create_branch(
        &mut self,
        element_ref: &str,
        unit: Unit,
        var_map: &mut HashMap<Arc<str>, usize>,
        variables: &mut Vec<Variable>,
    ) -> Variable {
        let branch_name = format!("{element_ref}#branch");
        self.get_or_create(&branch_name, unit, var_map, variables)
    }

    /// Get or create two node variables (for 2-terminal components)
    ///
    /// # Returns
    /// Tuple of (`plus_node`, `minus_node`) variables
    pub fn get_or_create_pair(
        &mut self,
        plus_name: &str,
        minus_name: &str,
        unit: Unit,
        var_map: &mut HashMap<Arc<str>, usize>,
        variables: &mut Vec<Variable>,
    ) -> (Variable, Variable) {
        let plus = self.get_or_create(plus_name, unit, var_map, variables);
        let minus = self.get_or_create(minus_name, unit, var_map, variables);
        (plus, minus)
    }

    /// Get or create three node variables (for 3-terminal components like BJT, MOSFET)
    ///
    /// # Returns
    /// Tuple of (node1, node2, node3) variables
    pub fn get_or_create_triple(
        &mut self,
        name1: &str,
        name2: &str,
        name3: &str,
        unit: Unit,
        var_map: &mut HashMap<Arc<str>, usize>,
        variables: &mut Vec<Variable>,
    ) -> (Variable, Variable, Variable) {
        let var1 = self.get_or_create(name1, unit, var_map, variables);
        let var2 = self.get_or_create(name2, unit, var_map, variables);
        let var3 = self.get_or_create(name3, unit, var_map, variables);
        (var1, var2, var3)
    }

    /// Get or create four node variables (for 4-terminal components like VCVS, VCCS)
    ///
    /// # Returns
    /// Tuple of (node1, node2, node3, node4) variables
    pub fn get_or_create_quad(
        &mut self,
        names: [&str; 4],
        unit: Unit,
        var_map: &mut HashMap<Arc<str>, usize>,
        variables: &mut Vec<Variable>,
    ) -> (Variable, Variable, Variable, Variable) {
        let var1 = self.get_or_create(names[0], unit, var_map, variables);
        let var2 = self.get_or_create(names[1], unit, var_map, variables);
        let var3 = self.get_or_create(names[2], unit, var_map, variables);
        let var4 = self.get_or_create(names[3], unit, var_map, variables);
        (var1, var2, var3, var4)
    }

    /// Get or create nodes for a controlled source
    ///
    /// # Arguments
    /// * `out_plus` - Output positive node name
    /// * `out_minus` - Output negative node name
    /// * `ctrl_name` - Controlling element reference (for branch variable)
    /// * `var_map` - `HashMap` mapping names to indices
    /// * `variables` - Vector of all variables
    ///
    /// # Returns
    /// Tuple of (`out_plus`, `out_minus`, `controlling_branch`) variables
    pub fn get_or_create_controlled_source(
        &mut self,
        out_plus: &str,
        out_minus: &str,
        ctrl_name: &str,
        var_map: &mut HashMap<Arc<str>, usize>,
        variables: &mut Vec<Variable>,
    ) -> (Variable, Variable, Variable) {
        let out_plus_var = self.get_or_create(out_plus, Unit::Volt, var_map, variables);
        let out_minus_var = self.get_or_create(out_minus, Unit::Volt, var_map, variables);
        let ctrl_branch = self.create_branch(ctrl_name, Unit::Ampere, var_map, variables);
        (out_plus_var, out_minus_var, ctrl_branch)
    }
}

/// Helper to validate unique element names
///
/// # Arguments
/// * `elements` - Slice of elements to validate
///
/// # Returns
/// * `Ok(())` - All names are unique
/// * `Err(String)` - Duplicate name found
pub fn validate_unique_elements(elements: &[crate::models::Element]) -> Result<(), String> {
    use std::collections::HashSet;

    let mut seen = HashSet::new();
    for element in elements {
        let name = element.name();
        if !seen.insert(name.clone()) {
            return Err(format!("Duplicate element name: {name}"));
        }
    }
    Ok(())
}
