//! Frontend Utilities - Common Transformation Helpers
//!
//! This module provides helper functions for frontend implementations.
//! It standardizes the transformation pipeline across all frontends.
//!
//! # Transformation Pipeline
//!
//! ```text
//! Input (File/Network) → Tokens → Elements → Variables → Simulation
//! ```
//!
//! # Example
//!
//! Use VariableBuilder for consistent variable creation:
//!
//! ```ignore
//! # use splice::frontends::frontend_utils::VariableBuilder;
//! # use crate::models::{Unit, Variable};
//! # use std::collections::HashMap;
//! # use std::sync::Arc;
//! let mut builder = VariableBuilder::new();
//! let mut variables = Vec::new();
//! let mut var_map: HashMap<Arc<str>, usize> = HashMap::new();
//! let var = builder.get_or_create("V(1)", Unit::Volt, &mut variables, &mut var_map);
//! ```

use std::collections::HashMap;
use std::sync::Arc;

use crate::frontends::FrontendError;
use crate::models::{Element, Unit, Variable};

/// Builder for creating and managing variables
///
/// Provides a fluent interface for variable creation and lookup.
/// Eliminates code duplication across frontends.
///
/// # Example
///
/// Use VariableBuilder for consistent variable creation:
///
/// ```ignore
/// # use splice::frontends::frontend_utils::VariableBuilder;
/// # use crate::models::Unit;
/// # use std::collections::HashMap;
/// # use std::sync::Arc;
/// let mut builder = VariableBuilder::new();
///
/// let mut variables = Vec::new();
/// let mut var_map: HashMap<Arc<str>, usize> = HashMap::new();
/// let var = builder.get_or_create("V(1)", Unit::Volt, &mut variables, &mut var_map);
///
/// let (var1, var2) = builder.get_pair(
///     "V(1)", "V(2)",
///     Unit::Volt,
///     &mut variables, &mut var_map,
/// );
/// ```
pub struct VariableBuilder {
    next_index: usize,
}

impl VariableBuilder {
    /// Create a new variable builder
    pub const fn new() -> Self {
        Self { next_index: 0 }
    }

    /// Create a new variable builder with a starting index
    pub const fn with_index(start: usize) -> Self {
        Self { next_index: start }
    }

    /// Get or create a single variable
    ///
    /// # Arguments
    ///
    /// * `name` - Variable name (e.g., "V(1)", "I(R1)")
    /// * `unit` - Unit of the variable
    /// * `variables` - Mutable reference to variable vector
    /// * `var_map` - Mutable reference to name→index map
    ///
    /// # Returns
    ///
    /// The variable (or None if name is "0" - ground node)
    pub fn get_or_create(
        &mut self,
        name: &str,
        unit: Unit,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
    ) -> Option<Variable> {
        // Ground node (reference) - no variable needed
        if name == "0" {
            return None;
        }

        let name_arc = Arc::from(name);

        // Check if variable already exists
        if let Some(&index) = var_map.get(&name_arc) {
            return Some(variables[index].clone());
        }

        // Create new variable
        let new_variable = Variable::new(name_arc.clone(), unit, self.next_index);
        var_map.insert(name_arc, self.next_index);
        variables.push(new_variable.clone());
        self.next_index += 1;

        Some(new_variable)
    }

    /// Get or create a pair of variables (for 2-terminal devices)
    ///
    /// # Returns
    ///
    /// Tuple of (`positive_node`, `negative_node`), where each can be None for ground
    pub fn get_pair(
        &mut self,
        name_plus: &str,
        name_minus: &str,
        unit: Unit,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
    ) -> (Option<Variable>, Option<Variable>) {
        let var_plus = self.get_or_create(name_plus, unit, variables, var_map);
        let var_minus = self.get_or_create(name_minus, unit, variables, var_map);
        (var_plus, var_minus)
    }

    /// Get or create three variables (for 3-terminal devices like BJT)
    pub fn get_triple(
        &mut self,
        name1: &str,
        name2: &str,
        name3: &str,
        unit: Unit,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
    ) -> (Option<Variable>, Option<Variable>, Option<Variable>) {
        let var1 = self.get_or_create(name1, unit, variables, var_map);
        let var2 = self.get_or_create(name2, unit, variables, var_map);
        let var3 = self.get_or_create(name3, unit, variables, var_map);
        (var1, var2, var3)
    }

    /// Get or create four variables (for 4-terminal devices like MOSFET)
    pub fn get_quad(
        &mut self,
        names: [&str; 4],
        unit: Unit,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
    ) -> (
        Option<Variable>,
        Option<Variable>,
        Option<Variable>,
        Option<Variable>,
    ) {
        let var1 = self.get_or_create(names[0], unit, variables, var_map);
        let var2 = self.get_or_create(names[1], unit, variables, var_map);
        let var3 = self.get_or_create(names[2], unit, variables, var_map);
        let var4 = self.get_or_create(names[3], unit, variables, var_map);
        (var1, var2, var3, var4)
    }

    /// Get the next variable index
    pub const fn next_index(&self) -> usize {
        self.next_index
    }
}

impl Default for VariableBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Validate that all elements have unique names
///
/// # Arguments
///
/// * `elements` - Slice of elements to validate
///
/// # Errors
///
/// Returns `FrontendError::ElementDouble` if duplicate names are found
pub fn validate_unique_elements(elements: &[Element]) -> Result<(), FrontendError> {
    use std::collections::HashSet;

    let mut names = HashSet::new();
    elements.iter().try_for_each(|element| {
        let name = element.name();
        if !names.insert(name.clone()) {
            return Err(FrontendError::ElementDouble(name.to_string()));
        }
        Ok(())
    })
}

/// Build a Simulation from components
///
/// This is the final step in the frontend transformation pipeline.
/// It assembles elements, variables, commands, and options into a Simulation.
///
/// # Arguments
///
/// * `elements` - Circuit elements
/// * `variables` - Circuit variables
/// * `commands` - Simulation commands
/// * `options` - Simulation options
///
/// # Returns
///
/// A complete Simulation object
pub fn build_simulation(
    elements: Vec<Element>,
    variables: Vec<Variable>,
    commands: Vec<SimulationCommand>,
    options: Vec<SimulationOption>,
) -> Simulation {
    Simulation {
        elements,
        variables,
        commands,
        options,
        subcircuits: vec![],
        models: HashMap::new(),
    }
}

// Re-export commonly used types
pub use crate::frontends::Simulation;
pub use crate::sim::commands::SimulationCommand;
pub use crate::sim::options::SimulationOption;
