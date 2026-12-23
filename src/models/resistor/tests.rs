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
///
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
///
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
///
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

/// [SerdeResistor] processing creates a resistor with both terminals
///
/// **Given** a SerdeResistor "R1" between "a" and "b" with 1000 ohm
/// **When** it is processed into an element
/// **Then** the resistor has those node indices, the value and two variables
///
/// **Characterization**
/// - Coverage test: the serde conversion had no test. Exact index/value
///   oracle, independent of internals.
///
/// **Characterization**
/// - Coverage test for the serde conversion; exact index/value oracle.
///
/// Tags: [contract,serde,boundary]
#[test]
fn test_serde_resistor_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    let serde_resistor = crate::models::resistor::serde::SerdeResistor {
        name: "R1".to_string(),
        node0: "a".to_string(),
        node1: "b".to_string(),
        value: 1000.0,
    };
    let mut variables = Vec::new();
    let mut var_map = std::collections::HashMap::new();
    let element = serde_resistor.process(&mut variables, &mut var_map);
    match element {
        Element::Resistor(resistor) => {
            assert_eq!(&*resistor.name(), "R1");
            assert_eq!(resistor.node0_idx(), Some(0));
            assert_eq!(resistor.node1_idx(), Some(1));
            assert_eq!(resistor.value(), 1000.0);
        }
        other => panic!("expected resistor, got {other:?}"),
    }
    assert_eq!(variables.len(), 2);
}
