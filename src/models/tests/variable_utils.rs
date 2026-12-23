//! Tests for variable utility functions

use std::collections::HashMap;

use crate::models::Unit;
use crate::models::variable_utils::VariableBuilder;

/// Test VariableBuilder initial state
///
/// **Given** a newly created VariableBuilder
/// **When** next_index() is called
/// **Then** it should return 0
///
/// **Characterization**
/// - Catches a wrong index sequence in VariableBuilder; exact indices.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_variable_builder_new() {
    // Given: a newly created VariableBuilder
    let mut builder = VariableBuilder::default();
    // When: next_index() is called
    assert_eq!(builder.next_index(), 0);

    let mut var_map = HashMap::new();
    let mut variables = Vec::new();

    // When: get_or_create() is called for new variables
    let var1 = builder
        .get_or_create("Vout", Unit::Volt, &mut var_map, &mut variables)
        .expect("get_or_create");
    // Then: first variable should have index 0
    assert_eq!(var1.idx(), 0);
    assert_eq!(builder.next_index(), 1);

    let var2 = builder
        .get_or_create("Vin", Unit::Volt, &mut var_map, &mut variables)
        .expect("get_or_create");
    // Then: second variable should have index 1
    assert_eq!(var2.idx(), 1);
    assert_eq!(builder.next_index(), 2);
}

/// Test VariableBuilder reuses existing variables
///
/// **Given** a VariableBuilder and an existing variable name
/// **When** get_or_create() is called twice with same name
/// **Then** the same index should be returned and only one variable created
///
/// **Characterization**
/// - Catches duplicate variables for the same name; asserts one shared
///   index and a single stored variable.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_variable_builder_reuse() {
    // Given: a VariableBuilder and an existing variable name
    let mut builder = VariableBuilder::default();
    let mut var_map = HashMap::new();
    let mut variables = Vec::new();

    // When: get_or_create() is called twice with same name
    let var1 = builder
        .get_or_create("GND", Unit::Volt, &mut var_map, &mut variables)
        .expect("get_or_create");
    let var2 = builder
        .get_or_create("GND", Unit::Volt, &mut var_map, &mut variables)
        .expect("get_or_create");

    // Then: the same index should be returned and only one variable created
    assert_eq!(var1.idx(), var2.idx());
    assert_eq!(variables.len(), 1);
}

/// Test VariableBuilder branch variable creation
///
/// **Given** a VariableBuilder
/// **When** create_branch() is called
/// **Then** a branch variable with correct properties should be created
///
/// **Characterization**
/// - Catches a wrong branch variable (index, unit or name suffix).
///
/// Tags: [contract,models,boundary]
#[test]
fn test_branch_variable() {
    // Given: a VariableBuilder
    let mut builder = VariableBuilder::default();
    let mut var_map = HashMap::new();
    let mut variables = Vec::new();

    // When: create_branch() is called
    let branch = builder.create_branch("V1", Unit::Ampere, &mut var_map, &mut variables);

    // Then: a branch variable with correct properties should be created
    assert_eq!(branch.idx(), 0);
    assert_eq!(branch.unit(), Unit::Ampere);
    assert!(branch.name().as_ref().ends_with("#branch"));
}
