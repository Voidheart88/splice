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
use crate::models::Elements;

/// Validate that all elements have unique names
///
/// # Arguments
///
/// * `store` - The element store whose device names are validated
///
/// # Errors
///
/// Returns `FrontendError::ElementDouble` if duplicate names are found
pub fn validate_unique_elements(store: &Elements) -> Result<(), FrontendError> {
    use std::collections::HashSet;

    let mut names = HashSet::new();
    store.all_names().try_for_each(|name| {
        if !names.insert(name.clone()) {
            return Err(FrontendError::ElementDouble(name.to_string()));
        }
        Ok(())
    })
}
