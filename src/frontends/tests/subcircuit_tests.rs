//! Subcircuit (.subckt) and X-instance integration tests

use crate::frontends::Simulation;
use crate::frontends::spice::SpiceFrontend;
use crate::models::Element;

/// Helper to create SpiceFrontend from string
fn parse_spice(code: &str) -> Result<Simulation, Box<dyn std::error::Error>> {
    let sim = SpiceFrontend::parse_spice_code(code)?;
    Ok(sim)
}

/// [Subcircuit parsing] Named pins map onto the instance nodes
///
/// **Given** a subcircuit with named pins `a b` and an `X1 1 2 DIV` instance
/// **When** the SPICE frontend parses the deck
/// **Then** the inner resistor connects nodes 1 and 2 (named pins are not dropped)
///
/// **Characterization**
/// - Named pins must map onto instance nodes; checks the expanded element and node 2.
///
/// Tags: [contract,frontend]
#[test]
fn test_x_instance_named_pins() {
    // Given: a subcircuit with named pins and an instance
    let code = ".subckt DIV a b\nR1 a b 1k\n.ends DIV\nV1 1 0 1\nX1 1 2 DIV\nR2 2 0 1k\n.op\n";

    // When: the deck is parsed
    let sim = parse_spice(code).expect("Failed to parse");

    // Then: the inner resistor is instantiated and both nodes exist
    assert_eq!(sim.elements.len(), 3, "V1, X1_R1 and R2");
    assert!(
        sim.elements
            .iter()
            .any(|e| matches!(e, Element::Resistor(r) if r.name().contains("X1_R1"))),
        "inner resistor instantiated"
    );
    assert!(
        sim.variables.iter().any(|v| v.name().as_ref() == "2"),
        "instance node 2 is part of the circuit"
    );
}

/// [Subcircuit parsing] A subcircuit may be defined after its use
///
/// **Given** an `X1` instance before the `.subckt` definition
/// **When** the SPICE frontend parses the deck
/// **Then** the instance is expanded (definitions are collected first)
///
/// **Characterization**
/// - Definitions are collected first, so a use before .subckt still expands.
///
/// Tags: [contract,frontend]
#[test]
fn test_x_instance_before_definition() {
    // Given: the instance comes first
    let code = "X1 1 2 MYR\n.subckt MYR a b\nR1 a b 1k\n.ends MYR\nV1 1 0 1\n.op\n";

    // When: the deck is parsed
    let sim = parse_spice(code).expect("Failed to parse");

    // Then: the instance is expanded
    assert_eq!(sim.elements.len(), 2, "V1 and X1_R1");
}

/// [Subcircuit parsing] An X line does not swallow the following line
///
/// **Given** an `X1` line directly followed by an `R2` element
/// **When** the SPICE frontend parses the deck
/// **Then** both are processed (the X rule ends at the line break)
///
/// **Characterization**
/// - The X rule must end at the line break; the following R2 must survive.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn test_x_instance_line_boundary() {
    // Given: an X line directly followed by a resistor
    let code = ".subckt MYR a b\nR1 a b 1k\n.ends MYR\nV1 1 0 1\nX1 1 2 MYR\nR2 2 0 1k\n.op\n";

    // When: the deck is parsed
    let sim = parse_spice(code).expect("Failed to parse");

    // Then: the resistor after the X line is kept
    assert_eq!(sim.elements.len(), 3, "V1, X1_R1 and R2");
    assert!(
        sim.elements
            .iter()
            .any(|e| matches!(e, Element::Resistor(r) if r.name().as_ref() == "R2")),
        "R2 after the X line survives"
    );
}

/// [Subcircuit parsing] The definition is recorded with its external nodes
///
/// **Given** a `.subckt MYAMP 1 2 3` definition containing two resistors
/// **When** the SPICE frontend parses the deck
/// **Then** one subcircuit named MYAMP with external nodes [1, 2, 3] and two elements is stored
///
/// **Characterization**
/// - Checks stored name, external node order and inner element count.
///
/// Tags: [contract,frontend]
#[test]
fn test_subcircuit_definition_parsed() {
    let code = ".subckt MYAMP 1 2 3\nR1 1 2 1k\nR2 2 3 2k\n.ends MYAMP\n";

    let sim = parse_spice(code).expect("Failed to parse");

    assert_eq!(sim.subcircuits.len(), 1, "Should have one subcircuit");

    let subckt = &sim.subcircuits[0];
    assert_eq!(subckt.name, "MYAMP");
    let pin_names: Vec<&str> = subckt.nodes.iter().map(|node| node.as_ref()).collect();
    assert_eq!(pin_names, ["1", "2", "3"], "Should have 3 external nodes");
    assert_eq!(subckt.elements.len(), 2, "Should have 2 elements");
}

/// [Subcircuit parsing] An X instance expands into the inner element
///
/// **Given** a subcircuit MYR holding a 1k resistor and an `X1 10 20 MYR` instance
/// **When** the SPICE frontend parses the deck
/// **Then** one resistor named X1_R1 with 1k is instantiated
///
/// **Characterization**
/// - Checks the expanded resistor keeps the name prefix and the 1k value.
///
/// Tags: [contract,frontend]
#[test]
fn test_x_instance_instantiation_resistor() {
    let code = ".subckt MYR 1 2\nR1 1 2 1k\n.ends MYR\nX1 10 20 MYR\n.op\n";

    let sim = parse_spice(code).expect("Failed to parse");

    assert_eq!(sim.subcircuits.len(), 1);
    assert_eq!(sim.elements.len(), 1, "Should have 1 instantiated element");

    match &sim.elements[0] {
        Element::Resistor(r) => {
            assert!(r.name().contains("X1_R1"), "Name should contain X1_R1");
            assert_eq!(r.value(), 1000.0, "Resistance should be 1k");
        }
        _ => panic!("Expected Resistor"),
    }
}

/// [Subcircuit parsing] Multiple X instances all expand
///
/// **Given** three X instances of the same one-resistor subcircuit
/// **When** the SPICE frontend parses the deck (after a three-plain-resistor control)
/// **Then** three resistor elements are instantiated
///
/// **Characterization**
/// - Control parse of plain resistors, then three X instances must all expand; catches only-first-instance bugs.
///
/// Tags: [contract,frontend]
#[test]
fn test_multiple_x_instances() {
    // First test with regular resistors to verify multi-element parsing works
    let code_resistors = "R1 1 2 1k\nR2 2 3 2k\nR3 3 4 3k\n.op\n";
    let sim_r = parse_spice(code_resistors).expect("Failed to parse resistors");
    assert_eq!(sim_r.elements.len(), 3, "Should parse 3 resistors");

    let code =
        ".subckt MYR 1 2\nR1 1 2 1k\n.ends MYR\nX1 10 20 MYR\nX2 30 40 MYR\nX3 50 60 MYR\n.op\n";

    let sim = parse_spice(code).expect("Failed to parse");

    assert_eq!(sim.elements.len(), 3, "Should have 3 instantiated elements");

    let resistor_count = sim
        .elements
        .iter()
        .filter(|e| matches!(e, Element::Resistor(_)))
        .count();
    assert_eq!(resistor_count, 3, "All should be resistors");
}

/// [Subcircuit parsing] A capacitor expands from an X instance
///
/// **Given** a subcircuit MYC holding a 10u capacitor and one instance
/// **When** the SPICE frontend parses the deck
/// **Then** one capacitor named X1_C1 with a positive value is instantiated
///
/// **Characterization**
/// - Capacitor expansion keeps the X1_C1 name and a positive value; the 10u magnitude is not checked.
///
/// Tags: [contract,frontend,fragile]
#[test]
fn test_subcircuit_with_capacitor() {
    let code = ".subckt MYC 1 2\nC1 1 2 10u\n.ends MYC\nX1 100 200 MYC\n.op\n";

    let sim = parse_spice(code).expect("Failed to parse");

    assert_eq!(sim.elements.len(), 1);

    match &sim.elements[0] {
        Element::Capacitor(c) => {
            assert!(c.name().contains("X1_C1"));
            assert!(c.value > 0.0, "Capacitance should be positive");
        }
        _ => panic!("Expected Capacitor"),
    }
}

/// [Subcircuit parsing] An inductor expands from an X instance
///
/// **Given** a subcircuit MYL holding a 1m inductor and one instance
/// **When** the SPICE frontend parses the deck
/// **Then** one inductor named X1_L1 with a positive value is instantiated
///
/// **Characterization**
/// - Inductor expansion keeps the X1_L1 name and a positive value; the 1m magnitude is not checked.
///
/// Tags: [contract,frontend,fragile]
#[test]
fn test_subcircuit_with_inductor() {
    let code = ".subckt MYL 1 2\nL1 1 2 1m\n.ends MYL\nX1 100 200 MYL\n.op\n";

    let sim = parse_spice(code).expect("Failed to parse");

    assert_eq!(sim.elements.len(), 1);

    match &sim.elements[0] {
        Element::Inductor(l) => {
            assert!(l.name().contains("X1_L1"));
            assert!(l.value > 0.0, "Inductance should be positive");
        }
        _ => panic!("Expected Inductor"),
    }
}

/// [Subcircuit parsing] Mixed element types expand with instance prefixes
///
/// **Given** a FILTER subcircuit with one resistor, capacitor and inductor and one instance
/// **When** the SPICE frontend parses the deck
/// **Then** X1_R1, X1_C1 and X1_L1 all appear as elements
///
/// **Characterization**
/// - All three element kinds must expand with instance prefixes.
///
/// Tags: [contract,frontend]
#[test]
fn test_subcircuit_mixed_elements() {
    let code = ".subckt FILTER 1 2 3\nR1 1 2 1k\nC1 2 3 10u\nL1 3 0 1m\n.ends FILTER\nX1 10 20 30 FILTER\n.op\n";

    let sim = parse_spice(code).expect("Failed to parse");

    assert_eq!(sim.elements.len(), 3);

    let names: Vec<String> = sim
        .elements
        .iter()
        .map(|elem| match elem {
            Element::Resistor(r) => r.name().to_string(),
            Element::Capacitor(c) => c.name().to_string(),
            Element::Inductor(l) => l.name().to_string(),
            _ => String::new(),
        })
        .collect();

    assert!(
        names.iter().any(|n| n.contains("X1_R1")),
        "Should have resistor X1_R1"
    );
    assert!(
        names.iter().any(|n| n.contains("X1_C1")),
        "Should have capacitor X1_C1"
    );
    assert!(
        names.iter().any(|n| n.contains("X1_L1")),
        "Should have inductor X1_L1"
    );
}

/// [Subcircuit parsing] Expanded element names are unique per instance
///
/// **Given** two X instances of the same one-resistor subcircuit
/// **When** the SPICE frontend parses the deck
/// **Then** the two expanded resistors carry distinct names
///
/// **Characterization**
/// - Expanded names from different instances must be distinct; catches a shared-name bug.
///
/// Tags: [invariant,frontend]
#[test]
fn test_subcircuit_internal_nodes_unique() {
    let code = ".subckt MYR 1 2\nR1 1 2 1k\n.ends MYR\nX1 10 20 MYR\nX2 30 40 MYR\n.op\n";

    let sim = parse_spice(code).expect("Failed to parse");

    let names: Vec<String> = sim
        .elements
        .iter()
        .filter_map(|e| match e {
            Element::Resistor(r) => Some(r.name().to_string()),
            _ => None,
        })
        .collect();

    assert_eq!(names.len(), 2);
    assert_ne!(names[0], names[1], "Element names should be unique");
}

/// [Subcircuit parsing] A grounded inner node is accepted
///
/// **Given** a subcircuit whose resistor connects external node 1 to ground, and one instance
/// **When** the SPICE frontend parses the deck
/// **Then** one resistor named X1_R1 is instantiated
///
/// **Characterization**
/// - Grounded inner node must be accepted; checks the expanded resistor exists.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn test_subcircuit_ground_connection() {
    let code = ".subckt TOGND 1\nR1 1 0 1k\n.ends TOGND\nX1 10 TOGND\n.op\n";

    let sim = parse_spice(code).expect("Failed to parse");

    assert_eq!(sim.elements.len(), 1);

    match &sim.elements[0] {
        Element::Resistor(r) => {
            assert!(r.name().contains("X1_R1"));
        }
        _ => panic!("Expected Resistor"),
    }
}

/// [Subcircuit parsing] A model name inside a subcircuit is preserved
///
/// **Given** a `.subckt MYDIODE` containing `D1 1 2 1N4148` (never instantiated)
/// **When** the SPICE frontend parses the deck
/// **Then** the stored subcircuit element keeps type D, name D1 and value 1N4148
///
/// **Characterization**
/// - A model name inside an uninstantiated subcircuit must be stored verbatim (type, name, value).
///
/// Tags: [contract,frontend]
#[test]
fn test_subcircuit_with_parameters() {
    let code = ".subckt MYDIODE 1 2\nD1 1 2 1N4148\n.ends MYDIODE\n";

    let sim = parse_spice(code).expect("Failed to parse");

    assert_eq!(sim.subcircuits.len(), 1);
    let subckt = &sim.subcircuits[0];
    assert_eq!(subckt.elements.len(), 1);

    let elem = &subckt.elements[0];
    assert_eq!(elem.elem_type.as_ref(), "D");
    assert_eq!(elem.name.as_ref(), "D1");
    assert_eq!(elem.value.as_ref(), "1N4148");
}

/// [Subcircuit parsing] An RC network expands into all four elements
///
/// **Given** an RCLOW subcircuit with two resistors and two capacitors, and one instance
/// **When** the SPICE frontend parses the deck
/// **Then** two resistors and two capacitors are instantiated
///
/// **Characterization**
/// - Counts two resistors and two capacitors from one instantiation; catches dropped inner elements.
///
/// Tags: [contract,frontend]
#[test]
fn test_subcircuit_complex_rc_network() {
    let code = ".subckt RCLOW 1 2 3\nR1 1 2 1k\nR2 2 3 2k\nC1 2 3 100n\nC2 3 0 1u\n.ends RCLOW\nX1 10 20 30 RCLOW\n.op\n";

    let sim = parse_spice(code).expect("Failed to parse");

    assert_eq!(sim.elements.len(), 4);

    let resistor_count = sim
        .elements
        .iter()
        .filter(|e| matches!(e, Element::Resistor(_)))
        .count();
    let capacitor_count = sim
        .elements
        .iter()
        .filter(|e| matches!(e, Element::Capacitor(_)))
        .count();

    assert_eq!(resistor_count, 2, "Should have 2 resistors");
    assert_eq!(capacitor_count, 2, "Should have 2 capacitors");
}

/// [Subcircuit parsing] A defined-but-unused subcircuit does not expand
///
/// **Given** an UNUSED subcircuit definition and a plain `R99 10 20 5k`
/// **When** the SPICE frontend parses the deck
/// **Then** the subcircuit is recorded but the only element is R99 with 5k
///
/// **Characterization**
/// - A defined-but-unused subcircuit must be recorded without expanding; R99 stays the only element.
///
/// Tags: [contract,frontend]
#[test]
fn test_subcircuit_no_instantiation() {
    let code = ".subckt UNUSED 1 2\nR1 1 2 1k\n.ends UNUSED\nR99 10 20 5k\n.op\n";

    let sim = parse_spice(code).expect("Failed to parse");

    assert_eq!(sim.subcircuits.len(), 1);
    assert_eq!(sim.elements.len(), 1);

    match &sim.elements[0] {
        Element::Resistor(r) => {
            assert_eq!(r.name().as_ref(), "R99");
            assert_eq!(r.value(), 5000.0);
        }
        _ => panic!("Expected Resistor R99"),
    }
}

/// Every element kind inside a subcircuit is expanded
///
/// **Given** a subcircuit containing R, V, I, D, Q and M elements
/// **When** it is instantiated and the deck parsed
/// **Then** each element kind appears in the expanded simulation
///
/// **Mutation coverage**
/// - `src/frontends/spice.rs` - `SpiceFrontend::build_subckt_element`
///   (kills the "R", "V", "I", "D", "Q" and "M" match-arm deletions)
#[test]
fn test_subcircuit_expands_every_element_kind() {
    use crate::frontends::Element;

    let netlist = "\
.subckt BLK a b
R1 a b 1k
V1 a 0 1
I1 b 0 1
D1 a b DMOD
Q1 a b 0 QNPN
M1 a b 0 0 NMOSMOD
.ends BLK
X1 1 2 BLK
.model DMOD D (is=1e-14 n=1)
.model QNPN NPN (bf=100)
.model NMOSMOD NMOS (vto=1.0 kp=100u)
.op
";
    let simulation =
        crate::frontends::create_simulation_from_spice(netlist).expect("parse");
    let has = |predicate: fn(&Element) -> bool| simulation.elements.iter().any(predicate);
    assert!(has(|element| matches!(element, Element::Resistor(_))), "R");
    assert!(has(|element| matches!(element, Element::VSource(_))), "V");
    assert!(has(|element| matches!(element, Element::ISource(_))), "I");
    assert!(has(|element| matches!(element, Element::Diode(_))), "D");
    assert!(has(|element| matches!(element, Element::Bjt0(_))), "Q");
    assert!(has(|element| matches!(element, Element::Mos0(_))), "M");
}
