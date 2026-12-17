//! SPICE parsing utilities
//!
//! This module provides helper functions for parsing SPICE netlists.
//! It eliminates code duplication across all SPICE parser implementations.

use crate::spot::Numeric;

#[cfg(test)]
use crate::FrontendError;

/// Parse a SPICE value with suffix (k, M, u, n, p, etc.)
///
/// Supports the RKM (BS 1852) notation, where the scale letter acts as the
/// decimal point: `4K7` is 4.7k, `2m5` is 2.5m, `R47` is 0.47.
///
/// # Arguments
/// * `value` - String value to parse (e.g., "10k", "1u", "100n", "4K7")
///
/// # Returns
/// Parsed numeric value, or None if parsing fails
pub fn parse_spice_value(value: &str) -> Option<Numeric> {
    let value = value.trim();

    if value.is_empty() || !value.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }

    // Plain number
    if let Ok(num) = value.parse::<Numeric>() {
        return Some(num);
    }

    // Split into numeric prefix and suffix tail (`1uF`, `10kOhm`, `4K7`).
    let (num_str, tail) = split_value(value);
    let num = if num_str.is_empty() {
        Numeric::default()
    } else {
        num_str.parse::<Numeric>().ok()?
    };

    Some(rkm_value(num, tail))
}

/// Split a value into its numeric prefix and the scale/unit tail.
///
/// The prefix is the longest leading slice that parses as a number, so the
/// exponent stays with the digits (`1e-3wwww` -> `"1e-3"` + `"wwww"`).
fn split_value(value: &str) -> (&str, &str) {
    (1..=value.len())
        .rev()
        .filter(|end| value.is_char_boundary(*end))
        .find(|end| value[..*end].parse::<Numeric>().is_ok())
        .map_or(("", value), |end| value.split_at(end))
}

/// Value of a numeric prefix with a scale/unit tail in RKM notation.
///
/// The leading letters of the tail are the scale factor and the digits that
/// follow extend the prefix as a fraction (`4K7` -> (4 + 7/10) * 1000).
fn rkm_value(num: Numeric, tail: &str) -> Numeric {
    let scale_end = tail
        .char_indices()
        .find(|(_, c)| !(c.is_ascii_alphabetic() || *c == 'µ'))
        .map_or(tail.len(), |(idx, _)| idx);
    let (scale, rest) = tail.split_at(scale_end);
    let digits: &str = &rest[..rest
        .char_indices()
        .find(|(_, c)| !c.is_ascii_digit())
        .map_or(rest.len(), |(idx, _)| idx)];
    if digits.is_empty() {
        return num * suffix_multiplier(scale);
    }
    let divisor = digits.chars().fold(1.0, |acc, _| acc * 10.0);
    let fraction = digits.parse::<Numeric>().map_or(0.0, |d| d / divisor);
    (num + fraction) * suffix_multiplier(scale)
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
