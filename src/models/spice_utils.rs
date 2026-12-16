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
