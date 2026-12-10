//! Tests for simulation result serialization

use std::sync::Arc;

use crate::models::Unit;
use crate::models::Variable;
use crate::sim::simulation_result::Sim;
use num::Complex;

/// OP Result Serialization Test
///
/// **Given** a Sim::Op with a single variable (node1, 1.23V)
/// **When** serialized to JSON
/// **Then** JSON contains "type":"op" and the value "1.23"
#[test]
fn test_serialize_op() {
    // Given: OP result with single variable
    let var = Variable::new(Arc::from("node1"), Unit::Volt, 0);
    let sim = Sim::Op(vec![(var, 1.23)]);

    // When: serialized to JSON
    let json = serde_json::to_string(&sim).unwrap();

    // Then: JSON contains expected type and value
    assert!(json.contains(r#""type":"op""#));
    assert!(json.contains("1.23"));
}

/// DC Result Serialization Test
///
/// **Given** a Sim::Dc with a single sweep point (node1, 0.5V)
/// **When** serialized to JSON
/// **Then** JSON contains "type":"dc" and the value "0.5"
#[test]
fn test_serialize_dc() {
    // Given: DC result with single sweep point
    let var = Variable::new(Arc::from("node1"), Unit::Volt, 0);
    let sim = Sim::Dc(crate::sim::simulation_result::DcResult {
        parameter: Arc::from("V1"),
        values: vec![0.0],
        steps: vec![vec![(var, 0.5)]],
        second_parameter: None,
        second_values: None,
    });

    // When: serialized to JSON
    let json = serde_json::to_string(&sim).unwrap();

    // Then: JSON contains expected type and value
    assert!(json.contains(r#""type":"dc""#));
    assert!(json.contains("0.5"));
}

/// Transient Result Serialization Test
///
/// **Given** a Sim::Tran with a single time point (t=0.001s, node1=2.5V)
/// **When** serialized to JSON
/// **Then** JSON contains "type":"tran" and the value "2.5"
#[test]
fn test_serialize_tran() {
    // Given: Transient result with single time point
    let var = Variable::new(Arc::from("node1"), Unit::Volt, 0);
    let sim = Sim::Tran(vec![(0.001, vec![(var, 2.5)])]);

    // When: serialized to JSON
    let json = serde_json::to_string(&sim).unwrap();

    // Then: JSON contains expected type and value
    assert!(json.contains(r#""type":"tran""#));
    assert!(json.contains("2.5"));
}

/// AC Result Serialization Test
///
/// **Given** a Sim::Ac with a single frequency point (f=1000Hz, node1=1.0-0.5i)
/// **When** serialized to JSON
/// **Then** JSON contains "type":"ac" and the frequency "1000"
#[test]
fn test_serialize_ac() {
    // Given: AC result with single frequency point
    let var = Variable::new(Arc::from("node1"), Unit::Volt, 0);
    let sim = Sim::Ac(vec![(1000.0, vec![(var, Complex::new(1.0, -0.5))])]);

    // When: serialized to JSON
    let json = serde_json::to_string(&sim).unwrap();

    // Then: JSON contains expected type and frequency
    assert!(json.contains(r#""type":"ac""#));
    assert!(json.contains("1000"));
}
