//! Unit tests for the serde frontend types.
//FIXME: this belongs to the tests folder of frontends
use super::*;

/// [SerdeDC] the source accessor returns the stored field
///
/// **Given** a SerdeDC for "V1"
/// **When** `source` is queried
/// **Then** it returns "V1"
///
/// **Mutation coverage**
/// - `src/frontends/serde.rs` - `SerdeDC::source`
///   (kills the `""`/`"xyzzy"` FnValue replacements)
#[test]
fn dc_source_accessor_returns_the_field() {
    let dc = SerdeDC::new("V1".to_string(), 0.0, 5.0, 1.0);
    assert_eq!(dc.source(), "V1");
}

/// [SerdeAC] the fstep accessor returns the stored field
///
/// **Given** a SerdeAC with fstep 10
/// **When** `fstep` is queried
/// **Then** it returns 10
///
/// **Mutation coverage**
/// - `src/frontends/serde.rs` - `SerdeAC::fstep`
///   (kills the `0`/`1` FnValue replacements)
#[test]
fn ac_fstep_accessor_returns_the_field() {
    let ac = SerdeAC {
        fstart: 1.0,
        fstop: 1e3,
        fstep: 10,
    };
    assert_eq!(ac.fstep(), 10);
}
