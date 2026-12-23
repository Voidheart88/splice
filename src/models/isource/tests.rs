use super::*;

fn create_variable(name: &str, unit: Unit, idx: usize) -> Variable {
    Variable(Arc::from(name.to_string()), unit, idx)
}

/// [ISourceBundle] Create a new current source bundle and verify its properties mutation coverage
///
/// **Given** a current source bundle with name "ISourceBundle1", two nodes, and current 5.0A
/// **When** the current source bundle is created
/// **Then** the name, pairs count, and current value are correct
///
/// **Mutation coverage**
/// - `src/models/isource.rs` — `ISourceBundle::new`
///   (kills literal substitutions; tests constructor return paths)
///
/// **Characterization**
/// - Catches wrong constructor fields; asserts name, value and pair count.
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

    // Then: the name, pairs count, and current value are correct
    assert_eq!(*isource_bundle.name(), *"ISourceBundle1");
    assert_eq!(isource_bundle.pairs().len(), 2);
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

/// [ISourceBundle] Verify pairs for a current source with both nodes connected mutation coverage
///
/// **Given** a current source bundle with both nodes connected and current 5.0A
/// **When** the pairs (RHS contributions) are generated
/// **Then** it contains 2 entries with correct current directions (-5.0A at node0, +5.0A at node1)
///
/// **Mutation coverage**
/// - `src/models/isource.rs` — `ISourceBundle::pairs`
///   (kills literal substitutions; tests pairs generation)
///
/// **Characterization**
/// - Catches wrong current direction or node order; asserts the exact
///   (-5 at node0, +5 at node1) entries.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_pairs_with_both_nodes() {
    // Given: a current source bundle with both nodes connected and current 5.0A
    let isource_bundle = ISourceBundle::new(
        Arc::from("ISourceBundle"),
        Some(create_variable("Node0", Unit::Volt, 0)),
        Some(create_variable("Node1", Unit::Volt, 1)),
        5.0,
    );

    // When: the pairs (RHS contributions) are generated
    let pairs = isource_bundle.pairs();

    // Then: it contains 2 entries with correct current directions (-5.0A at node0, +5.0A at node1)
    assert_eq!(pairs.len(), 2);
    assert_eq!(pairs[0], (0, -5.0));
    assert_eq!(pairs[1], (1, 5.0));
}

/// [ISourceBundle] Verify pairs count when only one node is connected
///
/// **Given** a current source bundle with only one node connected
/// **When** the pairs (RHS contributions) are generated
/// **Then** it contains 1 entry (only for connected node)
///
/// **Characterization**
/// - Count-only oracle for the single-node case; entry content unchecked.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_pairs_with_one_node() {
    // Given: a current source bundle with only one node connected
    let isource_bundle = ISourceBundle::new(
        Arc::from("ISourceBundle"),
        Some(create_variable("Node1", Unit::Volt, 0)),
        None,
        5.0,
    );

    // When: the pairs (RHS contributions) are generated
    let pairs = isource_bundle.pairs();

    // Then: it contains 1 entry (only for connected node)
    assert_eq!(pairs.len(), 1);
}

/// [ISourceBundle] Verify pairs count when no nodes are connected
///
/// **Given** a current source bundle with no nodes connected
/// **When** the pairs (RHS contributions) are generated
/// **Then** it contains 0 entries (no contributions)
///
/// **Characterization**
/// - Catches a contribution from a floating source; count-0 oracle.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_pairs_with_no_nodes() {
    // Given: a current source bundle with no nodes connected
    let isource_bundle = ISourceBundle::new(Arc::from("ISourceBundle"), None, None, 5.0);

    // When: the pairs (RHS contributions) are generated
    let pairs = isource_bundle.pairs();

    // Then: it contains 0 entries (no contributions)
    assert_eq!(pairs.len(), 0);
}

/// [ISourceBundle] the single-node pair keeps the KCL sign
///
/// **Given** a 5 A source with only node0 connected, then only node1
/// **When** `pairs` is generated
/// **Then** node0 gets -5 A and node1 gets +5 A
///
/// **Mutation coverage**
/// - `src/models/isource/constant.rs` - `ISourceBundle::pairs`
///   (kills the `-` deletion on the node0 arm)
///
/// **Characterization**
/// - Catches a dropped KCL sign on the single-node arms; exact pairs.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_pairs_single_node_signs() {
    let node0_only = ISourceBundle::new(
        Arc::from("I1"),
        Some(create_variable("n", Unit::Volt, 0)),
        None,
        5.0,
    );
    assert_eq!(node0_only.pairs().as_slice(), &[(0, -5.0)]);

    let node1_only = ISourceBundle::new(
        Arc::from("I1"),
        None,
        Some(create_variable("n", Unit::Volt, 1)),
        5.0,
    );
    assert_eq!(node1_only.pairs().as_slice(), &[(1, 5.0)]);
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
