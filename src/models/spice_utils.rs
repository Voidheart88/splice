//! SPICE parsing utilities
//!
//! This module provides helper functions for parsing SPICE netlists.
//! It eliminates code duplication across all SPICE parser implementations.
//!
//! # Usage
//!
//! ```rust
//! use crate::models::spice_utils::SpiceParser;
//!
//! let mut parser = SpiceParser::new(pairs);
//! let name = parser.parse_name()?;
//! let node = parser.parse_node()?;
//! let value = parser.parse_value()?;
//! ```

use pest::iterators::Pair;
use crate::spot::Numeric;
use crate::FrontendError;

/// Helper for parsing SPICE element tokens
///
/// Provides a fluent interface for extracting tokens from SPICE lines
pub struct SpiceParser<'a> {
    inner: pest::iterators::Pairs<'a, crate::frontends::spice::Rule>,
}

impl<'a> SpiceParser<'a> {
    /// Create a new SPICE parser from a pair
    pub fn new(element: Pair<'a, crate::frontends::spice::Rule>) -> Self {
        Self {
            inner: element.into_inner(),
        }
    }

    /// Parse the next token as a name (element reference)
    ///
    /// # Errors
    /// Returns `FrontendError::ParseError` if no token is available
    pub fn parse_name(&mut self, element_type: &str) -> Result<String, FrontendError> {
        self.inner
            .next()
            .ok_or_else(|| {
                FrontendError::ParseError(format!(
                    "Missing name for {} element",
                    element_type
                ))
            })
            .map(|p| p.as_str().to_string())
    }

    /// Parse the next token as a node name
    ///
    /// # Errors
    /// Returns `FrontendError::ParseError` if no token is available
    pub fn parse_node(&mut self, element_type: &str, node_desc: &str) -> Result<String, FrontendError> {
        self.inner
            .next()
            .ok_or_else(|| {
                FrontendError::ParseError(format!(
                    "Missing {} node for {} element",
                    node_desc,
                    element_type
                ))
            })
            .map(|p| p.as_str().to_string())
    }

    /// Parse the next token as a numeric value
    ///
    /// # Errors
    /// Returns `FrontendError::ParseError` if no token is available or parsing fails
    pub fn parse_value(&mut self, element_type: &str, value_desc: &str) -> Result<Numeric, FrontendError> {
        let token = self.inner.next().ok_or_else(|| {
            FrontendError::ParseError(format!(
                "Missing {} value for {} element",
                value_desc,
                element_type
            ))
        })?;

        token
            .as_str()
            .parse::<Numeric>()
            .map_err(|_| {
                FrontendError::ParseError(format!(
                    "Invalid {} value '{}' for {} element",
                    value_desc,
                    token.as_str(),
                    element_type
                ))
            })
    }

    /// Parse the next token as an optional numeric value with default
    ///
    /// Returns the default value if no token is available
    pub fn parse_optional_value(&mut self, default: Numeric) -> Numeric {
        self.inner
            .next()
            .map(|p| p.as_str().parse::<Numeric>().unwrap_or(default))
            .unwrap_or(default)
    }

    /// Skip the next token
    pub fn skip(&mut self) {
        let _ = self.inner.next();
    }
}

/// Parse a SPICE value with suffix (k, M, u, n, p, etc.)
///
/// # Arguments
/// * `value` - String value to parse (e.g., "10k", "1u", "100n")
///
/// # Returns
/// Parsed numeric value, or None if parsing fails
pub fn parse_spice_value(value: &str) -> Option<Numeric> {
    let value = value.trim();
    
    // Handle empty string
    if value.is_empty() {
        return None;
    }

    // Try to parse as plain number first
    if let Ok(num) = value.parse::<Numeric>() {
        return Some(num);
    }

    // Try to parse with suffix
    let suffix = value.chars().last()?;
    let num_str = &value[..value.len() - 1];
    
    let multiplier = match suffix {
        'f' | 'F' => 1e-15, // femto
        'p' | 'P' => 1e-12, // pico
        'n' | 'N' => 1e-9,  // nano
        'u' | 'U' | 'µ' => 1e-6, // micro
        'm' | 'M' => {
            // Check if it's mega (M) or milli (m)
            if suffix == 'M' {
                1e6 // mega
            } else {
                1e-3 // milli
            }
        }
        'k' | 'K' => 1e3,   // kilo
        'g' | 'G' => 1e9,   // giga
        't' | 'T' => 1e12,  // tera
        _ => return None,
    };

    num_str
        .parse::<Numeric>()
        .ok()
        .map(|num| num * multiplier)
}

/// Parse a SPICE value or return default
///
/// # Arguments
/// * `value` - String value to parse (may be empty)
/// * `default` - Default value if parsing fails
///
/// # Returns
/// Parsed numeric value or default
pub fn parse_spice_value_or_default(value: &str, default: Numeric) -> Numeric {
    parse_spice_value(value).unwrap_or(default)
}

/// Validate that a SPICE element has the expected number of tokens
///
/// # Arguments
/// * `actual` - Actual number of tokens
/// * `expected` - Expected number of tokens
/// * `element_type` - Type of element for error message
///
/// # Errors
/// Returns `FrontendError::ParseError` if count doesn't match
pub fn validate_token_count(
    actual: usize,
    expected: usize,
    element_type: &str,
) -> Result<(), FrontendError> {
    if actual != expected {
        Err(FrontendError::ParseError(format!(
            "Expected {} tokens for {} element, got {}",
            expected,
            element_type,
            actual
        )))
    } else {
        Ok(())
    }
}

/// Validate minimum token count
///
/// # Arguments
/// * `actual` - Actual number of tokens
/// * `minimum` - Minimum required tokens
/// * `element_type` - Type of element for error message
///
/// # Errors
/// Returns `FrontendError::ParseError` if count is below minimum
pub fn validate_min_token_count(
    actual: usize,
    minimum: usize,
    element_type: &str,
) -> Result<(), FrontendError> {
    if actual < minimum {
        Err(FrontendError::ParseError(format!(
            "Expected at least {} tokens for {} element, got {}",
            minimum,
            element_type,
            actual
        )))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_spice_value_plain() {
        assert_eq!(parse_spice_value("100"), Some(100.0));
        assert_eq!(parse_spice_value("1.5"), Some(1.5));
    }

    #[test]
    fn test_parse_spice_value_kilo() {
        assert_eq!(parse_spice_value("1k"), Some(1000.0));
        assert_eq!(parse_spice_value("10K"), Some(10000.0));
    }

    #[test]
    fn test_parse_spice_value_milli_mega() {
        assert_eq!(parse_spice_value("10m"), Some(0.01)); // milli
        assert_eq!(parse_spice_value("1M"), Some(1000000.0)); // mega
    }

    #[test]
    fn test_parse_spice_value_micro() {
        assert!(parse_spice_value("1u").is_some());
        assert!(parse_spice_value("100n").is_some());
    }

    #[test]
    fn test_parse_spice_value_pico() {
        assert_eq!(parse_spice_value("100p"), Some(100e-12));
    }

    #[test]
    fn test_parse_spice_value_invalid() {
        assert_eq!(parse_spice_value(""), None);
        assert_eq!(parse_spice_value("abc"), None);
        assert_eq!(parse_spice_value("10x"), None);
    }

    #[test]
    fn test_parse_spice_value_or_default() {
        assert_eq!(parse_spice_value_or_default("10k", 0.0), 10000.0);
        assert_eq!(parse_spice_value_or_default("", 5.0), 5.0);
        assert_eq!(parse_spice_value_or_default("invalid", 5.0), 5.0);
    }

    #[test]
    fn test_validate_token_count() {
        assert!(validate_token_count(5, 5, "test").is_ok());
        assert!(validate_token_count(3, 5, "test").is_err());
    }

    #[test]
    fn test_validate_min_token_count() {
        assert!(validate_min_token_count(5, 3, "test").is_ok());
        assert!(validate_min_token_count(2, 3, "test").is_err());
    }
}
