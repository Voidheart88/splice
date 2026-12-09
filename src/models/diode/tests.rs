use super::*;

/// [DiodeBundle] Create a new diode bundle and verify its properties mutation coverage
///
/// **Given** a diode bundle with name "DiodeBundle1", two nodes, and default options
/// **When** the diode bundle is created
/// **Then** the name, triples count, pairs count, and options are correct
///
/// **Mutation coverage**
/// - `src/models/diode/mod.rs` — `DiodeBundle::new`
///   (kills literal substitutions; tests constructor return paths)
#[test]
fn test_new_diode_bundle() {
    // Given: a diode bundle with name "DiodeBundle1", two nodes, and default options
    let diode_bundle = DiodeBundle::new(
        Arc::from("DiodeBundle1"),
        Some(Variable::new(Arc::from("Node0"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("Node1"), Unit::Volt, 1)),
        Some(DiodeOptions::default()),
        None, // model_name
    );

    // Then: the name, triples count, pairs count, and options are correct
    assert_eq!(*diode_bundle.name(), *"DiodeBundle1");
    assert_eq!(diode_bundle.triples(&[0.0, 0.0]).len(), 4);
    assert_eq!(diode_bundle.pairs(&[0.0, 0.0]).len(), 2);
    assert_eq!(diode_bundle.value, DiodeOptions::default());
}

/// [DiodeBundle] Verify the name property of a diode bundle mutation coverage
///
/// **Given** a diode bundle with name "DiodeBundle2" and default options
/// **When** the diode bundle is created
/// **Then** the name is correctly set to "DiodeBundle2"
///
/// **Mutation coverage**
/// - `src/models/diode/mod.rs` — `DiodeBundle::new`
///   (kills literal substitutions; tests constructor return paths)
#[test]
fn test_name() {
    // Given: a diode bundle with name "DiodeBundle2" and default options
    let diode_bundle = DiodeBundle::new(
        Arc::from("DiodeBundle2"),
        Some(Variable::new(Arc::from("Node0"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("Node1"), Unit::Volt, 1)),
        Some(DiodeOptions::default()),
        None, // model_name
    );

    // Then: the name is correctly set to "DiodeBundle2"
    assert_eq!(*diode_bundle.name(), *"DiodeBundle2");
}

/// [DiodeBundle] Verify the triples count for a diode bundle mutation coverage
///
/// **Given** a diode bundle with two nodes and default options
/// **When** the triples matrix is generated
/// **Then** it contains 4 entries (full 2x2 matrix)
///
/// **Mutation coverage**
/// - `src/models/diode/mod.rs` — `DiodeBundle::triples`
///   (kills literal substitutions; tests triples generation)
#[test]
fn test_triples() {
    // Given: a diode bundle with two nodes and default options
    let diode_bundle = DiodeBundle::new(
        Arc::from("DiodeBundle3"),
        Some(Variable::new(Arc::from("Node0"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("Node1"), Unit::Volt, 1)),
        Some(DiodeOptions::default()),
        None, // model_name
    );

    // Then: it contains 4 entries (full 2x2 matrix)
    assert_eq!(diode_bundle.triples(&[0.0, 0.0]).len(), 4);
}

/// [DiodeBundle] Verify the pairs count for a diode with both nodes connected
///
/// **Given** a diode bundle with both nodes connected and voltage [0.7, 0.0]
/// **When** the pairs (RHS contributions) are generated
/// **Then** it contains 2 entries
#[test]
fn test_pairs() {
    // Given: a diode bundle with both nodes connected and voltage [0.7, 0.0]
    let diode_bundle = DiodeBundle::new(
        Arc::from("DiodeBundle4"),
        Some(Variable::new(Arc::from("Node0"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("Node1"), Unit::Volt, 1)),
        Some(DiodeOptions::default()),
        None, // model_name
    );

    // When: the pairs (RHS contributions) are generated
    // Then: it contains 2 entries
    assert_eq!(diode_bundle.pairs(&[0.7, 0.0]).len(), 2);
}

/// [DiodeBundle] Verify pairs count when node1 is None
///
/// **Given** a diode bundle with only node0 connected
/// **When** the pairs (RHS contributions) are generated
/// **Then** it contains 1 entry (only for connected node)
#[test]
fn test_pairs2() {
    // Given: a diode bundle with only node0 connected
    let diode_bundle = DiodeBundle::new(
        Arc::from("DiodeBundle4"),
        Some(Variable::new(Arc::from("Node0"), Unit::Volt, 0)),
        None,
        Some(DiodeOptions::default()),
        None, // model_name
    );

    // When: the pairs (RHS contributions) are generated
    // Then: it contains 1 entry (only for connected node)
    assert_eq!(diode_bundle.pairs(&[0.7, 0.0]).len(), 1);
}

/// [DiodeBundle] Verify pairs count when node0 is None
///
/// **Given** a diode bundle with only node1 connected
/// **When** the pairs (RHS contributions) are generated
/// **Then** it contains 1 entry (only for connected node)
#[test]
fn test_pairs3() {
    // Given: a diode bundle with only node1 connected
    let diode_bundle = DiodeBundle::new(
        Arc::from("DiodeBundle4"),
        None,
        Some(Variable::new(Arc::from("Node0"), Unit::Volt, 0)),
        Some(DiodeOptions::default()),
        None, // model_name
    );

    // When: the pairs (RHS contributions) are generated
    // Then: it contains 1 entry (only for connected node)
    assert_eq!(diode_bundle.pairs(&[0.7, 0.0]).len(), 1);
}
