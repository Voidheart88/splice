use super::bjt0::BJTACParams;
use super::bjt1::Bjt1Options;
use super::*;
use crate::models::{Unit, Variable};
use crate::spot::Numeric;

use std::sync::Arc;

fn var(name: &str, idx: usize) -> Variable {
    Variable::new(Arc::from(name.to_string()), Unit::Volt, idx)
}

/// [Bjt0Bundle] Create a BJT and verify its properties mutation coverage
///
/// **Given** a BJT with name "BJT0", three terminals (base, collector, emitter), and no custom options
/// **When** the BJT bundle is created
/// **Then** the name, terminal indices, and default options are correct
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt0.rs` — `Bjt0Bundle::new`
///   (kills literal substitutions; tests constructor return paths)
#[test]
fn test_bjt0_new_and_properties() {
    // Given: a BJT with name "BJT0", three terminals (base, collector, emitter), and no custom options
    let bjt = Bjt0Bundle::new(
        Arc::from("BJT0".to_string()),
        Some(var("Base", 0)),
        Some(var("Collector", 1)),
        Some(var("Emitter", 2)),
        None,
    );

    // Then: the name, terminal indices, and default options are correct
    assert_eq!(*bjt.name(), *"BJT0");
    assert_eq!(bjt.base().unwrap().idx(), 0);
    assert_eq!(bjt.collector().unwrap().idx(), 1);
    assert_eq!(bjt.emitter().unwrap().idx(), 2);
    // default options
    let opts = bjt.options();
    assert_eq!(opts.is, 1e-14);
    assert_eq!(opts.n, 1.0);
    assert_eq!(opts.beta, 100.0);
}

/// [Bjt1Bundle] Verify BJT1 delegates to BJT0
///
/// **Given** a BJT1 with custom options (is=2e-14, n=2.0, beta=150.0)
/// **When** the BJT1 bundle is created and inner properties are accessed
/// **Then** the options, name, and terminal indices are correctly delegated
#[test]
fn test_bjt1_delegates_to_bjt0() {
    // Given: a BJT1 with custom options (is=2e-14, n=2.0, beta=150.0, va=100.0)
    let opts = Bjt1Options {
        is: 2e-14,
        n: 2.0,
        beta: 150.0,
        va: 100.0,
    };
    let bjt1 = Bjt1Bundle::new(
        Arc::from("BJT1".to_string()),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        Some(opts.clone()),
    );

    // Then: the options, name, and terminal indices are correctly delegated
    // inner should have matching options
    let inner_opts = bjt1.inner().options();
    assert_eq!(inner_opts.is, opts.is);
    assert_eq!(inner_opts.n, opts.n);
    assert_eq!(inner_opts.beta, opts.beta);
    // name forwards
    assert_eq!(*bjt1.name(), *"BJT1");
    // indices forward
    assert_eq!(bjt1.b_idx().unwrap(), 0);
    assert_eq!(bjt1.c_idx().unwrap(), 1);
    assert_eq!(bjt1.e_idx().unwrap(), 2);
}

/// [Bjt0Bundle] Verify triples structure for a BJT
///
/// **Given** a BJT with three terminals (base, collector, emitter)
/// **When** the triples matrix is generated for a 3-terminal device
/// **Then** it contains 9 entries (full 3x3 Jacobian)
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt0.rs` — `Bjt0Bundle::triples`
///   (kills literal substitutions; tests triples generation paths)
#[test]
fn test_bjt0_triples_structure() {
    // Given: a BJT with three terminals (base, collector, emitter)
    let bjt = Bjt0Bundle::new(
        Arc::from("BJT0".to_string()),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        None,
    );

    // When: the triples matrix is generated for a 3-terminal device
    let triples = bjt.triples(&[0.0, 0.0, 0.0]);

    // Then: it contains 9 entries (full 3x3 Jacobian)
    assert_eq!(triples.len(), 9);
}

/// [Bjt1Bundle] Verify BJT1 triples match BJT0 triples mutation coverage
///
/// **Given** a BJT1 and its inner BJT0 with identical configuration
/// **When** triples are generated for both at zero bias
/// **Then** the triples matrices are identical
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt0.rs` — `Bjt0Bundle::triples`
///   (kills literal substitutions; tests triples generation equivalence)
#[test]
fn test_bjt1_triples_matches_bjt0() {
    // Given: a BJT1 and its inner BJT0 with identical configuration
    let opts = Bjt1Options {
        is: 1e-14,
        n: 1.0,
        beta: 100.0,
        va: 100.0,
    };
    let bjt1 = Bjt1Bundle::new(
        Arc::from("BJT1".to_string()),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        Some(opts),
    );

    // When: triples are generated for both at zero bias
    let triples1 = bjt1.triples(&[0.0, 0.0, 0.0]);
    let bjt0 = bjt1.inner();
    let triples0 = bjt0.triples(&[0.0, 0.0, 0.0]);

    // Then: the triples matrices are identical
    assert_eq!(triples1, triples0);
}

/// [Bjt0Bundle] Verify AC mode small-signal parameters computation
///
/// **Given** a BJT with known operating point (i_c=1mA, i_b=10uA)
/// **When** small_signal_params is called
/// **Then** gm, gpi, and go are computed correctly
#[test]
fn test_bjt0_small_signal_params() {
    // Given: a BJT with known operating point
    let bjt = Bjt0Bundle::new(
        Arc::from("BJT0".to_string()),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        None,
    );

    // When: small_signal_params is called with i_c=1mA, i_b=10uA
    let i_c = 1e-3;
    let i_b = 10e-6;
    let params = bjt.small_signal_params(0.7, 5.0, i_c, i_b);

    // Then: gm, gpi, and go are computed correctly
    // gm = i_c / VT = 1e-3 / 0.026 ≈ 38.46 mS
    // gpi = i_b / VT = 10e-6 / 0.026 ≈ 384.6 uS
    // go = i_c / VA = 1e-3 / 100 = 10 uS
    const VT: Numeric = 0.026;
    let expected_gm = i_c / VT;
    let expected_gpi = i_b / VT;
    let expected_go = i_c / 100.0; // default early_voltage

    assert!((params.gm - expected_gm).abs() < 1e-6);
    assert!((params.gpi - expected_gpi).abs() < 1e-9);
    assert!((params.go - expected_go).abs() < 1e-9);
}

/// [Bjt0Bundle] Verify AC mode triples
///
/// **Given** a BJT in AC mode with known small-signal parameters
/// **When** triples is called
/// **Then** the hybrid-π model triples are returned
#[test]
fn test_bjt0_ac_mode_triples() {
    // Given: a BJT in AC mode
    let mut bjt = Bjt0Bundle::new(
        Arc::from("BJT0".to_string()),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        None,
    );

    let ac_params = BJTACParams {
        gm: 0.04,   // 40 mS
        gpi: 0.001, // 1 mS
        go: 0.0001, // 0.1 mS
    };
    bjt.set_ac_mode(ac_params);

    // When: triples is called
    let triples = bjt.triples(&[0.0, 0.0, 0.0]);

    // Then: the hybrid-π model triples are returned (12 entries for full 3-terminal AC model)
    // Base-emitter: 4 entries (symmetric conductance)
    // Collector-emitter: 4 entries (symmetric conductance)
    // VCCS: 4 entries
    assert_eq!(triples.len(), 12);
    assert!(bjt.is_in_ac_mode());

    // Clear AC mode and verify
    bjt.clear_ac_mode();
    assert!(!bjt.is_in_ac_mode());
}

/// [Bjt0Bundle] Verify AC mode is not active by default
///
/// **Given** a newly created BJT
/// **When** is_in_ac_mode is called
/// **Then** it returns false
#[test]
fn test_bjt0_default_not_ac_mode() {
    // Given: a newly created BJT
    let bjt = Bjt0Bundle::new(
        Arc::from("BJT0".to_string()),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        None,
    );

    // When: is_in_ac_mode is called
    // Then: it returns false
    assert!(!bjt.is_in_ac_mode());
}
