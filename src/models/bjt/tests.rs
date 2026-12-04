use super::bjt1::Bjt1Options;
use super::*;
use crate::models::{Unit, Variable};

use std::sync::Arc;

fn var(name: &str, idx: usize) -> Variable {
    Variable::new(Arc::from(name.to_string()), Unit::Volt, idx)
}

/// [Bjt0Bundle] Create a BJT and verify its properties
///
/// **Given** a BJT with name "BJT0", three terminals (base, collector, emitter), and no custom options
/// **When** the BJT bundle is created
/// **Then** the name, terminal indices, and default options are correct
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
    // Given: a BJT1 with custom options (is=2e-14, n=2.0, beta=150.0)
    let opts = Bjt1Options {
        is: 2e-14,
        n: 2.0,
        beta: 150.0,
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

/// [Bjt1Bundle] Verify BJT1 triples match BJT0 triples
///
/// **Given** a BJT1 and its inner BJT0 with identical configuration
/// **When** triples are generated for both at zero bias
/// **Then** the triples matrices are identical
#[test]
fn test_bjt1_triples_matches_bjt0() {
    // Given: a BJT1 and its inner BJT0 with identical configuration
    let opts = Bjt1Options {
        is: 1e-14,
        n: 1.0,
        beta: 100.0,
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
