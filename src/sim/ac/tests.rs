//! Unit tests for the AC small-signal helpers.

use super::*;
use crate::models::bjt::{BJTACParams, Bjt0Options};
use crate::models::diode::DiodeOptions;
use crate::models::jfet::{ChannelType, JfetOptions};
use crate::models::mosfet::Mos0Options;

/// A circuit temperature used by every small-signal test.
const TEST_TEMP: Numeric = 300.0;

/// A node variable with the given name.
fn node(name: &str) -> Variable {
    Variable::new(Arc::from(name), Unit::Volt, 0)
}

/// Build an OP voltage map from (node name, value) pairs.
fn voltage_map(entries: &[(&str, Numeric)]) -> HashMap<Arc<str>, Numeric> {
    entries
        .iter()
        .map(|(name, value)| (Arc::from(*name), *value))
        .collect()
}

/// Assert two BJT small-signal parameter sets are numerically equal.
fn assert_bjt_params_close(got: &BJTACParams, want: &BJTACParams) {
    let pairs = [
        (got.gm, want.gm),
        (got.gpi, want.gpi),
        (got.go, want.go),
        (got.c_be, want.c_be),
        (got.c_bc, want.c_bc),
    ];
    pairs
        .iter()
        .for_each(|(g, w)| assert!((g - w).abs() <= 1e-9 * w.abs().max(1.0), "{g} vs {w}"));
}

/// [AC analysis] frequency generation per sweep mode
///
/// **Given** linear (0..10, 2 steps), decade (1..100) and octave (1..4)
/// sweeps with 2 steps
/// **When** `generate_frequencies` is called
/// **Then** each yields the exact analytic sequence
///
/// **Mutation coverage**
/// - `src/sim/ac.rs` - `generate_frequencies`
///   (kills the arithmetic operator replacements in all three modes)
///
/// **Characterization**
/// - Exact analytic sequences for linear, decade and octave sweeps.
///
/// Tags: [contract,solver,numerical]
#[test]
fn frequencies_per_mode() {
    let lin = generate_frequencies(&AcSweep::new(2.0, 10.0, 2, ACMode::Lin));
    assert_eq!(lin, vec![2.0, 6.0, 10.0]);

    let dec = generate_frequencies(&AcSweep::new(2.0, 200.0, 2, ACMode::Dec));
    let expected_dec = [2.0, 20.0, 200.0];
    dec.iter().zip(expected_dec.iter()).for_each(|(got, want)| {
        assert!(
            (got - want).abs() < 1e-9 * want.max(1.0),
            "dec: {got} vs {want}"
        )
    });

    let oct = generate_frequencies(&AcSweep::new(2.0, 8.0, 2, ACMode::Oct));
    let expected_oct = [2.0, 4.0, 8.0];
    oct.iter().zip(expected_oct.iter()).for_each(|(got, want)| {
        assert!(
            (got - want).abs() < 1e-9 * want.max(1.0),
            "oct: {got} vs {want}"
        )
    });
}

/// [AC analysis] OP voltages keep only voltage variables
///
/// **Given** variables [branch (Ampere), node1 (Volt), node2 (Volt)], OP
/// values for all three plus an out-of-range index
/// **When** `extract_op_voltages_from_op_result` is called
/// **Then** the map contains only node1/node2 with their values
///
/// **Mutation coverage**
/// - `src/sim/ac.rs` - `extract_op_voltages_from_op_result`
///   (kills `==` -> `!=` on the unit filter and the `Ok(HashMap::new())`
///   FnValue replacement)
///
/// **Characterization**
/// - Only voltage-unit variables survive, with their values; branch and out-of-range entries dropped.
///
/// Tags: [contract,solver]
#[test]
fn op_voltages_keep_only_voltage_variables() {
    let variables = vec![
        Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0),
        Variable::new(Arc::from("1"), Unit::Volt, 1),
        Variable::new(Arc::from("2"), Unit::Volt, 2),
    ];
    let op_data = vec![(0, 0.5), (1, 5.0), (2, 3.3), (9, 42.0)];
    let voltages = extract_op_voltages_from_op_result(&op_data, &variables).expect("extract");
    assert_eq!(voltages.len(), 2);
    assert_eq!(voltages.get("1"), Some(&5.0));
    assert_eq!(voltages.get("2"), Some(&3.3));
}

/// [AC analysis] missing node voltage falls back to ground
///
/// **Given** a voltage map containing only node "1"
/// **When** `get_node_voltage` is asked for "1", "missing" and None
/// **Then** it returns the stored value, 0.0 and 0.0
///
/// **Mutation coverage**
/// - `src/sim/ac.rs` - `get_node_voltage`
///   (kills the `Numeric` -> default FnValue replacement)
///
/// **Characterization**
/// - Known node returns its value; missing node and None both fall back to 0.
///
/// Tags: [contract,solver,boundary]
#[test]
fn node_voltage_defaults_to_ground() {
    let voltages = voltage_map(&[("1", 5.0)]);
    assert_eq!(get_node_voltage(&voltages, Some(Arc::from("1"))), 5.0);
    assert_eq!(get_node_voltage(&voltages, Some(Arc::from("missing"))), 0.0);
    assert_eq!(get_node_voltage(&voltages, None), 0.0);
}

/// [AC analysis] diode bias is the anode-cathode difference
///
/// **Given** a diode with anode at 1.0 V and cathode at 0.4 V, one with a
/// grounded cathode and one with both terminals grounded
/// **When** `diode_voltage` is called
/// **Then** it returns 0.6, 1.0 and None respectively
///
/// **Mutation coverage**
/// - `src/sim/ac.rs` - `diode_voltage`
///   (kills the `Some(Default::default())` FnValue replacement and `-` ->
///   `+`; the grounded case kills `&&` -> `||`)
///
/// **Characterization**
/// - Bias is anode minus cathode; grounded anode-only reads the node, fully grounded yields None.
///
/// Tags: [contract,solver,numerical]
#[test]
fn diode_bias_voltage() {
    let voltages = voltage_map(&[("A", 1.0), ("K", 0.4)]);
    let diode = DiodeBundle::new(
        Arc::from("D1"),
        Some(node("A")),
        Some(node("K")),
        Some(DiodeOptions::default()),
        None,
    );
    let v_d = diode_voltage(&diode, &voltages).expect("bias");
    assert!((v_d - 0.6).abs() < 1e-12, "v_d = {v_d}");

    let anode_only = DiodeBundle::new(
        Arc::from("D2"),
        Some(node("A")),
        None,
        Some(DiodeOptions::default()),
        None,
    );
    let v_d = diode_voltage(&anode_only, &voltages).expect("bias");
    assert!((v_d - 1.0).abs() < 1e-12, "v_d = {v_d}");

    let grounded = DiodeBundle::new(
        Arc::from("D3"),
        None,
        None,
        Some(DiodeOptions::default()),
        None,
    );
    assert_eq!(diode_voltage(&grounded, &voltages), None);
}

/// [AC analysis] BJT0 bias is (v_be, v_ce)
///
/// **Given** a BJT0 with base 0.7 V, collector 5.0 V, emitter 0.2 V, one
/// with only the base connected and one fully grounded
/// **When** `bjt_bias` is called
/// **Then** it returns (0.5, 4.8), (0.7, 0.0) and None respectively
///
/// **Mutation coverage**
/// - `src/sim/ac.rs` - `bjt_bias`
///   (kills the `None`/`Some(Default)` FnValue replacements, `&&` -> `||`
///   and the `-` arithmetic replacements)
///
/// **Characterization**
/// - v_be and v_ce from node voltages; base-only and fully grounded cases.
///
/// Tags: [contract,solver,numerical]
#[test]
fn bjt0_bias_voltages() {
    let voltages = voltage_map(&[("B", 0.7), ("C", 5.0), ("E", 0.2)]);
    let bjt = Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(node("B")),
        Some(node("C")),
        Some(node("E")),
        Some(Bjt0Options::default()),
        None,
    );
    let (v_be, v_ce) = bjt_bias(&bjt, &voltages).expect("bias");
    assert!((v_be - 0.5).abs() < 1e-12, "v_be = {v_be}");
    assert!((v_ce - 4.8).abs() < 1e-12, "v_ce = {v_ce}");

    let base_only = Bjt0Bundle::new(
        Arc::from("Q2"),
        Some(node("B")),
        None,
        None,
        Some(Bjt0Options::default()),
        None,
    );
    let (v_be, v_ce) = bjt_bias(&base_only, &voltages).expect("bias");
    assert!((v_be - 0.7).abs() < 1e-12, "v_be = {v_be}");
    assert!((v_ce - 0.0).abs() < 1e-12, "v_ce = {v_ce}");

    let grounded = Bjt0Bundle::new(
        Arc::from("Q3"),
        None,
        None,
        None,
        Some(Bjt0Options::default()),
        None,
    );
    assert_eq!(bjt_bias(&grounded, &voltages), None);
}

/// [AC analysis] BJT1 bias is (v_be, v_bc)
///
/// **Given** a BJT1 with base 0.7 V, collector 5.0 V, emitter 0.2 V and one
/// fully grounded
/// **When** `bjt1_bias` is called
/// **Then** it returns (0.5, -4.3) and None respectively
///
/// **Mutation coverage**
/// - `src/sim/ac.rs` - `bjt1_bias`
///   (kills the `Some(Default)` FnValue replacement, `&&` -> `||` and the
///   `-` arithmetic replacements)
///
/// **Characterization**
/// - v_be and v_bc from node voltages; base-only and fully grounded cases.
///
/// Tags: [contract,solver,numerical]
#[test]
fn bjt1_bias_voltages() {
    let voltages = voltage_map(&[("B", 0.7), ("C", 5.0), ("E", 0.2)]);
    let bjt = Bjt1Bundle::new(
        Arc::from("Q1"),
        Some(node("B")),
        Some(node("C")),
        Some(node("E")),
        None,
    );
    let (v_be, v_bc) = bjt1_bias(&bjt, &voltages).expect("bias");
    assert!((v_be - 0.5).abs() < 1e-12, "v_be = {v_be}");
    assert!((v_bc - (-4.3)).abs() < 1e-12, "v_bc = {v_bc}");

    let base_only = Bjt1Bundle::new(Arc::from("Q2"), Some(node("B")), None, None, None);
    let (v_be, v_bc) = bjt1_bias(&base_only, &voltages).expect("bias");
    assert!((v_be - 0.7).abs() < 1e-12, "v_be = {v_be}");
    assert!((v_bc - 0.7).abs() < 1e-12, "v_bc = {v_bc}");

    let grounded = Bjt1Bundle::new(Arc::from("Q3"), None, None, None, None);
    assert_eq!(bjt1_bias(&grounded, &voltages), None);
}

/// [AC analysis] MOS bias is (v_gs, v_ds)
///
/// **Given** a MOSFET with gate 2.0 V, drain 5.0 V, source 1.0 V, one with
/// only the gate connected and one fully grounded
/// **When** `mos_bias` is called
/// **Then** it returns (1.0, 4.0), (2.0, 0.0) and None respectively
///
/// **Mutation coverage**
/// - `src/sim/ac.rs` - `mos_bias`
///   (kills the `None`/`Some(Default)` FnValue replacements, `&&` -> `||`
///   and the `-` arithmetic replacements)
///
/// **Characterization**
/// - v_gs and v_ds from node voltages; gate-only and fully grounded cases.
///
/// Tags: [contract,solver,numerical]
#[test]
fn mos_bias_voltages() {
    let voltages = voltage_map(&[("G", 2.0), ("D", 5.0), ("S", 1.0)]);
    let mos = Mos0Bundle::new(
        Arc::from("M1"),
        Some(node("G")),
        Some(node("D")),
        Some(node("S")),
        None,
        Some(Mos0Options::default()),
    );
    let (v_gs, v_ds) = mos_bias(&mos, &voltages).expect("bias");
    assert!((v_gs - 1.0).abs() < 1e-12, "v_gs = {v_gs}");
    assert!((v_ds - 4.0).abs() < 1e-12, "v_ds = {v_ds}");

    let gate_only = Mos0Bundle::new(
        Arc::from("M2"),
        Some(node("G")),
        None,
        None,
        None,
        Some(Mos0Options::default()),
    );
    let (v_gs, v_ds) = mos_bias(&gate_only, &voltages).expect("bias");
    assert!((v_gs - 2.0).abs() < 1e-12, "v_gs = {v_gs}");
    assert!((v_ds - 0.0).abs() < 1e-12, "v_ds = {v_ds}");

    let grounded = Mos0Bundle::new(
        Arc::from("M3"),
        None,
        None,
        None,
        None,
        Some(Mos0Options::default()),
    );
    assert_eq!(mos_bias(&grounded, &voltages), None);
}

/// [AC analysis] JFET bias is (v_g, v_d, v_s)
///
/// **Given** a JFET with gate 1.0 V, drain 5.0 V, source 0.5 V and one
/// fully grounded
/// **When** `jfet_bias` is called
/// **Then** it returns (1.0, 5.0, 0.5) and None respectively
///
/// **Mutation coverage**
/// - `src/sim/ac.rs` - `jfet_bias`
///   (kills the `None`/`Some(Default)` FnValue replacements and `&&` -> `||`)
///
/// **Characterization**
/// - Exact (v_g, v_d, v_s) tuple, missing terminals as 0 and grounded as None.
///
/// Tags: [contract,solver,numerical]
#[test]
fn jfet_bias_voltages() {
    let voltages = voltage_map(&[("G", 1.0), ("D", 5.0), ("S", 0.5)]);
    let jfet = Jfet0Bundle {
        name: Arc::from("J1"),
        drain: Some(node("D")),
        gate: Some(node("G")),
        source: Some(node("S")),
        model_name: None,
        options: JfetOptions::default(),
        channel: ChannelType::NChannel,
        ac_mode: None,
    };
    assert_eq!(jfet_bias(&jfet, &voltages), Some((1.0, 5.0, 0.5)));

    let gate_only = Jfet0Bundle {
        drain: None,
        source: None,
        ..jfet
    };
    assert_eq!(jfet_bias(&gate_only, &voltages), Some((1.0, 0.0, 0.0)));

    let grounded = Jfet0Bundle {
        name: Arc::from("J2"),
        drain: None,
        gate: None,
        source: None,
        model_name: None,
        options: JfetOptions::default(),
        channel: ChannelType::NChannel,
        ac_mode: None,
    };
    assert_eq!(jfet_bias(&grounded, &voltages), None);
}

/// [AC analysis] small-signal extraction fills the parameter slots
///
/// **Given** biased BJT0, MOS0 and JFET0 elements
/// **When** `process_element_for_small_signal` is called
/// **Then** the matching parameter vectors hold an entry for index 0
///
/// **Mutation coverage**
/// - `src/sim/ac.rs` - `process_element_for_small_signal`
///   (kills the `Element::Bjt0`/`Element::Mos0`/`Element::Jfet0` match-arm
///   deletions)
///
/// **Characterization**
/// - Only checks that a parameter slot is Some for each device kind; values are not asserted.
///
/// Tags: [contract,solver,fragile]
#[test]
fn small_signal_extraction_fills_slots() {
    let voltages = voltage_map(&[
        ("B", 0.7),
        ("C", 5.0),
        ("E", 0.2),
        ("G", 2.0),
        ("D", 5.0),
        ("S", 1.0),
    ]);

    let bjt = Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(node("B")),
        Some(node("C")),
        Some(node("E")),
        Some(Bjt0Options::default()),
        None,
    );
    let mut params = SmallSignalParams::new();
    process_element_for_small_signal(
        &Element::Bjt0(bjt),
        &voltages,
        &[],
        &mut params,
        0,
        TEST_TEMP,
    );
    assert!(params.get_bjt_params(0).is_some(), "BJT0 params");

    let mos = Mos0Bundle::new(
        Arc::from("M1"),
        Some(node("G")),
        Some(node("D")),
        Some(node("S")),
        None,
        Some(Mos0Options::default()),
    );
    let mut params = SmallSignalParams::new();
    process_element_for_small_signal(
        &Element::Mos0(mos),
        &voltages,
        &[],
        &mut params,
        0,
        TEST_TEMP,
    );
    assert!(params.get_mos_params(0).is_some(), "MOS0 params");

    let jfet = Jfet0Bundle {
        name: Arc::from("J1"),
        drain: Some(node("D")),
        gate: Some(node("G")),
        source: Some(node("S")),
        model_name: None,
        options: JfetOptions::default(),
        channel: ChannelType::NChannel,
        ac_mode: None,
    };
    let mut params = SmallSignalParams::new();
    process_element_for_small_signal(
        &Element::Jfet0(jfet),
        &voltages,
        &[],
        &mut params,
        0,
        TEST_TEMP,
    );
    assert!(params.get_jfet_params(0).is_some(), "JFET0 params");
}

/// [AC analysis] BJT1 small-signal uses the thermal voltage
///
/// **Given** a BJT1 biased at v_be = 0.5 V, v_bc = -4.3 V and T = 300 K
/// **When** `process_element_for_small_signal` is called
/// **Then** its parameters equal `ac_params(v_be, v_bc, kT/q)`
///
/// **Mutation coverage**
/// - `src/sim/ac.rs` - `process_element_for_small_signal`
///   (kills the `*`/`/` arithmetic replacements in `vt = KB * temp / ELE_CHRG`)
///
/// **Characterization**
/// - Derives the expected params by calling the same production ac_params;
/// - only the bias extraction and vt arithmetic are independent.
///
/// Tags: [mirror,solver,fragile]
#[test]
fn bjt1_small_signal_uses_thermal_voltage() {
    let voltages = voltage_map(&[("B", 0.7), ("C", 5.0), ("E", 0.2)]);
    let bjt = Bjt1Bundle::new(
        Arc::from("Q1"),
        Some(node("B")),
        Some(node("C")),
        Some(node("E")),
        None,
    );
    let mut params = SmallSignalParams::new();
    process_element_for_small_signal(
        &Element::Bjt1(bjt.clone()),
        &voltages,
        &[],
        &mut params,
        0,
        TEST_TEMP,
    );
    let got = params.get_bjt_params(0).expect("params");
    let expected = bjt.ac_params(0.5, -4.3, KB * TEST_TEMP / ELE_CHRG);
    assert_bjt_params_close(got, &expected);
}

/// [AC analysis] linearization switches nonlinear devices into AC mode
///
/// **Given** BJT0, MOS0 and JFET0 elements with extracted small-signal
/// parameters
/// **When** `linearize_element_for_ac` is called
/// **Then** each element reports AC mode after the call
///
/// **Mutation coverage**
/// - `src/sim/ac.rs` - `linearize_element_for_ac`
///   (kills the `Element::Bjt0`/`Element::Mos0`/`Element::Jfet0` match-arm
///   deletions)
///
/// **Characterization**
/// - Each nonlinear device must report AC mode after linearization; parameter values are not checked.
///
/// Tags: [contract,solver]
#[test]
fn linearization_sets_ac_mode() {
    let voltages = voltage_map(&[
        ("B", 0.7),
        ("C", 5.0),
        ("E", 0.2),
        ("G", 2.0),
        ("D", 5.0),
        ("S", 1.0),
    ]);

    let bjt = Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(node("B")),
        Some(node("C")),
        Some(node("E")),
        Some(Bjt0Options::default()),
        None,
    );
    let mut params = SmallSignalParams::new();
    process_element_for_small_signal(
        &Element::Bjt0(bjt.clone()),
        &voltages,
        &[],
        &mut params,
        0,
        TEST_TEMP,
    );
    let mut element = Element::Bjt0(bjt);
    linearize_element_for_ac(&mut element, &params, 0);
    match element {
        Element::Bjt0(bjt) => assert!(bjt.is_in_ac_mode(), "BJT0 AC mode"),
        _ => unreachable!(),
    }

    let mos = Mos0Bundle::new(
        Arc::from("M1"),
        Some(node("G")),
        Some(node("D")),
        Some(node("S")),
        None,
        Some(Mos0Options::default()),
    );
    let mut params = SmallSignalParams::new();
    process_element_for_small_signal(
        &Element::Mos0(mos.clone()),
        &voltages,
        &[],
        &mut params,
        0,
        TEST_TEMP,
    );
    let mut element = Element::Mos0(mos);
    linearize_element_for_ac(&mut element, &params, 0);
    match element {
        Element::Mos0(mos) => assert!(mos.is_in_ac_mode(), "MOS0 AC mode"),
        _ => unreachable!(),
    }

    let jfet = Jfet0Bundle {
        name: Arc::from("J1"),
        drain: Some(node("D")),
        gate: Some(node("G")),
        source: Some(node("S")),
        model_name: None,
        options: JfetOptions::default(),
        channel: ChannelType::NChannel,
        ac_mode: None,
    };
    let mut params = SmallSignalParams::new();
    process_element_for_small_signal(
        &Element::Jfet0(jfet.clone()),
        &voltages,
        &[],
        &mut params,
        0,
        TEST_TEMP,
    );
    let mut element = Element::Jfet0(jfet);
    linearize_element_for_ac(&mut element, &params, 0);
    match element {
        Element::Jfet0(jfet) => assert!(jfet.ac_mode.is_some(), "JFET0 AC mode"),
        _ => unreachable!(),
    }
}
