use super::*;

fn create_variable(name: &str, unit: Unit, idx: usize) -> Variable {
    Variable(Arc::from(name.to_string()), unit, idx)
}

/// [VSourceBundle] Create a new voltage source bundle and verify its properties
///
/// **Given** a voltage source bundle with name "VSourceBundle1", branch current, two nodes, and voltage 5.0V
/// **When** the voltage source bundle is created
/// **Then** the name, triples count, pairs count, and voltage value are correct
///
/// **Characterization**
/// - Catches a wrong constructor field or stamp counts; oracle asserts
///   name, value and triple/pair lengths, not the stamp entries.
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

    // Then: the name, triples count, pairs count, and voltage value are correct
    assert_eq!(*vsource_bundle.name(), *"VSourceBundle1");
    assert_eq!(vsource_bundle.triples().len(), 4);
    assert_eq!(vsource_bundle.pairs().len(), 1);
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

/// [VSourceBundle] Verify the triples count for a voltage source bundle
///
/// **Given** a voltage source bundle with branch current and two nodes
/// **When** the triples matrix is generated
/// **Then** it contains 4 entries (MNA stamp for voltage source)
///
/// **Characterization**
/// - Count-only oracle: catches a collapsed MNA stamp but no wrong
///   entry values (those need an exact-array assertion).
/// Tags: [invariant,models,boundary]
#[test]
fn test_triples() {
    // Given: a voltage source bundle with branch current and two nodes
    let vsource_bundle = VSourceBundle::new(
        Arc::from("VSourceBundle3".to_string()),
        create_variable("Branch3", Unit::Ampere, 0),
        Some(create_variable("Node0", Unit::Volt, 1)),
        Some(create_variable("Node1", Unit::Volt, 2)),
        10.0,
        None,
    );

    // Then: it contains 4 entries (MNA stamp for voltage source)
    assert_eq!(vsource_bundle.triples().len(), 4);
}

/// [VSourceBundle] Verify the pairs count for a voltage source bundle
///
/// **Given** a voltage source bundle with branch current and two nodes
/// **When** the pairs (RHS contributions) are generated
/// **Then** it contains 1 entry (voltage constraint equation)
///
/// **Characterization**
/// - Count-only oracle for the RHS entry; entry content unchecked.
/// Tags: [invariant,models,boundary]
#[test]
fn test_pairs() {
    // Given: a voltage source bundle with branch current and two nodes
    let vsource_bundle = VSourceBundle::new(
        Arc::from("VSourceBundle4".to_string()),
        create_variable("Branch4", Unit::Ampere, 0),
        Some(create_variable("Node0", Unit::Volt, 1)),
        Some(create_variable("Node1", Unit::Volt, 2)),
        0.0,
        None,
    );

    // Then: it contains 1 entry (voltage constraint equation)
    assert_eq!(vsource_bundle.pairs().len(), 1);
}
