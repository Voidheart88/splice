use super::*;

fn create_variable(name: &str, unit: Unit, idx: usize) -> Variable {
    Variable(Arc::from(name.to_string()), unit, idx)
}

/// [VSourceSinBundle] Create a sine voltage source and verify its properties
///
/// **Given** a sine voltage source with amplitude 1.0V, frequency 1Hz, phase 0
/// **When** the source bundle is created
/// **Then** name and parameters are correct
///
/// **Characterization**
/// - Catches wrong constructor fields; asserts name and parameters.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_new_vsource_sin_bundle() {
    // Given: a sine voltage source with amplitude 1.0V, frequency 1Hz, phase 0
    let vsource_sin_bundle = VSourceSinBundle::builder(
        Arc::from("VSourceSinBundle1".to_string()),
        create_variable("Branch1", Unit::Ampere, 0),
    )
    .nodes(
        Some(create_variable("Node0", Unit::Volt, 1)),
        Some(create_variable("Node1", Unit::Volt, 2)),
    )
    .dc_offset(0.0)
    .amplitude(1.0)
    .frequency(1.0)
    .phase(0.0)
    .build();

    // Then: name and parameters are correct
    assert_eq!(*vsource_sin_bundle.name(), *"VSourceSinBundle1");
    assert_eq!(vsource_sin_bundle.amplitude, 1.0);
    assert_eq!(vsource_sin_bundle.frequency, 1.0);
    assert_eq!(vsource_sin_bundle.phase, 0.0);
}

/// [VSourceSinBundle] Verify the name property of a sine voltage source
///
/// **Given** a sine voltage source with name "VSourceSinBundle2"
/// **When** the source bundle is created
/// **Then** the name is correctly set
///
/// **Characterization**
/// - Only the name is asserted - a strict subset of
///   test_new_vsource_sin_bundle.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_name() {
    // Given: a sine voltage source with name "VSourceSinBundle2"
    let vsource_sin_bundle = VSourceSinBundle::builder(
        Arc::from("VSourceSinBundle2".to_string()),
        create_variable("Branch2", Unit::Ampere, 0),
    )
    .nodes(
        Some(create_variable("Node0", Unit::Volt, 1)),
        Some(create_variable("Node1", Unit::Volt, 2)),
    )
    .dc_offset(0.0)
    .amplitude(1.0)
    .frequency(1.0)
    .phase(0.0)
    .build();

    // Then: the name is correctly set
    assert_eq!(*vsource_sin_bundle.name(), *"VSourceSinBundle2");
}

/// [VSourceSinBundle] accessors and the AC pair are exact
///
/// **Given** a sine source with branch 4, nodes 5 and 6, AC amplitude 2
/// **When** the accessors and `ac_pairs` are evaluated
/// **Then** the indices and the AC pair are exact
///
/// **Characterization**
/// - Constant accessors and the exact AC pair entry.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_vsource_sin_accessors_and_ac_pairs() {
    let source = VSourceSinBundle::builder(
        Arc::from("V1"),
        Variable::new(Arc::from("V1#branch"), Unit::Ampere, 4),
    )
    .nodes(
        Some(Variable::new(Arc::from("p"), Unit::Volt, 5)),
        Some(Variable::new(Arc::from("n"), Unit::Volt, 6)),
    )
    .dc_offset(0.0)
    .amplitude(1.0)
    .frequency(1.0)
    .phase(0.0)
    .ac_value(Some(2.0))
    .build();

    assert_eq!(source.branch_idx(), 4);
    assert_eq!(source.node1_idx(), Some(6));
    assert_eq!(source.ac_pairs().as_slice(), &[(4, Complex::new(2.0, 0.0))]);
}

/// [SerdeVSourceSin] processing creates a sine source with branch first
///
/// **Given** a SerdeVSourceSin "V1" with all waveform fields
/// **When** it is processed into an element
/// **Then** the branch variable comes first and every field is carried over
///
/// **Characterization**
/// - Coverage test for the serde conversion; pins branch-first variable
///   creation and exact waveform fields.
#[test]
fn test_serde_vsource_sin_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    let serde_source = crate::models::vsource_sine::serde::SerdeVSourceSin {
        name: "V1".to_string(),
        node0: "a".to_string(),
        node1: "b".to_string(),
        dc_offset: 1.0,
        amplitude: 2.0,
        frequency: 3.0,
        phase: 4.0,
        ac_value: Some(5.0),
    };
    let mut variables = Vec::new();
    let mut var_map = std::collections::HashMap::new();
    let element = serde_source.process(&mut variables, &mut var_map);
    match element {
        Element::VSourceSin(source) => {
            assert_eq!(&*source.name(), "V1");
            assert_eq!(source.branch_idx(), 0);
            assert_eq!(source.dc_offset, 1.0);
            assert_eq!(source.amplitude, 2.0);
            assert_eq!(source.frequency, 3.0);
            assert_eq!(source.phase, 4.0);
        }
        other => panic!("expected sine source, got {other:?}"),
    }
    assert_eq!(variables.len(), 3);
}
