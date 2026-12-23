use crate::frontends::spice::SpiceFrontend;
use crate::models::Unit;

/// Test parsing SPICE code with .node_units directive
///
/// **Given** SPICE code with voltage source, resistor, and .node_units 1=V 2=V
/// **When** the SPICE frontend parses the code
/// **Then** nodes 1 and 2 are created with Volt unit
///
/// **Characterization**
/// - Catches a dropped .node_units directive; asserts each node's unit.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn test_node_units_parsing() {
    // Given: SPICE code with node units directive
    let spice_code = "
* Test circuit with node units
V1 0 1 5
R1 1 2 100

.node_units 1=V 2=V
";

    // When: SPICE frontend parses the code
    let result = SpiceFrontend::parse_spice_code(spice_code);
    assert!(
        result.is_ok(),
        "Failed to parse SPICE code with node units: {:?}",
        result
    );

    // Then: verify nodes have correct units
    let simulation = result.expect("parse");
    let variables = simulation.variables;

    // Find nodes 1 and 2 and check their units
    let node_1 = variables.iter().find(|v| v.name().as_ref() == "1");
    let node_2 = variables.iter().find(|v| v.name().as_ref() == "2");

    assert!(node_1.is_some(), "Node 1 not found");
    assert!(node_2.is_some(), "Node 2 not found");

    let node_1 = node_1.expect("node lookup");
    let node_2 = node_2.expect("node lookup");

    assert_eq!(node_1.unit(), Unit::Volt, "Node 1 should have Volt unit");
    assert_eq!(node_2.unit(), Unit::Volt, "Node 2 should have Volt unit");
}

/// Test parsing SPICE code with multiple unit types in .node_units
///
/// **Given** SPICE code with V, R, I sources and .node_units 1=V 2=V 3=A
/// **When** the SPICE frontend parses the code
/// **Then** nodes have correct units (Volt for 1,2 and Ampere for 3)
///
/// **Characterization**
/// - Catches unit mixups; exact Volt/Volt/Ampere per node.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn test_node_units_multiple_units() {
    // Given: SPICE code with multiple unit types
    let spice_code = "
* Test circuit with multiple unit types
V1 0 1 5
R1 1 2 100
I1 0 3 0.01

.node_units 1=V 2=V 3=A
";

    // When: SPICE frontend parses the code
    let result = SpiceFrontend::parse_spice_code(spice_code);
    assert!(
        result.is_ok(),
        "Failed to parse SPICE code with multiple units: {:?}",
        result
    );

    // Then: verify nodes have correct units
    let simulation = result.expect("parse");
    let variables = simulation.variables;

    // Find nodes and check their units
    let node_1 = variables.iter().find(|v| v.name().as_ref() == "1");
    let node_2 = variables.iter().find(|v| v.name().as_ref() == "2");
    let node_3 = variables.iter().find(|v| v.name().as_ref() == "3");

    assert!(node_1.is_some(), "Node 1 not found");
    assert!(node_2.is_some(), "Node 2 not found");
    assert!(node_3.is_some(), "Node 3 not found");

    let node_1 = node_1.expect("node lookup");
    let node_2 = node_2.expect("node lookup");
    let node_3 = node_3.expect("node lookup");

    assert_eq!(node_1.unit(), Unit::Volt, "Node 1 should have Volt unit");
    assert_eq!(node_2.unit(), Unit::Volt, "Node 2 should have Volt unit");
    assert_eq!(
        node_3.unit(),
        Unit::Ampere,
        "Node 3 should have Ampere unit"
    );
}

/// Test parsing SPICE code with unknown unit in .node_units
///
/// **Given** SPICE code with .node_units specifying unknown unit XYZ
/// **When** the SPICE frontend parses the code
/// **Then** parsing fails with an error
///
/// **Characterization**
/// - Catches an unknown unit being accepted; asserts only is_err,
///   not the error kind.
///
/// Tags: [contract,frontend,fragile]
#[test]
fn test_node_units_unknown_unit() {
    // Given: SPICE code with unknown unit
    let spice_code = "
* Test circuit with unknown unit
V1 0 1 5

.node_units 1=XYZ
";

    // When: SPICE frontend parses the code
    // Then: parsing fails
    let result = SpiceFrontend::parse_spice_code(spice_code);
    assert!(result.is_err(), "Should fail with unknown unit");
}

/// Test parsing SPICE code with non-existent node in .node_units
///
/// **Given** SPICE code with .node_units specifying node 99 that doesn't exist
/// **When** the SPICE frontend parses the code
/// **Then** parsing fails with an error
///
/// **Characterization**
/// - Catches a non-existent node being accepted silently; asserts
///   only is_err, not the error kind.
///
/// Tags: [contract,frontend,fragile]
#[test]
fn test_node_units_nonexistent_node() {
    // Given: SPICE code with non-existent node
    let spice_code = "
* Test circuit with non-existent node
V1 0 1 5

.node_units 99=V
";

    // When: SPICE frontend parses the code
    // Then: parsing fails
    let result = SpiceFrontend::parse_spice_code(spice_code);
    assert!(result.is_err(), "Should fail with non-existent node");
}
