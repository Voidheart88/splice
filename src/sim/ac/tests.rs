//! Unit tests for the AC small-signal helpers.

use super::*;

/// Build an OP voltage map from (node name, value) pairs.
fn voltage_map(entries: &[(&str, Numeric)]) -> HashMap<Arc<str>, Numeric> {
    entries
        .iter()
        .map(|(name, value)| (Arc::from(*name), *value))
        .collect()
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
