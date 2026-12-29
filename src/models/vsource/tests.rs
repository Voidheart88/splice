use super::*;

fn create_variable(name: &str, unit: Unit, idx: usize) -> Variable {
    Variable(Arc::from(name.to_string()), unit, idx)
}

/// [VSourceBundle] Create a new voltage source bundle and verify its properties
///
/// **Given** a voltage source bundle with name "VSourceBundle1", branch current, two nodes, and voltage 5.0V
/// **When** the voltage source bundle is created
/// **Then** the name and voltage value are correct
///
/// **Characterization**
/// - Catches a wrong constructor field; oracle asserts name and value.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_new_vsource_bundle() {
    // Given: a voltage source bundle with name "VSourceBundle1", branch current, two nodes, and voltage 5.0V
    let vsource_bundle = VSourceBundle::new(
        Arc::from("VSourceBundle1".to_string()),
        create_variable("Branch1", Unit::Ampere, 0),
        Some(create_variable("Node0", Unit::Volt, 1)),
        Some(create_variable("Node1", Unit::Volt, 2)),
        5.0,
        None,
    );

    // Then: the name and voltage value are correct
    assert_eq!(*vsource_bundle.name(), *"VSourceBundle1");
    assert_eq!(vsource_bundle.value(), 5.0);
}

/// [VSourceBundle] Verify the name property of a voltage source bundle
///
/// **Given** a voltage source bundle with name "VSourceBundle2" and zero voltage
/// **When** the voltage source bundle is created
/// **Then** the name is correctly set to "VSourceBundle2"
///
/// **Characterization**
/// - Only the name is asserted - a strict subset of
///   test_new_vsource_bundle; catches name mixups, nothing else.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_name() {
    // Given: a voltage source bundle with name "VSourceBundle2" and zero voltage
    let vsource_bundle = VSourceBundle::new(
        Arc::from("VSourceBundle2".to_string()),
        create_variable("Branch2", Unit::Ampere, 0),
        Some(create_variable("Node0", Unit::Volt, 1)),
        Some(create_variable("Node1", Unit::Volt, 2)),
        0.0,
        None,
    );

    // Then: the name is correctly set to "VSourceBundle2"
    assert_eq!(*vsource_bundle.name(), *"VSourceBundle2");
}

/// [VSourceBundle] the AC pairs carry the branch entry with the AC amplitude
///
/// **Given** a voltage source with branch 0, both nodes (1, 2) and AC amplitude 3.0
/// **When** `ac_pairs` is evaluated
/// **Then** the branch row carries (0, 3.0)
///
/// **Characterization**
/// - Exact AC pair entry for a two-node source with AC amplitude.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_vsource_ac_pairs() {
    let both = VSourceBundle::new(
        Arc::from("V1"),
        Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0),
        Some(Variable::new(Arc::from("p"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("n"), Unit::Volt, 2)),
        5.0,
        Some(3.0),
    );
    assert_eq!(both.ac_pairs().as_slice(), &[(0, Complex::new(3.0, 0.0))]);
}

/// [SerdeVSource] processing creates a voltage source with branch and nodes
///
/// **Given** a SerdeVSource "V1" between "a" and "b" with 5 V and AC 2
/// **When** it is processed into an element
/// **Then** the source has branch index 0, both node indices, the value, the
/// AC amplitude and three variables were created
///
/// **Characterization**
/// - Coverage test: the serde conversion had no test. It pins the branch
///   variable being created first and the AC value being forwarded.
///
/// **Characterization**
/// - Coverage test for the serde conversion; pins branch-first
///   variable creation and AC forwarding.
///
/// Tags: [contract,serde,boundary]
#[test]
fn test_serde_vsource_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    let serde_vsource = crate::models::vsource::serde::SerdeVSource {
        name: "V1".to_string(),
        node0: "a".to_string(),
        node1: "b".to_string(),
        value: 5.0,
        ac_value: Some(2.0),
    };
    let mut variables = Vec::new();
    let mut var_map = std::collections::HashMap::new();
    let element = serde_vsource.process(&mut variables, &mut var_map);
    match element {
        Element::VSource(source) => {
            assert_eq!(&*source.name(), "V1");
            assert_eq!(source.branch_idx(), 0);
            assert_eq!(source.node0_idx(), Some(1));
            assert_eq!(source.node1_idx(), Some(2));
            assert_eq!(source.value(), 5.0);
            assert_eq!(source.ac_value, Some(2.0));
        }
        other => panic!("expected vsource, got {other:?}"),
    }
    assert_eq!(variables.len(), 3);
}
