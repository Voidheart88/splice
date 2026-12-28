//! Tests for frontend utility functions

use std::sync::Arc;

use crate::frontends::frontend_utils::validate_unique_elements;
use crate::models::Element;
use crate::models::Elements;
use crate::models::resistor::ResistorBundle;

/// Test validate_unique_elements with unique elements
///
/// **Given** a vector of elements with unique names
/// **When** validate_unique_elements() is called
/// **Then** it should return Ok
///
/// **Characterization**
/// - Positive case: unique names must be accepted.
///
/// Tags: [contract,frontend]
#[test]
fn test_validate_unique_elements() {
    // Given: a vector of elements with unique names
    let elements = vec![
        Element::Resistor(ResistorBundle::new(Arc::from("R1"), None, None, 1000.0)),
        Element::Resistor(ResistorBundle::new(Arc::from("R2"), None, None, 2000.0)),
    ];

    // When: validate_unique_elements() is called
    // Then: it should return Ok
    assert!(validate_unique_elements(&Elements::from_elements(&elements)).is_ok());
}

/// Test validate_unique_elements with duplicate elements
///
/// **Given** a vector of elements with duplicate names
/// **When** validate_unique_elements() is called
/// **Then** it should return Err
///
/// **Characterization**
/// - Negative case: a duplicate name must be rejected; pairs with the positive test.
///
/// Tags: [contract,frontend]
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
    assert!(validate_unique_elements(&Elements::from_elements(&elements)).is_err());
}
