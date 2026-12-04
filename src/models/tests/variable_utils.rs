//! Tests for variable utility functions

use std::collections::HashMap;

use crate::models::resistor::ResistorBundle;
use crate::models::variable_utils::{VariableBuilder, validate_unique_elements};
use crate::models::{Element, Unit};
use std::sync::Arc;

/// Test VariableBuilder initial state
///
/// **Given** a newly created VariableBuilder
/// **When** next_index() is called
/// **Then** it should return 0
#[test]
fn test_variable_builder_new() {
    // Given: a newly created VariableBuilder
    let mut builder = VariableBuilder::new();
    // When: next_index() is called
    assert_eq!(builder.next_index(), 0);

    let mut var_map = HashMap::new();
    let mut variables = Vec::new();

    // When: get_or_create() is called for new variables
    let var1 = builder
        .get_or_create("Vout", Unit::Volt, &mut var_map, &mut variables)
        .unwrap();
    // Then: first variable should have index 0
    assert_eq!(var1.idx(), 0);
    assert_eq!(builder.next_index(), 1);

    let var2 = builder
        .get_or_create("Vin", Unit::Volt, &mut var_map, &mut variables)
        .unwrap();
    // Then: second variable should have index 1
    assert_eq!(var2.idx(), 1);
    assert_eq!(builder.next_index(), 2);
}

/// Test VariableBuilder reuses existing variables
///
/// **Given** a VariableBuilder and an existing variable name
/// **When** get_or_create() is called twice with same name
/// **Then** the same index should be returned and only one variable created
#[test]
fn test_variable_builder_reuse() {
    // Given: a VariableBuilder and an existing variable name
    let mut builder = VariableBuilder::new();
    let mut var_map = HashMap::new();
    let mut variables = Vec::new();

    // When: get_or_create() is called twice with same name
    let var1 = builder
        .get_or_create("GND", Unit::Volt, &mut var_map, &mut variables)
        .unwrap();
    let var2 = builder
        .get_or_create("GND", Unit::Volt, &mut var_map, &mut variables)
        .unwrap();

    // Then: the same index should be returned and only one variable created
    assert_eq!(var1.idx(), var2.idx());
    assert_eq!(variables.len(), 1);
}

/// Test VariableBuilder branch variable creation
///
/// **Given** a VariableBuilder
/// **When** create_branch() is called
/// **Then** a branch variable with correct properties should be created
#[test]
fn test_branch_variable() {
    // Given: a VariableBuilder
    let mut builder = VariableBuilder::new();
    let mut var_map = HashMap::new();
    let mut variables = Vec::new();

    // When: create_branch() is called
    let branch = builder.create_branch("V1", Unit::Ampere, &mut var_map, &mut variables);

    // Then: a branch variable with correct properties should be created
    assert_eq!(branch.idx(), 0);
    assert_eq!(branch.unit(), Unit::Ampere);
    assert!(branch.name().as_ref().ends_with("#branch"));
}

/// Test validate_unique_elements with unique elements
///
/// **Given** a vector of elements with unique names
/// **When** validate_unique_elements() is called
/// **Then** it should return Ok
#[test]
fn test_validate_unique_elements() {
    // Given: a vector of elements with unique names
    let elements = vec![
        Element::Resistor(ResistorBundle::new(Arc::from("R1"), None, None, 1000.0)),
        Element::Resistor(ResistorBundle::new(Arc::from("R2"), None, None, 2000.0)),
    ];

    // When: validate_unique_elements() is called
    // Then: it should return Ok
    assert!(validate_unique_elements(&elements).is_ok());
}

/// Test validate_unique_elements with duplicate elements
///
/// **Given** a vector of elements with duplicate names
/// **When** validate_unique_elements() is called
/// **Then** it should return Err
#[test]
fn test_validate_duplicate_elements() {
    // Given: a vector of elements with duplicate names
    let elements = vec![
        Element::Resistor(ResistorBundle::new(Arc::from("R1"), None, None, 1000.0)),
        Element::Resistor(ResistorBundle::new(
            Arc::from("R1"), // Duplicate name
            None,
            None,
            2000.0,
        )),
    ];

    // When: validate_unique_elements() is called
    // Then: it should return Err
    assert!(validate_unique_elements(&elements).is_err());
}
