//! Tests for SPICE utility functions

use crate::models::spice_utils::{
    parse_spice_value, parse_spice_value_or_default, validate_min_token_count, validate_token_count,
};

/// Test parse_spice_value with plain numbers
///
/// **Given** plain numeric strings without suffixes
/// **When** parse_spice_value() is called
/// **Then** the correct numeric values should be returned
///
/// **Characterization**
/// - Plain numeric strings parse to their values.
///
/// Tags: [contract,models]
#[test]
fn test_parse_spice_value_plain() {
    // Given: plain numeric strings without suffixes
    // When: parse_spice_value() is called
    // Then: the correct numeric values should be returned
    assert_eq!(parse_spice_value("100"), Some(100.0));
    assert_eq!(parse_spice_value("1.5"), Some(1.5));
}

/// Test parse_spice_value with kilo suffix
///
/// **Given** numeric strings with 'k' or 'K' suffix
/// **When** parse_spice_value() is called
/// **Then** values should be multiplied by 1000
///
/// **Characterization**
/// - k and K both scale by 1000.
///
/// Tags: [contract,models]
#[test]
fn test_parse_spice_value_kilo() {
    // Given: numeric strings with 'k' or 'K' suffix
    // When: parse_spice_value() is called
    // Then: values should be multiplied by 1000
    assert_eq!(parse_spice_value("1k"), Some(1000.0));
    assert_eq!(parse_spice_value("10K"), Some(10000.0));
}

/// Test parse_spice_value with milli and mega suffixes
///
/// **Given** numeric strings with an `m`/`M` suffix (milli in SPICE) or the
/// `meg` suffix (mega)
/// **When** parse_spice_value() is called
/// **Then** values should be scaled correctly
///
/// **Characterization**
/// - SPICE semantics: M is milli, meg is mega; checked explicitly.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_parse_spice_value_milli_mega() {
    // Given: numeric strings with 'm'/'M' (milli) or 'meg' (mega) suffix
    // When: parse_spice_value() is called
    // Then: values should be scaled correctly
    assert_eq!(parse_spice_value("10m"), Some(0.01)); // milli
    assert_eq!(parse_spice_value("1M"), Some(1e-3)); // SPICE: M is milli
    assert_eq!(parse_spice_value("1MEG"), Some(1000000.0)); // mega
}

/// Test parse_spice_value with micro and nano suffixes
///
/// **Given** numeric strings with 'u' (micro) or 'n' (nano) suffix
/// **When** parse_spice_value() is called
/// **Then** parsing should succeed with scaled values
///
/// **Characterization**
/// - Only is_some() for u and n; the actual scaled values are not asserted.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_parse_spice_value_micro() {
    // Given: numeric strings with 'u' (micro) or 'n' (nano) suffix
    // When: parse_spice_value() is called
    // Then: parsing should succeed with scaled values
    assert!(parse_spice_value("1u").is_some());
    assert!(parse_spice_value("100n").is_some());
}

/// Test parse_spice_value with pico suffix
///
/// **Given** numeric strings with 'p' (pico) suffix
/// **When** parse_spice_value() is called
/// **Then** values should be scaled by 1e-12
///
/// **Characterization**
/// - p scales by 1e-12.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_parse_spice_value_pico() {
    // Given: numeric strings with 'p' (pico) suffix
    // When: parse_spice_value() is called
    // Then: values should be scaled by 1e-12
    assert_eq!(parse_spice_value("100p"), Some(100e-12));
}

/// Test parse_spice_value with invalid input
///
/// **Given** empty or invalid strings
/// **When** parse_spice_value() is called
/// **Then** None should be returned
///
/// **Characterization**
/// - Empty and non-numeric return None; a trailing unknown letter is ignored (10x -> 10).
///
/// Tags: [contract,models,boundary]
#[test]
fn test_parse_spice_value_invalid() {
    // Given: empty or invalid strings
    // When: parse_spice_value() is called
    // Then: None should be returned
    assert_eq!(parse_spice_value(""), None);
    assert_eq!(parse_spice_value("abc"), None);
    assert_eq!(parse_spice_value("10x"), Some(10.0));
}

/// Test parse_spice_value_or_default
///
/// **Given** various inputs including invalid ones with a default value
/// **When** parse_spice_value_or_default() is called
/// **Then** valid inputs return parsed values, invalid return default
///
/// **Characterization**
/// - Valid input parses, invalid falls back to the given default.
///
/// Tags: [contract,models]
#[test]
fn test_parse_spice_value_or_default() {
    // Given: various inputs including invalid ones with a default value
    // When: parse_spice_value_or_default() is called
    // Then: valid inputs return parsed values, invalid return default
    assert_eq!(parse_spice_value_or_default("10k", 0.0), 10000.0);
    assert_eq!(parse_spice_value_or_default("", 5.0), 5.0);
    assert_eq!(parse_spice_value_or_default("invalid", 5.0), 5.0);
}

/// Test validate_token_count exact match
///
/// **Given** actual count matching expected count
/// **When** validate_token_count() is called
/// **Then** it should return Ok for match, Err for mismatch
///
/// **Characterization**
/// - Exact token count: Ok on match, Err on mismatch.
///
/// Tags: [contract,models]
#[test]
fn test_validate_token_count() {
    // Given: actual count matching or not matching expected count
    // When: validate_token_count() is called
    // Then: it should return Ok for match, Err for mismatch
    assert!(validate_token_count(5, 5, "test").is_ok());
    assert!(validate_token_count(3, 5, "test").is_err());
}

/// Test validate_min_token_count
///
/// **Given** actual count compared to minimum required
/// **When** validate_min_token_count() is called
/// **Then** it should return Ok if >= min, Err if < min
///
/// **Characterization**
/// - Minimum token count: Ok when above, Err when below.
///
/// Tags: [contract,models]
#[test]
fn test_validate_min_token_count() {
    // Given: actual count compared to minimum required
    // When: validate_min_token_count() is called
    // Then: it should return Ok if >= min, Err if < min
    assert!(validate_min_token_count(5, 3, "test").is_ok());
    assert!(validate_min_token_count(2, 3, "test").is_err());
}

/// Unit letters after the scale factor are ignored
///
/// **Given** values like `1uF`, `10kOhm` or `5V` that carry a unit name
/// **When** parse_spice_value() is called
/// **Then** the scale factor applies and the unit letters are dropped
///
/// **Characterization**
/// - Unit letters after the scale factor are dropped (1uF, 10kOhm, 5V, 1e3V).
///
/// Tags: [contract,models]
#[test]
fn test_parse_spice_value_with_unit_letters() {
    assert_eq!(parse_spice_value("1uF"), Some(1e-6));
    assert_eq!(parse_spice_value("10kOhm"), Some(1e4));
    assert_eq!(parse_spice_value("5V"), Some(5.0));
    assert_eq!(parse_spice_value("2.2M"), Some(2.2e-3)); // SPICE: M is milli, MEG is mega
    assert_eq!(parse_spice_value("1meg"), Some(1e6));
    assert_eq!(parse_spice_value("1e3V"), Some(1e3));
}

/// Compare a parsed value with an expected value within a relative tolerance
fn assert_value(input: &str, expected: f64) {
    let actual = parse_spice_value(input).expect("value should parse");
    assert!(
        (actual - expected).abs() <= expected.abs() * 1e-12,
        "{input}: parsed {actual}, expected {expected}"
    );
}

/// RKM notation puts the scale letter at the decimal point
///
/// **Given** values in RKM (BS 1852) notation like `4K7`, `2m5` or `R47`
/// **When** parse_spice_value() is called
/// **Then** the scale letter is the multiplier and the digits around it form
/// the mantissa
///
/// **Characterization**
/// - RKM notation table; the scale letter is the decimal point (4K7, 2m5, R47...).
///
/// Tags: [contract,models,numerical]
#[test]
fn test_parse_spice_value_rkm() {
    assert_value("4K7", 4700.0);
    assert_value("2m5", 2.5e-3);
    assert_value("4Meg7", 4.7e6);
    assert_value("47p3", 47.3e-12);
    assert_value("1u2", 1.2e-6);
    assert_value("R47", 0.47);
    assert_value("2R5", 2.5);
    assert_value("27R56", 27.56);
    assert_value("470R", 470.0);
    assert_value("2200u2nnn", 2200.2e-6);
}
