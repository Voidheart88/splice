use super::*;

fn create_variable(name: &str, unit: Unit, idx: usize) -> Variable {
    Variable(Arc::from(name.to_string()), unit, idx)
}

/// [ISourceBundle] Create a new current source bundle and verify its properties mutation coverage
///
/// **Given** a current source bundle with name "ISourceBundle1", two nodes, and current 5.0A
/// **When** the current source bundle is created
/// **Then** the name and current value are correct
///
/// **Mutation coverage**
/// - `src/models/isource.rs` — `ISourceBundle::new`
///   (kills literal substitutions; tests constructor return paths)
///
/// **Characterization**
/// - Catches wrong constructor fields; asserts name and value.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_new_isource_bundle() {
    // Given: a current source bundle with name "ISourceBundle1", two nodes, and current 5.0A
    let isource_bundle = ISourceBundle::new(
        Arc::from("ISourceBundle1"),
        Some(create_variable("Node0", Unit::Volt, 0)),
        Some(create_variable("Node1", Unit::Volt, 1)),
        5.0,
    );

    // Then: the name and current value are correct
    assert_eq!(*isource_bundle.name(), *"ISourceBundle1");
    assert_eq!(isource_bundle.value, 5.0);
}

/// [ISourceBundle] Verify the name property of a current source bundle mutation coverage
///
/// **Given** a current source bundle with name "ISourceBundle2" and current 5.0A
/// **When** the current source bundle is created
/// **Then** the name is correctly set to "ISourceBundle2"
///
/// **Mutation coverage**
/// - `src/models/isource.rs` — `ISourceBundle::new`
///   (kills literal substitutions; tests constructor return paths)
///
/// **Characterization**
/// - Only the name is asserted - a strict subset of
///   test_new_isource_bundle.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_name() {
    // Given: a current source bundle with name "ISourceBundle2" and current 5.0A
    let isource_bundle = ISourceBundle::new(
        Arc::from("ISourceBundle2"),
        Some(create_variable("Node0", Unit::Volt, 0)),
        Some(create_variable("Node1", Unit::Volt, 1)),
        5.0,
    );

    // Then: the name is correctly set to "ISourceBundle2"
    assert_eq!(*isource_bundle.name(), *"ISourceBundle2");
}

/// [SerdeISource] processing creates a current source with both terminals
///
/// **Given** a SerdeISource "I1" between "a" and "b" with 5 A
/// **When** it is processed into an element
/// **Then** the source carries the name and value, with two variables
///
/// **Characterization**
/// - Coverage test for the serde conversion; exact name/value oracle.
#[test]
fn test_serde_isource_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    let serde_isource = crate::models::isource::serde::SerdeISource {
        name: "I1".to_string(),
        node0: "a".to_string(),
        node1: "b".to_string(),
        value: 5.0,
    };
    let mut variables = Vec::new();
    let mut var_map = std::collections::HashMap::new();
    let element = serde_isource.process(&mut variables, &mut var_map);
    match element {
        Element::ISource(source) => {
            assert_eq!(&*source.name(), "I1");
            assert_eq!(source.value, 5.0);
        }
        other => panic!("expected isource, got {other:?}"),
    }
    assert_eq!(variables.len(), 2);
}
