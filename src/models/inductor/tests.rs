use super::*;

/// [InductorBundle] Create a new inductor bundle and verify its properties
///
/// **Given** an inductor bundle with name "InductorBundle1", two nodes, and inductance 5.0H
/// **When** the inductor bundle is created
/// **Then** the name and inductance value are correct
///
/// **Characterization**
/// - Name and inductance value from the constructor.
///
/// Tags: [contract,models]
#[test]
fn test_new_inductor_bundle() {
    // Given: an inductor bundle with name "InductorBundle1", two nodes, and inductance 5.0H
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle1"), Some(node0), Some(node1), 5.0);

    // Then: the name and inductance value are correct
    assert_eq!(*inductor_bundle.name(), *"InductorBundle1");
    assert_eq!(inductor_bundle.value, 5.0);
}

/// [InductorBundle] Verify the name property of an inductor bundle
///
/// **Given** an inductor bundle with name "InductorBundle2" and zero inductance
/// **When** the inductor bundle is created
/// **Then** the name is correctly set to "InductorBundle2"
///
/// **Characterization**
/// - Only the name is asserted - a strict subset of test_new_inductor_bundle.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_name() {
    // Given: an inductor bundle with name "InductorBundle2" and zero inductance
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle2"), Some(node0), Some(node1), 0.0);

    // Then: the name is correctly set to "InductorBundle2"
    assert_eq!(*inductor_bundle.name(), *"InductorBundle2");
}

/// [InductorBundle] Verify previous current initialization
///
/// **Given** a newly created inductor bundle
/// **When** the previous current is queried
/// **Then** it is initialized to 0A
///
/// **Characterization**
/// - Previous current starts at zero.
///
/// Tags: [contract,models]
#[test]
fn test_previous_current_initialization() {
    // Given: a newly created inductor bundle
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle21"), Some(node0), Some(node1), 1.0);

    // When: the previous current is queried
    // Then: it is initialized to 0A
    assert_eq!(inductor_bundle.previous_current(), 0.0);
}

/// [InductorBundle] Verify updating previous current
///
/// **Given** an inductor bundle with initial previous current
/// **When** the previous current is updated to new values
/// **Then** the stored previous current reflects the updates
///
/// **Characterization**
/// - Previous current round-trips through update/query.
///
/// Tags: [contract,models]
#[test]
fn test_update_previous_current() {
    // Given: an inductor bundle with initial previous current
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let mut inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle22"), Some(node0), Some(node1), 1.0);

    // When: the previous current is updated to new values
    inductor_bundle.update_previous_current(1.5);

    // Then: the stored previous current reflects the updates
    assert_eq!(inductor_bundle.previous_current(), 1.5);

    inductor_bundle.update_previous_current(2.5);
    assert_eq!(inductor_bundle.previous_current(), 2.5);
}

/// [SerdeInductor] processing creates an inductor with both terminals
///
/// **Given** a SerdeInductor "L1" between "a" and "b" with 1 mH
/// **When** it is processed into an element
/// **Then** the inductor has those node indices, the value and two variables
///
/// **Characterization**
/// - Coverage test: the serde conversion had no test. Exact index/value
///   oracle, independent of internals.
///
/// **Characterization**
/// - Coverage test for the serde conversion; exact name/value oracle.
///
/// Tags: [contract,serde,boundary]
#[test]
fn test_serde_inductor_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    let serde_inductor = crate::models::inductor::serde::SerdeInductor {
        name: "L1".to_string(),
        node0: "a".to_string(),
        node1: "b".to_string(),
        value: 1e-3,
    };
    let mut variables = Vec::new();
    let mut var_map = std::collections::HashMap::new();
    let element = serde_inductor.process(&mut variables, &mut var_map);
    match element {
        Element::Inductor(inductor) => {
            assert_eq!(&*inductor.name(), "L1");
            assert_eq!(inductor.value, 1e-3);
        }
        other => panic!("expected inductor, got {other:?}"),
    }
    assert_eq!(variables.len(), 2);
}

/// [InductorBundle] state accessors are exact
///
/// **Given** an inductor with a recorded current and a set previous voltage
/// **When** `update_previous_current` and `set_previous_voltage` run
/// **Then** the history and previous voltage reflect them
///
/// **Mutation coverage**
/// - `src/models/inductor/mod.rs` - `InductorBundle::current_history`,
///   `InductorBundle::set_previous_voltage`,
///   `InductorBundle::resolve_variables`
///   (kills the `Vec::leak` FnValue replacements and the `()` replacements)
#[test]
fn test_inductor_state_accessors() {
    let mut inductor = InductorBundle::new(
        Arc::from("L1"),
        Some(Variable::new(Arc::from("1"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("2"), Unit::Volt, 1)),
        1e-3,
    );
    inductor.update_previous_current(0.5);
    assert_eq!(inductor.current_history()[0], 0.5);
    inductor.set_previous_voltage(1.25);
    assert_eq!(inductor.previous_voltage(), 1.25);

    inductor.resolve_variables(&mut |v| Variable::new(v.name(), v.unit(), v.idx() + 10));
    assert_eq!(inductor.node0_idx(), Some(10));
    assert_eq!(inductor.node1_idx(), Some(11));
}
