//! Tests for SPICE utility functions

use crate::models::spice_utils::{
    parse_spice_value, parse_spice_value_or_default,
    validate_token_count, validate_min_token_count,
};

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
