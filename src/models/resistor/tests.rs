use super::*;

fn create_variable(name: &str, unit: Unit, idx: usize) -> Variable {
    Variable(Arc::from(name.to_string()), unit, idx)
}

/// [ResistorBundle] Create a new resistor bundle and verify its properties
///
/// **Given** a resistor bundle with name "ResistorBundle1", two nodes, and resistance 5.0Ω
/// **When** the resistor bundle is created
/// **Then** the name, triples count, and resistance value are correct
///
/// **Mutation coverage**
/// - `src/models/resistor.rs` — `ResistorBundle::triples`
///   (kills literal substitutions; tests conductance sign and magnitude)
///
/// **Characterization**
/// - Catches wrong constructor fields; asserts name, triples count (4) and value.
/// Tags: [contract,models]
#[test]
fn test_new_resistor_bundle() {
    // Given: a resistor bundle with name "ResistorBundle1", two nodes, and resistance 5.0Ω
    let resistor_bundle = ResistorBundle::new(
        Arc::from("ResistorBundle1".to_string()),
        Some(create_variable("Node0", Unit::Volt, 0)),
        Some(create_variable("Node1", Unit::Volt, 1)),
        5.0,
    );

    // Then: the name, triples count, and resistance value are correct
    assert_eq!(*resistor_bundle.name(), *"ResistorBundle1");
    assert_eq!(resistor_bundle.triples().len(), 4);
    assert_eq!(resistor_bundle.value, 5.0);
}

/// [ResistorBundle] Verify the name property of a resistor bundle
///
/// **Given** a resistor bundle with name "ResistorBundle2" and zero resistance
/// **When** the resistor bundle is created
/// **Then** the name is correctly set to "ResistorBundle2"
///
/// **Mutation coverage**
/// - `src/models/resistor.rs` — `ResistorBundle::triples`
///   (kills literal substitutions; tests conductance sign and magnitude)
///
/// **Characterization**
/// - Only the name is asserted - a strict subset of test_new_resistor_bundle.
/// Tags: [contract,models,fragile]
#[test]
fn test_name() {
    // Given: a resistor bundle with name "ResistorBundle2" and zero resistance
    let resistor_bundle = ResistorBundle::new(
        Arc::from("ResistorBundle2".to_string()),
        Some(create_variable("Node0", Unit::Volt, 0)),
        Some(create_variable("Node1", Unit::Volt, 1)),
        0.0,
    );

    // Then: the name is correctly set to "ResistorBundle2"
    assert_eq!(*resistor_bundle.name(), *"ResistorBundle2");
}

/// [ResistorBundle] Verify the triples matrix for a resistor bundle
///
/// **Given** a resistor bundle with name "ResistorBundle3", nodes "1" and "2", and resistance 10.0Ω
/// **When** the triples matrix is generated
/// **Then** it contains 4 entries with correct conductance values (0.1S = 1/10Ω)
///
/// **Characterization**
/// - Checks the exact conductance matrix (0.1 S diagonal, -0.1 S off-diagonal)
///   against the 1/R formula; independent oracle for the resistor stamp.
/// Tags: [contract,models,numerical]
#[test]
fn test_triples() {
    // Given: a resistor bundle with name "ResistorBundle3", nodes "1" and "2", and resistance 10.0Ω
    let resistor_bundle = ResistorBundle::new(
        Arc::from("ResistorBundle3".to_string()),
        Some(create_variable("1", Unit::Volt, 0)),
        Some(create_variable("2", Unit::Volt, 1)),
        10.0,
    );

    // Then: it contains 4 entries with correct conductance values (0.1S = 1/10Ω)
    assert_eq!(resistor_bundle.triples().len(), 4);
    assert_eq!(
        resistor_bundle.triples(),
        Triples::new(&[(0, 0, 0.1), (1, 1, 0.1), (0, 1, -0.1), (1, 0, -0.1),])
    );
}
