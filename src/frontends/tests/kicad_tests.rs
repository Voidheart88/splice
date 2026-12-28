use super::super::Frontend;
use super::super::kicad::KicadFrontend;
use crate::models::Unit;
use crate::sim::commands::{ACMode, SimulationCommand};
use crate::spot::Numeric;

/// Test parsing KiCad schematic with single resistor
///
/// **Given** a KiCad schematic file containing one resistor (R1 = 10k)
/// **When** the KiCad frontend parses the schematic file
/// **Then** one resistor element is created with correct value and nodes
///
/// **Characterization**
/// - Parses one resistor fixture and checks name, 10k value and two nodes.
///
/// Tags: [contract,frontend]
#[test]
fn test_kicad_parse_resistor() {
    // Given: KiCad schematic file with single resistor
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/test_resistor.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify parsed resistor element
    assert_eq!(
        simulation.store.resistors.names.len(),
        1,
        "Should have 1 element"
    );
    assert_eq!(simulation.store.resistors.names[0].as_ref(), "R1");
    assert_eq!(simulation.store.resistors.values[0], 10000.0);

    // Should have 2 nodes: N-001, GND
    assert_eq!(simulation.variables.len(), 2, "Should have 2 nodes");
}

/// Test parsing KiCad schematic with multiple resistors
///
/// **Given** a KiCad schematic file containing two resistors (R1=1k, R2=2k)
/// **When** the KiCad frontend parses the schematic file
/// **Then** two resistor elements are created with correct values
///
/// **Characterization**
/// - Two resistors checked by name and value plus node count; catches dropped elements.
///
/// Tags: [contract,frontend]
#[test]
fn test_kicad_parse_multiple_resistors() {
    // Given: KiCad schematic file with multiple resistors
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/test_multiple_resistors.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify both resistors are parsed correctly
    assert_eq!(
        simulation.store.resistors.names.len(),
        2,
        "Should have 2 elements"
    );

    // Verify we have two resistors
    let mut r1_found = false;
    let mut r2_found = false;

    simulation
        .store
        .resistors
        .names
        .iter()
        .zip(&simulation.store.resistors.values)
        .for_each(|(name, value)| {
            if name.as_ref() == "R1" {
                r1_found = true;
                assert_eq!(*value, 1000.0);
            } else if name.as_ref() == "R2" {
                r2_found = true;
                assert_eq!(*value, 2000.0);
            }
        });

    assert!(r1_found, "Should have R1");
    assert!(r2_found, "Should have R2");

    // Should have 3 nodes: N-001, N-002, GND
    assert_eq!(simulation.variables.len(), 3, "Should have 3 nodes");
}

/// Test KiCad frontend rejects files with invalid extension
///
/// **Given** a file path with non-.kicad_sch extension
/// **When** the KiCad frontend attempts to load the file
/// **Then** an error is returned
///
/// **Characterization**
/// - Invalid extension must be rejected before any file access.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn test_kicad_invalid_extension() {
    // Given: file path with invalid extension
    let result = KicadFrontend::try_new_from_path("test.txt".to_string());

    // Then: frontend rejects the file
    assert!(result.is_err(), "Should reject non-.kicad_sch files");
}

/// Test KiCad frontend rejects nonexistent files
///
/// **Given** a file path that does not exist
/// **When** the KiCad frontend attempts to load the file
/// **Then** an error is returned
///
/// **Characterization**
/// - Nonexistent path must be rejected; checks only that an error occurs.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn test_kicad_file_not_found() {
    // Given: nonexistent file path
    let result = KicadFrontend::try_new_from_path("nonexistent.kicad_sch".to_string());

    // Then: frontend rejects the file
    assert!(result.is_err(), "Should reject nonexistent files");
}

/// Test parsing KiCad RC circuit schematic
///
/// **Given** a KiCad schematic file containing resistor (R1) and capacitor (C1)
/// **When** the KiCad frontend parses the schematic file
/// **Then** resistor and capacitor elements are created with correct values
///
/// **Characterization**
/// - RC fixture: R and C values plus node count; catches a mis-wired component.
///
/// Tags: [contract,frontend]
#[test]
fn test_kicad_parse_rc_circuit() {
    // Given: KiCad schematic file with RC circuit
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/test_rc_circuit.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify resistor and capacitor are parsed correctly
    assert_eq!(
        simulation.store.resistors.names.len() + simulation.store.capacitors.names.len(),
        2,
        "Should have 2 elements"
    );

    let mut resistor_found = false;
    let mut capacitor_found = false;

    if simulation
        .store
        .resistors
        .names
        .first()
        .is_some_and(|name| name.as_ref() == "R1")
    {
        resistor_found = true;
        assert_eq!(simulation.store.resistors.values[0], 1000.0);
    }
    if simulation
        .store
        .capacitors
        .names
        .first()
        .is_some_and(|name| name.as_ref() == "C1")
    {
        capacitor_found = true;
        assert_eq!(simulation.store.capacitors.values[0], 1e-6);
    }

    assert!(resistor_found, "Should have R1");
    assert!(capacitor_found, "Should have C1");

    // Should have 3 nodes: IN, OUT, GND
    assert_eq!(simulation.variables.len(), 3, "Should have 3 nodes");
}

/// Test parsing KiCad RLC circuit schematic
///
/// **Given** a KiCad schematic file containing R, L, and C components
/// **When** the KiCad frontend parses the schematic file
/// **Then** resistor, inductor, and capacitor elements are created with correct values
///
/// **Characterization**
/// - RLC fixture: all three values within 1e-6 relative and four nodes.
///
/// Tags: [contract,frontend]
#[test]
fn test_kicad_parse_rlc_circuit() {
    // Given: KiCad schematic file with RLC circuit
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/test_rlc_circuit.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify R, L, C elements are parsed correctly
    assert_eq!(
        simulation.store.resistors.names.len()
            + simulation.store.inductors.names.len()
            + simulation.store.capacitors.names.len(),
        3,
        "Should have 3 elements"
    );

    let mut resistor_found = false;
    let mut inductor_found = false;
    let mut capacitor_found = false;

    if simulation
        .store
        .resistors
        .names
        .first()
        .is_some_and(|name| name.as_ref() == "R1")
    {
        resistor_found = true;
        assert_eq!(simulation.store.resistors.values[0], 100.0);
    }
    if simulation
        .store
        .inductors
        .names
        .first()
        .is_some_and(|name| name.as_ref() == "L1")
    {
        inductor_found = true;
        let value = simulation.store.inductors.values[0];
        assert!(
            (value - 10e-3).abs() < 10e-3 * 1e-6,
            "Inductance mismatch: {} != {}",
            value,
            10e-3
        );
    }
    if simulation
        .store
        .capacitors
        .names
        .first()
        .is_some_and(|name| name.as_ref() == "C1")
    {
        capacitor_found = true;
        let value = simulation.store.capacitors.values[0];
        assert!(
            (value - 100e-9).abs() < 100e-9 * 1e-6,
            "Capacitance mismatch: {} != {}",
            value,
            100e-9
        );
    }

    assert!(resistor_found, "Should have R1");
    assert!(inductor_found, "Should have L1");
    assert!(capacitor_found, "Should have C1");

    // Should have 4 nodes: IN, MID, OUT, GND
    assert_eq!(simulation.variables.len(), 4, "Should have 4 nodes");
}

/// Test parsing KiCad voltage divider circuit
///
/// **Given** a KiCad schematic file with voltage source and two resistors
/// **When** the KiCad frontend parses the schematic file
/// **Then** voltage source and resistors are created with correct values and branch variable
///
/// **Characterization**
/// - Checks element values and node/branch variable count; the branch_idx < usize::MAX assertion is nearly vacuous.
///
/// Tags: [contract,frontend,fragile]
#[test]
fn test_kicad_parse_voltage_divider() {
    // Given: KiCad schematic file with voltage divider
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/test_voltage_divider.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify voltage source and resistors are parsed correctly
    assert_eq!(
        simulation.store.vsources.names.len() + simulation.store.resistors.names.len(),
        3,
        "Should have 3 elements (V1, R1, R2)"
    );

    // V1: value + the branch variable it stamps through
    let v1 = simulation
        .store
        .vsources
        .index_of_name("V1")
        .expect("V1 source");
    assert_eq!(simulation.store.vsources.value(v1), 5.0);
    assert!(simulation.store.vsources.branch[v1].is_some());

    let mut r1_found = false;
    let mut r2_found = false;

    simulation
        .store
        .resistors
        .names
        .iter()
        .zip(&simulation.store.resistors.values)
        .for_each(|(name, value)| {
            if name.as_ref() == "R1" {
                r1_found = true;
                assert_eq!(*value, 1000.0);
            } else if name.as_ref() == "R2" {
                r2_found = true;
                assert_eq!(*value, 2000.0);
            }
        });

    assert!(r1_found, "Should have R1");
    assert!(r2_found, "Should have R2");

    // Should have 3 nodes (VCC, OUT, GND) + 1 branch variable for V1
    assert_eq!(
        simulation.variables.len(),
        4,
        "Should have 4 variables (3 nodes + 1 branch)"
    );
}

/// Test parsing KiCad schematic with current source
///
/// **Given** a KiCad schematic file containing current source (I1) and resistor (R1)
/// **When** the KiCad frontend parses the schematic file
/// **Then** current source and resistor elements are created correctly
///
/// **Characterization**
/// - Resistor value and node count are checked, but the current source's value is never asserted (only its presence).
///
/// Tags: [contract,frontend,fragile]
#[test]
fn test_kicad_parse_current_source() {
    // Given: KiCad schematic file with current source
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/test_current_source.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify current source and resistor are parsed correctly
    assert_eq!(
        simulation.store.isources.names.len() + simulation.store.resistors.names.len(),
        2,
        "Should have 2 elements (I1, R1)"
    );

    assert!(
        simulation
            .store
            .isources
            .names
            .iter()
            .any(|name| name.as_ref() == "I1"),
        "Should have I1"
    );

    let mut resistor_found = false;

    simulation
        .store
        .resistors
        .names
        .iter()
        .zip(&simulation.store.resistors.values)
        .for_each(|(name, value)| {
            if name.as_ref() == "R1" {
                resistor_found = true;
                assert_eq!(*value, 100.0);
            }
        });

    assert!(resistor_found, "Should have R1");

    // Should have 2 nodes (N-001, GND)
    assert_eq!(simulation.variables.len(), 2, "Should have 2 nodes");
}

/// Test KiCad value parsing with various unit suffixes
///
/// **Given** various KiCad value strings with unit suffixes (k, n, u, meg, p, f)
/// **When** the KiCad frontend parses each value string
/// **Then** correct numeric values are returned
///
/// **Characterization**
/// - Table of suffix values (k, n, u, meg, p, f) against independently known factors; good unit-conversion oracle.
///
/// Tags: [contract,frontend,numerical]
#[test]
fn test_kicad_value_parsing_with_suffixes() {
    // Given: various KiCad value formats
    let assert_approx_eq = |actual: Numeric, expected: Numeric, msg: &str| {
        assert!(
            (actual - expected).abs() < expected * 1e-6,
            "{}: {} != {}",
            msg,
            actual,
            expected
        );
    };

    // When/Then: verify each value parses correctly
    assert_approx_eq(
        KicadFrontend::parse_value("10k").expect("parse_value"),
        10000.0,
        "10k",
    );
    assert_approx_eq(
        KicadFrontend::parse_value("100n").expect("parse_value"),
        100e-9,
        "100n",
    );
    assert_approx_eq(
        KicadFrontend::parse_value("1u").expect("parse_value"),
        1e-6,
        "1u",
    );
    assert_approx_eq(
        KicadFrontend::parse_value("4.7u").expect("parse_value"),
        4.7e-6,
        "4.7u",
    );
    assert_approx_eq(
        KicadFrontend::parse_value("5").expect("parse_value"),
        5.0,
        "5",
    );
    assert_approx_eq(
        KicadFrontend::parse_value("2.2meg").expect("parse_value"),
        2.2e6,
        "2.2meg",
    );
    assert_approx_eq(
        KicadFrontend::parse_value("10p").expect("parse_value"),
        10e-12,
        "10p",
    );
    assert_approx_eq(
        KicadFrontend::parse_value("1f").expect("parse_value"),
        1e-15,
        "1f",
    );
}

/// Test parsing KiCad BJT amplifier circuit
///
/// **Given** a KiCad schematic file containing BJT transistor (Q1) with bias resistors
/// **When** the KiCad frontend parses the schematic file
/// **Then** BJT element is created with correct terminals and beta parameter
///
/// **Characterization**
/// - BJT fixture: terminals present and beta within 1.0 of 100; other parameters unchecked.
///
/// Tags: [contract,frontend]
#[test]
fn test_kicad_parse_bjt_amplifier() {
    // Given: KiCad schematic file with BJT amplifier
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/test_bjt_amplifier.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify BJT element is parsed correctly
    // Should have 5 elements (Q1, V1, R1, R2, R3)
    assert_eq!(
        simulation.store.bjt0s.names.len()
            + simulation.store.vsources.names.len()
            + simulation.store.resistors.names.len(),
        5,
        "Should have 5 elements"
    );

    let q1 = simulation
        .store
        .bjt0s
        .names
        .iter()
        .position(|name| name.as_ref() == "Q1");
    assert!(q1.is_some(), "Should have Q1 BJT");
    let q1 = q1.expect("Q1 position");
    let terminals = simulation.store.bjt0s.nodes[q1];
    assert!(terminals[0].is_some()); // base
    assert!(terminals[1].is_some()); // collector
    assert!(terminals[2].is_some()); // emitter
    assert!((simulation.store.bjt0s.options[q1].beta - 100.0).abs() < 1.0);
}

/// Test parsing KiCad MOSFET switch circuit
///
/// **Given** a KiCad schematic file containing MOSFET (M1) with bias components
/// **When** the KiCad frontend parses the schematic file
/// **Then** MOSFET element is created with correct gate, drain, and source terminals
///
/// **Characterization**
/// - MOSFET fixture: gate/drain/source present; element parameters are not asserted.
///
/// Tags: [contract,frontend,fragile]
#[test]
fn test_kicad_parse_mosfet_switch() {
    // Given: KiCad schematic file with MOSFET switch
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/test_mosfet_switch.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify MOSFET element is parsed correctly
    // Should have 4 elements (M1, V1, R1, R2)
    assert_eq!(
        simulation.store.mosfets.names.len()
            + simulation.store.vsources.names.len()
            + simulation.store.resistors.names.len(),
        4,
        "Should have 4 elements"
    );

    let m1 = simulation
        .store
        .mosfets
        .names
        .iter()
        .position(|name| name.as_ref() == "M1");
    assert!(m1.is_some(), "Should have M1 MOSFET");
    let m1 = m1.expect("M1 position");
    let terminals = simulation.store.mosfets.nodes[m1];
    assert!(terminals[0].is_some()); // gate
    assert!(terminals[1].is_some()); // drain
    assert!(terminals[2].is_some()); // source
}

// Note: SPICE directive parsing infrastructure is implemented in kicad.rs
// Test omitted due to KiCad version-specific syntax variations

/// Test parsing KiCad VCVS (voltage-controlled voltage source)
///
/// **Given** a KiCad schematic file containing VCVS element (E1)
/// **When** the KiCad frontend parses the schematic file
/// **Then** VCVS element is created with correct terminals and gain
///
/// **Characterization**
/// - VCVS: terminals present and gain exactly 2 within 1e-6.
///
/// Tags: [contract,frontend]
#[test]
fn test_kicad_parse_vcvs() {
    // Given: KiCad schematic file with VCVS
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/vcvs_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify VCVS element is parsed correctly
    // Should have VCVS element
    let e1 = simulation
        .store
        .vcvss
        .names
        .iter()
        .position(|name| name.as_ref() == "E1");
    assert!(e1.is_some(), "Should have E1 VCVS");
    let e1 = e1.expect("E1 position");
    let terminals = simulation.store.vcvss.nodes[e1];
    assert!(terminals[0].is_some()); // positive
    assert!(terminals[1].is_some()); // negative
    assert!(terminals[2].is_some()); // control positive
    assert!(terminals[3].is_some()); // control negative
    assert!((simulation.store.vcvss.gains[e1] - 2.0).abs() < 1e-6);
}

/// Test parsing KiCad VCCS (voltage-controlled current source)
///
/// **Given** a KiCad schematic file containing VCCS element (G1)
/// **When** the KiCad frontend parses the schematic file
/// **Then** VCCS element is created with correct terminals and transconductance
///
/// **Characterization**
/// - VCCS: terminals present and transconductance 1e-3 within 1e-9.
///
/// Tags: [contract,frontend]
#[test]
fn test_kicad_parse_vccs() {
    // Given: KiCad schematic file with VCCS
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/vccs_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify VCCS element is parsed correctly
    // Should have VCCS element
    let g1 = simulation
        .store
        .vccss
        .names
        .iter()
        .position(|name| name.as_ref() == "G1");
    assert!(g1.is_some(), "Should have G1 VCCS");
    let g1 = g1.expect("G1 position");
    let terminals = simulation.store.vccss.nodes[g1];
    assert!(terminals[0].is_some()); // positive
    assert!(terminals[1].is_some()); // negative
    assert!(terminals[2].is_some()); // control positive
    assert!(terminals[3].is_some()); // control negative
    assert!((simulation.store.vccss.transconductances[g1] - 1e-3).abs() < 1e-9);
}

/// Test parsing KiCad CCCS (current-controlled current source)
///
/// **Given** a KiCad schematic file containing CCCS element (F1)
/// **When** the KiCad frontend parses the schematic file
/// **Then** CCCS element is created with correct terminals and gain
///
/// **Characterization**
/// - CCCS: terminals, controlling branch and gain 2.
///
/// Tags: [contract,frontend]
#[test]
fn test_kicad_parse_cccs() {
    // Given: KiCad schematic file with CCCS
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/cccs_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify CCCS element is parsed correctly
    // Should have CCCS element
    let f1 = simulation
        .store
        .cccss
        .names
        .iter()
        .position(|name| name.as_ref() == "F1");
    assert!(f1.is_some(), "Should have F1 CCCS");
    let f1 = f1.expect("F1 position");
    let terminals = simulation.store.cccss.nodes[f1];
    assert!(terminals[0].is_some()); // positive
    assert!(terminals[1].is_some()); // negative
    assert!(terminals[2].is_some()); // controlling branch
    assert!((simulation.store.cccss.gains[f1] - 2.0).abs() < 1e-6);
}

/// Test parsing KiCad CCVS (current-controlled voltage source)
///
/// **Given** a KiCad schematic file containing CCVS element (H1)
/// **When** the KiCad frontend parses the schematic file
/// **Then** CCVS element is created with correct terminals and gain
///
/// **Characterization**
/// - CCVS: terminals, controlling branch and gain 100.
///
/// Tags: [contract,frontend]
#[test]
fn test_kicad_parse_ccvs() {
    // Given: KiCad schematic file with CCVS
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/ccvs_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify CCVS element is parsed correctly
    // Should have CCVS element
    let h1 = simulation
        .store
        .ccvss
        .names
        .iter()
        .position(|name| name.as_ref() == "H1");
    assert!(h1.is_some(), "Should have H1 CCVS");
    let h1 = h1.expect("H1 position");
    let terminals = simulation.store.ccvss.nodes[h1];
    assert!(terminals[0].is_some()); // positive
    assert!(terminals[1].is_some()); // negative
    assert!(terminals[2].is_some()); // controlling branch
    assert!((simulation.store.ccvss.gains[h1] - 100.0).abs() < 1e-6);
}

/// Test parsing KiCad schematic with all four controlled source types
///
/// **Given** a KiCad schematic file containing VCVS, VCCS, CCCS, and CCVS
/// **When** the KiCad frontend parses the schematic file
/// **Then** all four controlled source elements are created with correct parameters
///
/// **Characterization**
/// - All four controlled sources in one deck, each matched by name and gain.
///
/// Tags: [contract,frontend]
#[test]
fn test_kicad_parse_controlled_source_demo() {
    // Given: KiCad schematic with all controlled source types
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/controlled_source_demo.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify all four controlled sources are parsed correctly
    // Should have all four controlled source types
    let e1 = simulation
        .store
        .vcvss
        .names
        .iter()
        .position(|name| name.as_ref() == "E1")
        .expect("E1 VCVS");
    assert!((simulation.store.vcvss.gains[e1] - 2.0).abs() < 1e-6);
    let g1 = simulation
        .store
        .vccss
        .names
        .iter()
        .position(|name| name.as_ref() == "G1")
        .expect("G1 VCCS");
    assert!((simulation.store.vccss.transconductances[g1] - 1e-3).abs() < 1e-9);
    let f1 = simulation
        .store
        .cccss
        .names
        .iter()
        .position(|name| name.as_ref() == "F1")
        .expect("F1 CCCS");
    assert!((simulation.store.cccss.gains[f1] - 100.0).abs() < 1e-6);
    let h1 = simulation
        .store
        .ccvss
        .names
        .iter()
        .position(|name| name.as_ref() == "H1")
        .expect("H1 CCVS");
    assert!((simulation.store.ccvss.gains[h1] - 50.0).abs() < 1e-6);
}

/// Test parsing KiCad RLC filter circuit
///
/// **Given** a KiCad schematic file containing RLC filter with voltage source
/// **When** the KiCad frontend parses the schematic file
/// **Then** voltage source, resistors, inductor, and capacitor are created
///
/// **Characterization**
/// - RLC filter: source presence, two resistors, L and C values.
///
/// Tags: [contract,frontend]
#[test]
fn test_kicad_parse_rlc_filter() {
    // Given: KiCad schematic file with RLC filter
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/rlc_filter.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify all elements are parsed correctly
    // Should have V, R, L, C elements
    assert!(
        simulation
            .store
            .vsources
            .names
            .iter()
            .any(|name| name.as_ref() == "V1"),
        "Should have V1"
    );
    assert_eq!(
        simulation.store.resistors.names.len(),
        2,
        "Should have 2 resistors"
    );
    let l1 = simulation
        .store
        .inductors
        .names
        .iter()
        .position(|name| name.as_ref() == "L1");
    assert!(l1.is_some(), "Should have L1");
    let l1 = l1.expect("L1 position");
    assert!((simulation.store.inductors.values[l1] - 10e-3).abs() < 10e-3 * 1e-6);
    let c1 = simulation
        .store
        .capacitors
        .names
        .iter()
        .position(|name| name.as_ref() == "C1");
    assert!(c1.is_some(), "Should have C1");
    let c1 = c1.expect("C1 position");
    assert!((simulation.store.capacitors.values[c1] - 100e-9).abs() < 100e-9 * 1e-6);
}

/// Test parsing KiCad op-amp circuit modeled as VCVS
///
/// **Given** a KiCad schematic file with op-amp modeled as high-gain VCVS
/// **When** the KiCad frontend parses the schematic file
/// **Then** VCVS element with high gain (100000) is created
///
/// **Characterization**
/// - Op-amp modeled as VCVS: gain 100000 within 1.0.
///
/// Tags: [contract,frontend]
#[test]
fn test_kicad_parse_op_amp() {
    // Given: KiCad schematic with op-amp circuit
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/op_amp_circuit.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify op-amp VCVS is parsed correctly
    // Should have VCVS modeling op-amp with high gain
    let opamp = simulation
        .store
        .vcvss
        .names
        .iter()
        .position(|name| name.as_ref() == "Eop");
    assert!(opamp.is_some(), "Should have Eop VCVS (op-amp model)");
    let opamp = opamp.expect("Eop position");
    assert!((simulation.store.vcvss.gains[opamp] - 100000.0).abs() < 1.0);
}

/// Test parsing KiCad schematic with global labels
///
/// **Given** a KiCad schematic file with global labels connecting multiple components
/// **When** the KiCad frontend parses the schematic file
/// **Then** all elements are created and global labels properly connect nets
///
/// **Characterization**
/// - Global-label fixture: element values and the 3-nodes-plus-branch variable count.
///
/// Tags: [contract,frontend]
#[test]
fn test_kicad_parse_global_labels() {
    // Given: KiCad schematic file with global labels
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/global_labels_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify all elements and global label connections
    // Should have 4 elements: V1, R1, R2, R3
    assert_eq!(
        simulation.store.vsources.names.len() + simulation.store.resistors.names.len(),
        4,
        "Should have 4 elements"
    );

    // Verify all elements are present
    let v1 = simulation
        .store
        .vsources
        .index_of_name("V1")
        .expect("V1 source");
    assert_eq!(simulation.store.vsources.value(v1), 5.0);

    let mut r1_found = false;
    let mut r2_found = false;
    let mut r3_found = false;

    simulation
        .store
        .resistors
        .names
        .iter()
        .zip(&simulation.store.resistors.values)
        .for_each(|(name, value)| match name.as_ref() {
            "R1" => {
                r1_found = true;
                assert_eq!(*value, 1000.0);
            }
            "R2" => {
                r2_found = true;
                assert_eq!(*value, 2000.0);
            }
            "R3" => {
                r3_found = true;
                assert_eq!(*value, 3000.0);
            }
            _ => {}
        });

    assert!(r1_found, "Should have R1");
    assert!(r2_found, "Should have R2");
    assert!(r3_found, "Should have R3");

    // Global labels PWR and GND should be shared across components
    // PWR connects V1+, R1+, and R3+
    // GND connects V1-, R2-, and R3-
    // This is verified by the fact that the simulation builds successfully
    // with the correct number of unique nodes

    // Should have 3 unique nodes: PWR, SIGNAL, GND + 1 branch variable for V1
    assert_eq!(
        simulation.variables.len(),
        4,
        "Should have 4 variables (3 nodes + 1 branch)"
    );
}

/// Test parsing KiCad schematic with hierarchical sheet
///
/// **Given** a KiCad schematic file with hierarchical sheet reference
/// **When** the KiCad frontend parses the parent schematic file
/// **Then** parent sheet elements are created (child sheet not recursively parsed)
///
/// **Characterization**
/// - Hierarchical sheet: parent elements only (child not recursed), 4 nodes + branch.
///
/// Tags: [contract,frontend]
#[test]
fn test_kicad_parse_hierarchical_sheet() {
    // Given: KiCad schematic with hierarchical sheet
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/hierarchical_sheet_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the parent schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify parent sheet elements are parsed
    // Should have 3 elements in parent sheet: V1, R1, R2
    // (Child sheet is not recursively parsed in basic support)
    assert_eq!(
        simulation.store.vsources.names.len() + simulation.store.resistors.names.len(),
        3,
        "Should have 3 elements in parent sheet"
    );

    let v1 = simulation
        .store
        .vsources
        .index_of_name("V1")
        .expect("V1 source");
    assert_eq!(simulation.store.vsources.value(v1), 5.0);

    let mut r1_found = false;
    let mut r2_found = false;

    simulation
        .store
        .resistors
        .names
        .iter()
        .zip(&simulation.store.resistors.values)
        .for_each(|(name, value)| match name.as_ref() {
            "R1" => {
                r1_found = true;
                assert_eq!(*value, 1000.0);
            }
            "R2" => {
                r2_found = true;
                assert_eq!(*value, 2000.0);
            }
            _ => {}
        });

    assert!(r1_found, "Should have R1");
    assert!(r2_found, "Should have R2");

    // Should have nodes: INPUT, TO_CHILD, FROM_CHILD, GND + 1 branch variable for V1
    assert_eq!(
        simulation.variables.len(),
        5,
        "Should have 5 variables (4 nodes + 1 branch)"
    );
}

/// Test that KiCad global labels properly connect nets with same name
///
/// **Given** a KiCad schematic with global labels PWR, GND, and SIGNAL
/// **When** the KiCad frontend parses the schematic
/// **Then** global labels connect corresponding nets into single nodes
///
/// **Characterization**
/// - Verifies PWR/GND/SIGNAL merge into single nodes by name and total variable count.
///
/// Tags: [contract,frontend]
#[test]
fn test_kicad_global_label_connects_nets() {
    // Given: KiCad schematic with global labels
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/global_labels_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify global labels connect nets correctly
    // Global labels PWR and GND should be shared across components
    // The key test is that the simulation builds successfully with the correct node count
    // PWR connects V1+, R1+, and R3+ as one node
    // GND connects V1-, R2-, and R3- as one node
    // SIGNAL connects R1- and R2+ as one node

    // Should have exactly 4 variables: PWR, SIGNAL, GND + 1 branch variable for V1
    assert_eq!(
        simulation.variables.len(),
        4,
        "Should have 4 variables (3 nodes + 1 branch)"
    );

    // Verify node names exist
    let has_pwr = simulation
        .variables
        .iter()
        .any(|v| v.unit() == Unit::Volt && v.name().as_ref() == "PWR");
    let has_gnd = simulation
        .variables
        .iter()
        .any(|v| v.unit() == Unit::Volt && v.name().as_ref() == "GND");
    let has_signal = simulation
        .variables
        .iter()
        .any(|v| v.unit() == Unit::Volt && v.name().as_ref() == "SIGNAL");

    assert!(has_pwr, "Should have PWR node");
    assert!(has_gnd, "Should have GND node");
    assert!(has_signal, "Should have SIGNAL node");
}

/// Test parsing KiCad schematic with power symbols
///
/// **Given** a KiCad schematic file containing power symbols (VCC, GND)
/// **When** the KiCad frontend parses the schematic file
/// **Then** components are created and power nets are properly recognized
///
/// **Characterization**
/// - Power symbols: component values plus VCC/GND/OUT node names.
///
/// Tags: [contract,frontend]
#[test]
fn test_kicad_parse_power_symbols() {
    // Given: KiCad schematic file with power symbols
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/power_symbols_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify components and power nets are parsed
    // Should have V1, R1, and potentially other components
    // Power flags are parsed but don't create simulation elements
    assert!(
        simulation.store.len() >= 2,
        "Should have at least 2 elements"
    );

    let v1 = simulation
        .store
        .vsources
        .index_of_name("V1")
        .expect("V1 source");
    assert_eq!(simulation.store.vsources.value(v1), 5.0);
    assert!(
        simulation
            .store
            .resistors
            .names
            .iter()
            .any(|name| name.as_ref() == "R1"),
        "Should have R1"
    );

    // Verify power nets are present
    let node_names: Vec<String> = simulation
        .variables
        .iter()
        .filter(|v| v.unit() == Unit::Volt)
        .map(|v| v.name().to_string())
        .collect();

    assert!(
        node_names.contains(&"VCC".to_string()),
        "Should have VCC node"
    );
    assert!(
        node_names.contains(&"GND".to_string()),
        "Should have GND node"
    );
    assert!(
        node_names.contains(&"OUT".to_string()),
        "Should have OUT node"
    );
}

/// Test parsing KiCad schematic with no-connect markers
///
/// **Given** a KiCad schematic file containing no-connect markers on unused pins
/// **When** the KiCad frontend parses the schematic file
/// **Then** components are created and no-connect markers are properly handled
///
/// **Characterization**
/// - No-connect fixture: R1/R2 present and expected nets remain.
///
/// Tags: [contract,frontend]
#[test]
fn test_kicad_parse_no_connect_markers() {
    // Given: KiCad schematic file with no-connect markers
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/no_connect_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: verify components are parsed and no-connect markers handled
    // Should have all components: R1, R2, C1, L1, Q1
    // No-connect markers are parsed but don't affect simulation elements
    // Note: This test verifies that parsing succeeds with no-connect markers present
    assert!(
        simulation.store.len() >= 2,
        "Should have at least 2 elements"
    );

    let mut r1_found = false;
    let mut r2_found = false;

    simulation
        .store
        .resistors
        .names
        .iter()
        .for_each(|name| match name.as_ref() {
            "R1" => r1_found = true,
            "R2" => r2_found = true,
            _ => {}
        });

    assert!(r1_found, "Should have R1");
    assert!(r2_found, "Should have R2");

    // Verify expected nets are present
    let node_names: Vec<String> = simulation
        .variables
        .iter()
        .filter(|v| v.unit() == Unit::Volt)
        .map(|v| v.name().to_string())
        .collect();

    assert!(
        node_names.contains(&"IN".to_string()),
        "Should have IN node"
    );
    assert!(
        node_names.contains(&"OUT".to_string()),
        "Should have OUT node"
    );
    assert!(
        node_names.contains(&"GND".to_string()),
        "Should have GND node"
    );
}

/// Test that KiCad no-connect markers are properly recognized
///
/// **Given** a KiCad schematic file with pins marked as no-connect
/// **When** the KiCad frontend parses the schematic
/// **Then** parsing succeeds without errors and produces valid simulation
///
/// **Characterization**
/// - Only asserts non-empty elements and variables after parsing; weak smoke check for no-connect handling.
///
/// Tags: [contract,frontend,fragile]
#[test]
fn test_kicad_no_connect_prevents_warnings() {
    // Given: KiCad schematic with no-connect markers
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/no_connect_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    // This test verifies that parsing succeeds without errors
    // even when pins are marked as no-connect
    let simulation = frontend
        .simulation()
        .expect("Parsing should succeed with no-connect markers");

    // Then: verify the simulation is valid
    assert!(!simulation.store.is_empty(), "Should have elements");
    assert!(!simulation.variables.is_empty(), "Should have variables");
}

/// All KiCad fixtures parse into a consistent simulation
///
/// **Given** every `.kicad_sch` fixture in `kicad_files/`
/// **When** the KiCad frontend parses it
/// **Then** elements are created, every element has a name and all stamped
/// triple indices resolve inside the variable space
///
/// **Mutation coverage**
/// - `src/frontends/kicad.rs` - node/element conversion
///   (kills mutants that drop elements or misresolve node indices)
///
/// **Characterization**
/// - Property sweep over every fixture: elements named and all stamp indices
/// - inside the variable space; catches dropped elements or bad indices.
/// - Depends on the fixture set on disk.
///
/// Tags: [invariant,frontend,integration]
#[test]
fn test_kicad_all_fixtures_parse() {
    let dir = "src/frontends/tests/kicad_files";
    std::fs::read_dir(dir)
        .expect("fixture dir")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "kicad_sch"))
        .for_each(|path| assert_kicad_fixture(&path));
}

/// Parse one KiCad fixture and check the resulting simulation is consistent.
fn assert_kicad_fixture(path: &std::path::Path) {
    let path_str = path.to_string_lossy().replace('\\', "/");
    let frontend = KicadFrontend::try_new_from_path(path_str.clone())
        .unwrap_or_else(|e| panic!("{path_str}: frontend failed: {e:?}"));
    let simulation = frontend
        .simulation()
        .unwrap_or_else(|e| panic!("{path_str}: parse failed: {e:?}"));
    let n_vars = simulation.variables.len();

    assert!(!simulation.store.is_empty(), "{path_str}: no elements");
    assert!(n_vars > 0, "{path_str}: no variables");
    assert!(
        simulation.store.all_names().all(|name| !name.is_empty()),
        "{path_str}: element without name"
    );

    let mut real = Vec::new();
    let mut cplx = Vec::new();
    simulation.store.stamp_patterns(&mut real, &mut cplx);
    let out_of_range: Vec<_> = real
        .iter()
        .chain(cplx.iter())
        .filter(|(row, col)| *row >= n_vars || *col >= n_vars)
        .collect();
    assert!(
        out_of_range.is_empty(),
        "{path_str}: triples outside {n_vars} variables: {out_of_range:?}"
    );
}

/// Test parsing SPICE directives from KiCad properties
///
/// **Given** a KiCad schematic with three `SPICE_DIRECTIVE` properties
/// (`.dc`, `.ac`, `.op`)
/// **When** the KiCad frontend parses the schematic
/// **Then** all three simulation commands are extracted in order with their
/// parameters
///
/// **Mutation coverage**
/// - `src/frontends/kicad.rs` - `parse_spice_directive`, `parse_spice_command`
///   (kills mutants that drop directives or misparse their parameters)
///
/// **Characterization**
/// - Three SPICE_DIRECTIVE properties must produce Dc, Ac and Op commands with exact parameters in order.
///
/// Tags: [contract,frontend]
#[test]
fn test_kicad_parse_spice_directives() {
    // Given: KiCad schematic with .dc, .ac and .op directive properties
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/directive_example.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // When: KiCad frontend parses the schematic
    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Then: all three commands are extracted in order
    assert_eq!(simulation.commands.len(), 3, "Should have 3 commands");

    match &simulation.commands[0] {
        SimulationCommand::Dc(source, start, stop, step, second) => {
            assert_eq!(source.as_ref(), "V1");
            assert_eq!(*start, 0.0);
            assert_eq!(*stop, 10.0);
            assert_eq!(*step, 0.5);
            assert!(second.is_none());
        }
        other => panic!("Expected Dc command, got {other:?}"),
    }

    match &simulation.commands[1] {
        SimulationCommand::Ac(sweep) => {
            assert_eq!(sweep.fstart, 1.0);
            assert_eq!(sweep.fend, 1e6);
            assert_eq!(sweep.steps, 10);
            assert_eq!(sweep.mode, ACMode::Dec);
        }
        other => panic!("Expected Ac command, got {other:?}"),
    }

    assert!(matches!(simulation.commands[2], SimulationCommand::Op));
}
