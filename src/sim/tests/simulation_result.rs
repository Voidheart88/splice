//! Tests for simulation result serialization

use std::sync::Arc;

use crate::models::{Unit, Variable};
use crate::sim::simulation_result::DcResult;
use crate::sim::simulation_result::Sim;
use crate::sim::simulation_result::VariableTable;
use num::Complex;

/// OP Result Serialization Test
///
/// **Given** a Sim::Op with a single variable (node1, 1.23V)
/// **When** serialized to JSON
/// **Then** JSON contains "type":"op" and the value "1.23"
///
/// **Characterization**
/// - Catches a changed serde tag or value formatting for OP results;
///   the oracle is a substring check of the JSON text, coupled to the
///   serializer's exact formatting rather than a round-trip.
///
/// Tags: [contract,serialization,fragile]
#[test]
fn test_serialize_op() {
    // Given: OP result with single variable
    let sim = Sim::Op(vec![(0, 1.23)]);

    // When: serialized to JSON
    let json = serde_json::to_string(&sim).expect("serialization");

    // Then: JSON contains expected type and value
    assert!(json.contains(r#""type":"op""#));
    assert!(json.contains("1.23"));
}

/// DC Result Serialization Test
///
/// **Given** a Sim::Dc with a single sweep point (node1, 0.5V)
/// **When** serialized to JSON
/// **Then** JSON contains "type":"dc" and the value "0.5"
///
/// **Characterization**
/// - Catches a changed DC serde tag or dropped sweep value; substring
///   oracle on JSON text, not a round-trip.
///
/// Tags: [contract,serialization,fragile]
#[test]
fn test_serialize_dc() {
    // Given: DC result with single sweep point
    let sim = Sim::Dc(DcResult {
        parameter: Arc::from("V1"),
        values: vec![0.0],
        steps: vec![vec![(0, 0.5)]],
        second_parameter: None,
        second_values: None,
    });

    // When: serialized to JSON
    let json = serde_json::to_string(&sim).expect("serialization");

    // Then: JSON contains expected type and value
    assert!(json.contains(r#""type":"dc""#));
    assert!(json.contains("0.5"));
}

/// Transient Result Serialization Test
///
/// **Given** a Sim::Tran with a single time point (t=0.001s, node1=2.5V)
/// **When** serialized to JSON
/// **Then** JSON contains "type":"tran" and the value "2.5"
///
/// **Characterization**
/// - Catches a changed transient serde tag or dropped time point;
///   substring oracle on JSON text, not a round-trip.
///
/// Tags: [contract,serialization,fragile]
#[test]
fn test_serialize_tran() {
    // Given: Transient result with single time point
    let sim = Sim::Tran(vec![(0.001, vec![(0, 2.5)])]);

    // When: serialized to JSON
    let json = serde_json::to_string(&sim).expect("serialization");

    // Then: JSON contains expected type and value
    assert!(json.contains(r#""type":"tran""#));
    assert!(json.contains("2.5"));
}

/// AC Result Serialization Test
///
/// **Given** a Sim::Ac with a single frequency point (f=1000Hz, node1=1.0-0.5i)
/// **When** serialized to JSON
/// **Then** JSON contains "type":"ac" and the frequency "1000"
///
/// **Characterization**
/// - Catches a changed AC serde tag or dropped frequency; substring
///   oracle, and only the frequency (not the complex value) is checked.
///
/// Tags: [contract,serialization,fragile]
#[test]
fn test_serialize_ac() {
    // Given: AC result with single frequency point
    let sim = Sim::Ac(vec![(1000.0, vec![(0, Complex::new(1.0, -0.5))])]);

    // When: serialized to JSON
    let json = serde_json::to_string(&sim).expect("serialization");

    // Then: JSON contains expected type and frequency
    assert!(json.contains(r#""type":"ac""#));
    assert!(json.contains("1000"));
}

/// Variable table length and emptiness
///
/// **Given** an empty and a two-entry variable table
/// **When** `len` and `is_empty` are called
/// **Then** they report 0/true and 2/false
///
/// **Mutation coverage**
/// - `src/sim/simulation_result.rs` - `VariableTable::len`,
///   `VariableTable::is_empty`
///   (kills the constant FnValue replacements)
///
/// **Characterization**
/// - Catches constant len/is_empty returns; the oracle compares the
///   empty and two-entry cases directly and is independent of internals.
///
/// Tags: [invariant,results,boundary]
#[test]
fn test_variable_table_len_and_is_empty() {
    let empty = VariableTable::new(&[]);
    assert_eq!(empty.len(), 0);
    assert!(empty.is_empty());

    let two = VariableTable::new(&[
        Variable::new(Arc::from("1"), Unit::Volt, 0),
        Variable::new(Arc::from("2"), Unit::Ampere, 1),
    ]);
    assert_eq!(two.len(), 2);
    assert!(!two.is_empty());
}

/// Converting a result vector keeps every analysis
///
/// **Given** two analyses converted with `From<Vec<Sim>>`
/// **When** the results are inspected
/// **Then** both are present
///
/// **Mutation coverage**
/// - `src/sim/simulation_result.rs` -
///   `<impl From<Vec<Sim>> for SimulationResults>::from`
///   (kills the `Default::default()` FnValue replacement)
///
/// **Characterization**
/// - Catches a conversion that drops analyses; the oracle checks only
///   the count, not the preserved contents.
///
/// Tags: [contract,results,boundary]
#[test]
fn test_simulation_results_from_vec_keeps_results() {
    let results: crate::sim::simulation_result::SimulationResults =
        vec![Sim::Op(vec![(0, 1.0)]), Sim::Op(vec![(0, 2.0)])].into();
    assert_eq!(results.results.len(), 2);
}
