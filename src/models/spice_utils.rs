//! SPICE parsing utilities
//!
//! This module provides helper functions for parsing SPICE netlists.
//! It eliminates code duplication across all SPICE parser implementations.

use crate::spot::Numeric;

#[cfg(test)]
use crate::FrontendError;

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

    // Split into numeric prefix and suffix tail (`1uF`, `10kOhm`, `1e3V`).
    let tail_start = value
        .trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == 'µ')
        .len();
    let (num_str, tail) = value.split_at(tail_start);
    let num = num_str.parse::<Numeric>().ok()?;

    // SPICE reads the first suffix of the tail as the scale factor and
    // ignores the remaining unit letters (`uF` = micro, `megOhm` = mega).
    Some(num * suffix_multiplier(tail))
}

/// SPICE scale factor of a suffix tail (`meg`, `mil`, `m`, `u`, ...).
///
/// An empty or unknown tail (a plain unit like `V` or `Ohm`) has factor 1.
/// SPICE is case-insensitive and `M` is **milli** - mega must be written
/// `MEG` (also `MIL` is 25.4e-6, not milli).
fn suffix_multiplier(tail: &str) -> Numeric {
    let lower = tail.to_ascii_lowercase();
    if lower.starts_with("meg") {
        return 1e6;
    }
    if lower.starts_with("mil") {
        return 25.4e-6;
    }
    match tail.chars().next() {
        None => 1.0,
        Some('t' | 'T') => 1e12,
        Some('g' | 'G') => 1e9,
        Some('k' | 'K') => 1e3,
        Some('m' | 'M') => 1e-3,
        Some('u' | 'U' | 'µ') => 1e-6,
        Some('n' | 'N') => 1e-9,
        Some('p' | 'P') => 1e-12,
        Some('f' | 'F') => 1e-15,
        Some(_) => 1.0,
    }
}

/// Parse a SPICE value or return default
///
/// # Arguments
/// * `value` - String value to parse (may be empty)
/// * `default` - Default value if parsing fails
///
/// # Returns
/// Parsed numeric value or default
#[cfg(test)]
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
#[cfg(test)]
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
#[cfg(test)]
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
