//! Subcircuit (.subckt) and X-instance integration tests

use crate::frontends::Simulation;
use crate::frontends::spice::SpiceFrontend;
use crate::models::Element;

/// Helper to create SpiceFrontend from string
fn parse_spice(code: &str) -> Result<Simulation, Box<dyn std::error::Error>> {
    let sim = SpiceFrontend::parse_spice_code(code)?;
    Ok(sim)
}

#[test]
fn test_subcircuit_definition_parsed() {
    let code = ".subckt MYAMP 1 2 3\nR1 1 2 1k\nR2 2 3 2k\n.ends MYAMP\n";

    let sim = parse_spice(code).expect("Failed to parse");

    assert_eq!(sim.subcircuits.len(), 1, "Should have one subcircuit");

    let subckt = &sim.subcircuits[0];
    assert_eq!(subckt.name, "MYAMP");
    assert_eq!(subckt.nodes, vec![1, 2, 3], "Should have 3 external nodes");
    assert_eq!(subckt.elements.len(), 2, "Should have 2 elements");
}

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

#[test]
fn test_subcircuit_mixed_elements() {
    let code = ".subckt FILTER 1 2 3\nR1 1 2 1k\nC1 2 3 10u\nL1 3 0 1m\n.ends FILTER\nX1 10 20 30 FILTER\n.op\n";

    let sim = parse_spice(code).expect("Failed to parse");

    assert_eq!(sim.elements.len(), 3);

    let mut has_resistor = false;
    let mut has_capacitor = false;
    let mut has_inductor = false;

    for elem in &sim.elements {
        match elem {
            Element::Resistor(r) => {
                has_resistor = true;
                assert!(r.name().contains("X1_R1"));
            }
            Element::Capacitor(c) => {
                has_capacitor = true;
                assert!(c.name().contains("X1_C1"));
            }
            Element::Inductor(l) => {
                has_inductor = true;
                assert!(l.name().contains("X1_L1"));
            }
            _ => {}
        }
    }

    assert!(has_resistor, "Should have resistor");
    assert!(has_capacitor, "Should have capacitor");
    assert!(has_inductor, "Should have inductor");
}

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

#[test]
fn test_subcircuit_with_parameters() {
    let code = ".subckt MYDIODE 1 2\nD1 1 2 1N4148\n.ends MYDIODE\n";

    let sim = parse_spice(code).expect("Failed to parse");

    assert_eq!(sim.subcircuits.len(), 1);
    let subckt = &sim.subcircuits[0];
    assert_eq!(subckt.elements.len(), 1);

    let elem = &subckt.elements[0];
    assert_eq!(elem.elem_type, "D");
    assert_eq!(elem.name, "D1");
    assert_eq!(elem.value, "1N4148");
}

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
