//! SPICE parsing utilities
//!
//! This module provides helper functions for parsing SPICE netlists.
//! It eliminates code duplication across all SPICE parser implementations.
//!
//! # Usage
//!
//! SpiceParser provides a fluent interface for extracting tokens from SPICE lines:
//!
//! ```ignore
//! # use splice::models::spice_utils::SpiceParser;
//! # use pest::iterators::Pair;
//! # use crate::frontends::spice::Rule;
//! let pairs: Pair<Rule> = /* ... */;
//! let mut parser = SpiceParser::new(pairs);
//! let name = parser.parse_name("R1")?;
//! let node = parser.parse_node("R1", "positive")?;
//! let value = parser.parse_value("R1", "resistance")?;
//! ```

use crate::FrontendError;
use crate::spot::Numeric;
use pest::iterators::Pair;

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
                FrontendError::ParseError(format!("Missing name for {element_type} element"))
            })
            .map(|p| p.as_str().to_string())
    }

    /// Parse the next token as a node name
    ///
    /// # Errors
    /// Returns `FrontendError::ParseError` if no token is available
    pub fn parse_node(
        &mut self,
        element_type: &str,
        node_desc: &str,
    ) -> Result<String, FrontendError> {
        let error_msg = format!("Missing {node_desc} node for {element_type} element");
        self.inner
            .next()
            .ok_or(FrontendError::ParseError(error_msg))
            .map(|p| p.as_str().to_string())
    }

    /// Parse the next token as a numeric value
    ///
    /// # Errors
    /// Returns `FrontendError::ParseError` if no token is available or parsing fails
    pub fn parse_value(
        &mut self,
        element_type: &str,
        value_desc: &str,
    ) -> Result<Numeric, FrontendError> {
        let token = self.inner.next().ok_or_else(|| {
            FrontendError::ParseError(format!(
                "Missing {value_desc} value for {element_type} element"
            ))
        })?;

        token.as_str().parse::<Numeric>().map_err(|_| {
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

    if value.is_empty() {
        return None;
    }

    // Plain number
    if let Ok(num) = value.parse::<Numeric>() {
        return Some(num);
    }

    // Multi-char suffixes (case-insensitive)
    let lower = value.to_ascii_lowercase();
    let multi_char_suffixes = [("meg", 1e6), ("mil", 25.4e-6), ("g", 1e9), ("t", 1e12)];
    if let Some((num_str, multiplier)) =
        multi_char_suffixes.iter().find_map(|(suffix, multiplier)| {
            lower
                .strip_suffix(suffix)
                .map(|num_str| (num_str, *multiplier))
        })
    {
        let original_num = &value[..num_str.len()];
        return original_num
            .parse::<Numeric>()
            .ok()
            .map(|num| num * multiplier);
    }

    // Single-char suffixes
    let suffix = value.chars().last()?;
    let num_str = &value[..value.len() - suffix.len_utf8()];
    let multiplier = match suffix {
        'f' | 'F' => 1e-15,
        'p' | 'P' => 1e-12,
        'n' | 'N' => 1e-9,
        'u' | 'U' | 'µ' => 1e-6,
        'm' => 1e-3,
        'M' => 1e6, // SPICE: M is mega (milli is m)
        'k' | 'K' => 1e3,
        _ => return None,
    };

    num_str.parse::<Numeric>().ok().map(|num| num * multiplier)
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
            "Expected {expected} tokens for {element_type} element, got {actual}"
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
            "Expected at least {minimum} tokens for {element_type} element, got {actual}"
        )))
    } else {
        Ok(())
    }
}

/// Exponential argument limit to prevent overflow
const EXP_ARG_LIMIT: Numeric = 700.0;

/// Prevents `exp` overflow during Newton iterations when a trial voltage is far
/// from the solution (cf. junction voltage limiting in SPICE).
pub fn limited_exp(arg: Numeric) -> Numeric {
    if arg > EXP_ARG_LIMIT {
        let e = Numeric::exp(EXP_ARG_LIMIT);
        e.mul_add(arg - EXP_ARG_LIMIT, e)
    } else {
        Numeric::exp(arg)
    }
}
