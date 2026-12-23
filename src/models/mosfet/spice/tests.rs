//! Unit tests for the MOSFET SPICE parsing helpers.

use super::*;

/// [MOSFET] a numeric trailing token is the bulk node, a name is the model
///
/// **Given** the tokens "0" and "NMOS1"
/// **When** `classify_single_token` is called
/// **Then** "0" yields (Some("0"), None) and "NMOS1" yields (None, Some("NMOS1"))
///
/// **Mutation coverage**
/// - `src/models/mosfet/spice.rs` - `classify_single_token`
///   (kills every constant FnValue replacement)
///
/// **Characterization**
/// - Numeric token maps to bulk node, name token to model; both outcomes checked.
///
/// Tags: [contract,models,boundary]
#[test]
fn single_token_is_bulk_when_numeric() {
    assert_eq!(classify_single_token("0"), (Some("0"), None));
    assert_eq!(classify_single_token("NMOS1"), (None, Some("NMOS1")));
}
