//! Tests for variable utility functions

use std::collections::HashMap;

use crate::models::variable_utils::{VariableBuilder, validate_unique_elements};
use crate::models::{Element, Unit};
use crate::models::resistor::ResistorBundle;
use std::sync::Arc;

#[test]
fn test_variable_builder_new() {
    let mut builder = VariableBuilder::new();
    assert_eq!(builder.next_index(), 0);

    let mut var_map = HashMap::new();
    let mut variables = Vec::new();

    let var1 = builder.get_or_create("Vout", Unit::Volt, &mut var_map, &mut variables);
    assert_eq!(var1.idx(), 0);
    assert_eq!(builder.next_index(), 1);

    let var2 = builder.get_or_create("Vin", Unit::Volt, &mut var_map, &mut variables);
    assert_eq!(var2.idx(), 1);
    assert_eq!(builder.next_index(), 2);
}

#[test]
fn test_variable_builder_reuse() {
    let mut builder = VariableBuilder::new();
    let mut var_map = HashMap::new();
    let mut variables = Vec::new();

    let var1 = builder.get_or_create("GND", Unit::Volt, &mut var_map, &mut variables);
    let var2 = builder.get_or_create("GND", Unit::Volt, &mut var_map, &mut variables);

    assert_eq!(var1.idx(), var2.idx());
    assert_eq!(variables.len(), 1);
}

#[test]
fn test_branch_variable() {
    let mut builder = VariableBuilder::new();
    let mut var_map = HashMap::new();
    let mut variables = Vec::new();

    let branch = builder.create_branch("V1", Unit::Ampere, &mut var_map, &mut variables);

    assert_eq!(branch.idx(), 0);
    assert_eq!(branch.unit(), Unit::Ampere);
    assert!(branch.name().as_ref().ends_with("#branch"));
}

#[test]
fn test_validate_unique_elements() {
    let elements = vec![
        Element::Resistor(ResistorBundle::new(
            Arc::from("R1"),
            None,
            None,
            1000.0,
        )),
        Element::Resistor(ResistorBundle::new(
            Arc::from("R2"),
            None,
            None,
            2000.0,
        )),
    ];

    assert!(validate_unique_elements(&elements).is_ok());
}

#[test]
fn test_validate_duplicate_elements() {
    let elements = vec![
        Element::Resistor(ResistorBundle::new(
            Arc::from("R1"),
            None,
            None,
            1000.0,
        )),
        Element::Resistor(ResistorBundle::new(
            Arc::from("R1"), // Duplicate name
            None,
            None,
            2000.0,
        )),
    ];

    assert!(validate_unique_elements(&elements).is_err());
}
