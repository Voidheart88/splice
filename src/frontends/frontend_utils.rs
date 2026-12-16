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

use crate::frontends::FrontendError;
use crate::models::Element;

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
