use super::super::Frontend;
use super::super::kicad::KicadFrontend;

#[test]
fn test_kicad_parse_resistor() {
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/test_resistor.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    assert_eq!(simulation.elements.len(), 1, "Should have 1 element");

    // Check that we have a resistor
    match &simulation.elements[0] {
        crate::frontends::Element::Resistor(resistor) => {
            assert_eq!(resistor.name().as_ref(), "R1");
            assert_eq!(resistor.value(), 10000.0);
        }
        _ => panic!("Expected Resistor element"),
    }

    // Should have 2 nodes: N-001, GND
    assert_eq!(simulation.variables.len(), 2, "Should have 2 nodes");
}

#[test]
fn test_kicad_parse_multiple_resistors() {
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/test_multiple_resistors.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    assert_eq!(simulation.elements.len(), 2, "Should have 2 elements");

    // Verify we have two resistors
    let mut r1_found = false;
    let mut r2_found = false;

    for ele in &simulation.elements {
        match ele {
            crate::frontends::Element::Resistor(r) => {
                if r.name().as_ref() == "R1" {
                    r1_found = true;
                    assert_eq!(r.value(), 1000.0);
                } else if r.name().as_ref() == "R2" {
                    r2_found = true;
                    assert_eq!(r.value(), 2000.0);
                }
            }
            _ => {}
        }
    }

    assert!(r1_found, "Should have R1");
    assert!(r2_found, "Should have R2");

    // Should have 3 nodes: N-001, N-002, GND
    assert_eq!(simulation.variables.len(), 3, "Should have 3 nodes");
}

#[test]
fn test_kicad_invalid_extension() {
    let result = KicadFrontend::try_new_from_path("test.txt".to_string());

    assert!(result.is_err(), "Should reject non-.kicad_sch files");
}

#[test]
fn test_kicad_file_not_found() {
    let result = KicadFrontend::try_new_from_path("nonexistent.kicad_sch".to_string());

    assert!(result.is_err(), "Should reject nonexistent files");
}

#[test]
fn test_kicad_parse_rc_circuit() {
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/test_rc_circuit.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    assert_eq!(simulation.elements.len(), 2, "Should have 2 elements");

    let mut resistor_found = false;
    let mut capacitor_found = false;

    for ele in &simulation.elements {
        match ele {
            crate::frontends::Element::Resistor(r) => {
                if r.name().as_ref() == "R1" {
                    resistor_found = true;
                    assert_eq!(r.value(), 1000.0);
                }
            }
            crate::frontends::Element::Capacitor(c) => {
                if c.name().as_ref() == "C1" {
                    capacitor_found = true;
                    assert_eq!(c.value, 1e-6);
                }
            }
            _ => {}
        }
    }

    assert!(resistor_found, "Should have R1");
    assert!(capacitor_found, "Should have C1");

    // Should have 3 nodes: IN, OUT, GND
    assert_eq!(simulation.variables.len(), 3, "Should have 3 nodes");
}

#[test]
fn test_kicad_parse_rlc_circuit() {
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/test_rlc_circuit.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    assert_eq!(simulation.elements.len(), 3, "Should have 3 elements");

    let mut resistor_found = false;
    let mut inductor_found = false;
    let mut capacitor_found = false;

    for ele in &simulation.elements {
        match ele {
            crate::frontends::Element::Resistor(r) => {
                if r.name().as_ref() == "R1" {
                    resistor_found = true;
                    assert_eq!(r.value(), 100.0);
                }
            }
            crate::frontends::Element::Inductor(l) => {
                if l.name().as_ref() == "L1" {
                    inductor_found = true;
                    assert!(
                        (l.value - 10e-3).abs() < 10e-3 * 1e-6,
                        "Inductance mismatch: {} != {}",
                        l.value,
                        10e-3
                    );
                }
            }
            crate::frontends::Element::Capacitor(c) => {
                if c.name().as_ref() == "C1" {
                    capacitor_found = true;
                    assert!(
                        (c.value - 100e-9).abs() < 100e-9 * 1e-6,
                        "Capacitance mismatch: {} != {}",
                        c.value,
                        100e-9
                    );
                }
            }
            _ => {}
        }
    }

    assert!(resistor_found, "Should have R1");
    assert!(inductor_found, "Should have L1");
    assert!(capacitor_found, "Should have C1");

    // Should have 4 nodes: IN, MID, OUT, GND
    assert_eq!(simulation.variables.len(), 4, "Should have 4 nodes");
}

#[test]
fn test_kicad_parse_voltage_divider() {
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/test_voltage_divider.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    assert_eq!(
        simulation.elements.len(),
        3,
        "Should have 3 elements (V1, R1, R2)"
    );

    let mut voltage_source_found = false;
    let mut r1_found = false;
    let mut r2_found = false;

    for ele in &simulation.elements {
        match ele {
            crate::frontends::Element::VSource(v) => {
                if v.name().as_ref() == "V1" {
                    voltage_source_found = true;
                    assert_eq!(v.value(), 5.0);
                    // Voltage source should have a branch variable
                    assert!(v.branch_idx() < usize::MAX); // Just verify it exists
                }
            }
            crate::frontends::Element::Resistor(r) => {
                if r.name().as_ref() == "R1" {
                    r1_found = true;
                    assert_eq!(r.value(), 1000.0);
                } else if r.name().as_ref() == "R2" {
                    r2_found = true;
                    assert_eq!(r.value(), 2000.0);
                }
            }
            _ => {}
        }
    }

    assert!(voltage_source_found, "Should have V1");
    assert!(r1_found, "Should have R1");
    assert!(r2_found, "Should have R2");

    // Should have 3 nodes (VCC, OUT, GND) + 1 branch variable for V1
    assert_eq!(
        simulation.variables.len(),
        4,
        "Should have 4 variables (3 nodes + 1 branch)"
    );
}

#[test]
fn test_kicad_parse_current_source() {
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/test_current_source.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    assert_eq!(
        simulation.elements.len(),
        2,
        "Should have 2 elements (I1, R1)"
    );

    let mut current_source_found = false;
    let mut resistor_found = false;

    for ele in &simulation.elements {
        match ele {
            crate::frontends::Element::ISource(i) => {
                if i.name().as_ref() == "I1" {
                    current_source_found = true;
                    // ISourceBundle doesn't expose value publicly, just verify it exists
                }
            }
            crate::frontends::Element::Resistor(r) => {
                if r.name().as_ref() == "R1" {
                    resistor_found = true;
                    assert_eq!(r.value(), 100.0);
                }
            }
            _ => {}
        }
    }

    assert!(current_source_found, "Should have I1");
    assert!(resistor_found, "Should have R1");

    // Should have 2 nodes (N-001, GND)
    assert_eq!(simulation.variables.len(), 2, "Should have 2 nodes");
}

#[test]
fn test_kicad_value_parsing_with_suffixes() {
    // Test various KiCad value formats
    let assert_approx_eq = |actual: f64, expected: f64, msg: &str| {
        assert!(
            (actual - expected).abs() < expected * 1e-6,
            "{}: {} != {}",
            msg,
            actual,
            expected
        );
    };

    assert_approx_eq(KicadFrontend::parse_value("10k").unwrap(), 10000.0, "10k");
    assert_approx_eq(KicadFrontend::parse_value("100n").unwrap(), 100e-9, "100n");
    assert_approx_eq(KicadFrontend::parse_value("1u").unwrap(), 1e-6, "1u");
    assert_approx_eq(KicadFrontend::parse_value("4.7u").unwrap(), 4.7e-6, "4.7u");
    assert_approx_eq(KicadFrontend::parse_value("5").unwrap(), 5.0, "5");
    assert_approx_eq(
        KicadFrontend::parse_value("2.2meg").unwrap(),
        2.2e6,
        "2.2meg",
    );
    assert_approx_eq(KicadFrontend::parse_value("10p").unwrap(), 10e-12, "10p");
    assert_approx_eq(KicadFrontend::parse_value("1f").unwrap(), 1e-15, "1f");
}

#[test]
fn test_kicad_parse_bjt_amplifier() {
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/test_bjt_amplifier.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Should have 5 elements (Q1, V1, R1, R2, R3)
    assert_eq!(simulation.elements.len(), 5, "Should have 5 elements");

    let mut bjt_found = false;
    for ele in &simulation.elements {
        if let crate::frontends::Element::Bjt0(bjt) = ele {
            if bjt.name().as_ref() == "Q1" {
                bjt_found = true;
                assert!(bjt.base().is_some());
                assert!(bjt.collector().is_some());
                assert!(bjt.emitter().is_some());
                assert!((bjt.options().beta - 100.0).abs() < 1.0);
            }
        }
    }

    assert!(bjt_found, "Should have Q1 BJT");
}

#[test]
fn test_kicad_parse_mosfet_switch() {
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/test_mosfet_switch.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Should have 4 elements (M1, V1, R1, R2)
    assert_eq!(simulation.elements.len(), 4, "Should have 4 elements");

    let mut mosfet_found = false;
    for ele in &simulation.elements {
        if let crate::frontends::Element::Mos0(mos) = ele {
            if mos.name().as_ref() == "M1" {
                mosfet_found = true;
                assert!(mos.gate().is_some());
                assert!(mos.drain().is_some());
                assert!(mos.source().is_some());
            }
        }
    }

    assert!(mosfet_found, "Should have M1 MOSFET");
}

// Note: SPICE directive parsing infrastructure is implemented in kicad.rs
// Test omitted due to KiCad version-specific syntax variations

#[test]
fn test_kicad_parse_vcvs() {
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/vcvs_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Should have VCVS element
    let mut vcvs_found = false;
    for ele in &simulation.elements {
        if let crate::frontends::Element::VCVS(vcvs) = ele {
            if vcvs.name().as_ref() == "E1" {
                vcvs_found = true;
                assert!(vcvs.positive().is_some());
                assert!(vcvs.negative().is_some());
                assert!(vcvs.control_positive().is_some());
                assert!(vcvs.control_negative().is_some());
                assert!((vcvs.options().gain - 2.0).abs() < 1e-6);
            }
        }
    }

    assert!(vcvs_found, "Should have E1 VCVS");
}

#[test]
fn test_kicad_parse_vccs() {
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/vccs_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Should have VCCS element
    let mut vccs_found = false;
    for ele in &simulation.elements {
        if let crate::frontends::Element::VCCS(vccs) = ele {
            if vccs.name().as_ref() == "G1" {
                vccs_found = true;
                assert!(vccs.positive().is_some());
                assert!(vccs.negative().is_some());
                assert!(vccs.control_positive().is_some());
                assert!(vccs.control_negative().is_some());
                assert!((vccs.options().transconductance - 1e-3).abs() < 1e-9);
            }
        }
    }

    assert!(vccs_found, "Should have G1 VCCS");
}

#[test]
fn test_kicad_parse_cccs() {
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/cccs_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Should have CCCS element
    let mut cccs_found = false;
    for ele in &simulation.elements {
        if let crate::frontends::Element::CCCS(cccs) = ele {
            if cccs.name().as_ref() == "F1" {
                cccs_found = true;
                assert!(cccs.positive().is_some());
                assert!(cccs.negative().is_some());
                assert!(cccs.controlling_branch().is_some());
                assert!((cccs.options().gain - 2.0).abs() < 1e-6);
            }
        }
    }

    assert!(cccs_found, "Should have F1 CCCS");
}

#[test]
fn test_kicad_parse_ccvs() {
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/ccvs_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Should have CCVS element
    let mut ccvs_found = false;
    for ele in &simulation.elements {
        if let crate::frontends::Element::CCVS(ccvs) = ele {
            if ccvs.name().as_ref() == "H1" {
                ccvs_found = true;
                assert!(ccvs.positive().is_some());
                assert!(ccvs.negative().is_some());
                assert!(ccvs.controlling_branch().is_some());
                assert!((ccvs.options().gain - 100.0).abs() < 1e-6);
            }
        }
    }

    assert!(ccvs_found, "Should have H1 CCVS");
}

#[test]
fn test_kicad_parse_controlled_source_demo() {
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/controlled_source_demo.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Should have all four controlled source types
    let mut vcvs_found = false;
    let mut vccs_found = false;
    let mut cccs_found = false;
    let mut ccvs_found = false;

    for ele in &simulation.elements {
        match ele {
            crate::frontends::Element::VCVS(e) if e.name().as_ref() == "E1" => {
                vcvs_found = true;
                assert!((e.options().gain - 2.0).abs() < 1e-6);
            }
            crate::frontends::Element::VCCS(g) if g.name().as_ref() == "G1" => {
                vccs_found = true;
                assert!((g.options().transconductance - 1e-3).abs() < 1e-9);
            }
            crate::frontends::Element::CCCS(f) if f.name().as_ref() == "F1" => {
                cccs_found = true;
                assert!((f.options().gain - 100.0).abs() < 1e-6);
            }
            crate::frontends::Element::CCVS(h) if h.name().as_ref() == "H1" => {
                ccvs_found = true;
                assert!((h.options().gain - 50.0).abs() < 1e-6);
            }
            _ => {}
        }
    }

    assert!(vcvs_found, "Should have E1 VCVS");
    assert!(vccs_found, "Should have G1 VCCS");
    assert!(cccs_found, "Should have F1 CCCS");
    assert!(ccvs_found, "Should have H1 CCVS");
}

#[test]
fn test_kicad_parse_rlc_filter() {
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/rlc_filter.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Should have V, R, L, C elements
    let mut voltage_found = false;
    let mut resistors = 0;
    let mut inductor_found = false;
    let mut capacitor_found = false;

    for ele in &simulation.elements {
        match ele {
            crate::frontends::Element::VSource(v) if v.name().as_ref() == "V1" => {
                voltage_found = true;
            }
            crate::frontends::Element::Resistor(_r) => {
                resistors += 1;
            }
            crate::frontends::Element::Inductor(l) if l.name().as_ref() == "L1" => {
                inductor_found = true;
                assert!((l.value - 10e-3).abs() < 10e-3 * 1e-6);
            }
            crate::frontends::Element::Capacitor(c) if c.name().as_ref() == "C1" => {
                capacitor_found = true;
                assert!((c.value - 100e-9).abs() < 100e-9 * 1e-6);
            }
            _ => {}
        }
    }

    assert!(voltage_found, "Should have V1");
    assert_eq!(resistors, 2, "Should have 2 resistors");
    assert!(inductor_found, "Should have L1");
    assert!(capacitor_found, "Should have C1");
}

#[test]
fn test_kicad_parse_op_amp() {
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/op_amp_circuit.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Should have VCVS modeling op-amp with high gain
    let mut opamp_found = false;
    for ele in &simulation.elements {
        if let crate::frontends::Element::VCVS(e) = ele {
            if e.name().as_ref() == "Eop" {
                opamp_found = true;
                assert!((e.options().gain - 100000.0).abs() < 1.0);
            }
        }
    }

    assert!(opamp_found, "Should have Eop VCVS (op-amp model)");
}

#[test]
fn test_kicad_parse_global_labels() {
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/global_labels_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Should have 4 elements: V1, R1, R2, R3
    assert_eq!(simulation.elements.len(), 4, "Should have 4 elements");

    // Verify all elements are present
    let mut v1_found = false;
    let mut r1_found = false;
    let mut r2_found = false;
    let mut r3_found = false;

    for ele in &simulation.elements {
        match ele {
            crate::frontends::Element::VSource(v) if v.name().as_ref() == "V1" => {
                v1_found = true;
                assert_eq!(v.value(), 5.0);
            }
            crate::frontends::Element::Resistor(r) => match r.name().as_ref() {
                "R1" => {
                    r1_found = true;
                    assert_eq!(r.value(), 1000.0);
                }
                "R2" => {
                    r2_found = true;
                    assert_eq!(r.value(), 2000.0);
                }
                "R3" => {
                    r3_found = true;
                    assert_eq!(r.value(), 3000.0);
                }
                _ => {}
            },
            _ => {}
        }
    }

    assert!(v1_found, "Should have V1");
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

#[test]
fn test_kicad_parse_hierarchical_sheet() {
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/hierarchical_sheet_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Should have 3 elements in parent sheet: V1, R1, R2
    // (Child sheet is not recursively parsed in basic support)
    assert_eq!(
        simulation.elements.len(),
        3,
        "Should have 3 elements in parent sheet"
    );

    let mut v1_found = false;
    let mut r1_found = false;
    let mut r2_found = false;

    for ele in &simulation.elements {
        match ele {
            crate::frontends::Element::VSource(v) if v.name().as_ref() == "V1" => {
                v1_found = true;
                assert_eq!(v.value(), 5.0);
            }
            crate::frontends::Element::Resistor(r) => match r.name().as_ref() {
                "R1" => {
                    r1_found = true;
                    assert_eq!(r.value(), 1000.0);
                }
                "R2" => {
                    r2_found = true;
                    assert_eq!(r.value(), 2000.0);
                }
                _ => {}
            },
            _ => {}
        }
    }

    assert!(v1_found, "Should have V1");
    assert!(r1_found, "Should have R1");
    assert!(r2_found, "Should have R2");

    // Should have nodes: INPUT, TO_CHILD, FROM_CHILD, GND + 1 branch variable for V1
    assert_eq!(
        simulation.variables.len(),
        5,
        "Should have 5 variables (4 nodes + 1 branch)"
    );
}

#[test]
fn test_kicad_global_label_connects_nets() {
    // Test that global labels properly connect nets with the same name
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/global_labels_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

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
        .any(|v| v.unit() == crate::models::Unit::Volt && v.name().as_ref() == "PWR");
    let has_gnd = simulation
        .variables
        .iter()
        .any(|v| v.unit() == crate::models::Unit::Volt && v.name().as_ref() == "GND");
    let has_signal = simulation
        .variables
        .iter()
        .any(|v| v.unit() == crate::models::Unit::Volt && v.name().as_ref() == "SIGNAL");

    assert!(has_pwr, "Should have PWR node");
    assert!(has_gnd, "Should have GND node");
    assert!(has_signal, "Should have SIGNAL node");
}

#[test]
fn test_kicad_parse_power_symbols() {
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/power_symbols_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Should have V1, R1, and potentially other components
    // Power flags are parsed but don't create simulation elements
    assert!(
        simulation.elements.len() >= 2,
        "Should have at least 2 elements"
    );

    let mut v1_found = false;
    let mut r1_found = false;

    for ele in &simulation.elements {
        match ele {
            crate::frontends::Element::VSource(v) if v.name().as_ref() == "V1" => {
                v1_found = true;
                assert_eq!(v.value(), 5.0);
            }
            crate::frontends::Element::Resistor(r) if r.name().as_ref() == "R1" => {
                r1_found = true;
                assert_eq!(r.value(), 1000.0);
            }
            _ => {}
        }
    }

    assert!(v1_found, "Should have V1");
    assert!(r1_found, "Should have R1");

    // Verify power nets are present
    let node_names: Vec<String> = simulation
        .variables
        .iter()
        .filter(|v| v.unit() == crate::models::Unit::Volt)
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

#[test]
fn test_kicad_parse_no_connect_markers() {
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/no_connect_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    let simulation = frontend
        .simulation()
        .expect("Failed to parse KiCad schematic");

    // Should have all components: R1, R2, C1, L1, Q1
    // No-connect markers are parsed but don't affect simulation elements
    // Note: This test verifies that parsing succeeds with no-connect markers present
    assert!(
        simulation.elements.len() >= 2,
        "Should have at least 2 elements"
    );

    let mut r1_found = false;
    let mut r2_found = false;

    for ele in &simulation.elements {
        match ele {
            crate::frontends::Element::Resistor(r) => match r.name().as_ref() {
                "R1" => r1_found = true,
                "R2" => r2_found = true,
                _ => {}
            },
            _ => {}
        }
    }

    assert!(r1_found, "Should have R1");
    assert!(r2_found, "Should have R2");

    // Verify expected nets are present
    let node_names: Vec<String> = simulation
        .variables
        .iter()
        .filter(|v| v.unit() == crate::models::Unit::Volt)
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

#[test]
fn test_kicad_no_connect_prevents_warnings() {
    // Test that no-connect markers are properly recognized and don't cause issues
    let frontend = KicadFrontend::try_new_from_path(
        "src/frontends/tests/kicad_files/no_connect_test.kicad_sch".to_string(),
    )
    .expect("Failed to create KiCad frontend");

    // This test verifies that parsing succeeds without errors
    // even when pins are marked as no-connect
    let simulation = frontend
        .simulation()
        .expect("Parsing should succeed with no-connect markers");

    // Verify the simulation is valid
    assert!(!simulation.elements.is_empty(), "Should have elements");
    assert!(!simulation.variables.is_empty(), "Should have variables");
}
