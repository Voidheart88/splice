//! Tests for backend pipeline transformation

use crate::backends::pipeline::*;
use crate::models::{Unit, Variable};
use crate::sim::simulation_result::VariableTable;

/// Test operating point output preparation
///
/// **Given** operating point data with two variables
/// **When** prepare_op_output() is called
/// **Then** OutputData should have correct analysis type and dimensions
///
/// **Characterization**
/// - Checks analysis type and variable/point dimensions for OP output.
///
/// Tags: [contract,backend]
#[test]
fn test_prepare_op_output() {
    // Given: operating point data with two variables
    let data = vec![(0, 5.0), (1, 3.3)];
    let variables = VariableTable::new(&[
        Variable::new("V1".into(), Unit::Volt, 0),
        Variable::new("V2".into(), Unit::Volt, 1),
    ]);

    // When: prepare_op_output() is called
    let output = prepare_op_output(&data, &variables).expect("prepare_op_output");

    // Then: OutputData should have correct analysis type and dimensions
    assert_eq!(output.analysis_type, "op");
    assert_eq!(output.num_variables(), 2);
    assert_eq!(output.num_points(), 1);
}

/// Test transient output preparation
///
/// **Given** transient data with time points and values
/// **When** prepare_tran_output() is called
/// **Then** OutputData should have correct metadata with time points
///
/// **Characterization**
/// - Checks dimensions and that the TRAN metadata carries the input time points.
///
/// Tags: [contract,backend]
#[test]
fn test_prepare_tran_output() {
    // Given: transient data with time points and values
    let data = vec![(0.0, vec![(0, 0.0)]), (1.0, vec![(0, 1.0)])];
    let variables = VariableTable::new(&[Variable::new("V1".into(), Unit::Volt, 0)]);

    // When: prepare_tran_output() is called
    let output = prepare_tran_output(&data, &variables).expect("prepare_tran_output");

    // Then: OutputData should have correct analysis type and dimensions
    assert_eq!(output.analysis_type, "tran");
    assert_eq!(output.num_variables(), 1);
    assert_eq!(output.num_points(), 2);

    // Then: metadata should contain correct time points
    if let Some(Metadata::Tran { time_points }) = output.metadata {
        assert_eq!(time_points.len(), 2);
        assert_eq!(time_points[0], 0.0);
        assert_eq!(time_points[1], 1.0);
    } else {
        panic!("Expected Tran metadata");
    }
}

/// Test OutputData structure creation
///
/// **Given** custom analysis type, variables, and data
/// **When** OutputData::new() is called
/// **Then** the structure should store all fields correctly
///
/// **Characterization**
/// - Checks OutputData stores its fields and computes dimensions.
///
/// Tags: [contract,backend]
#[test]
fn test_output_data_structure() {
    // Given: custom analysis type, variables, and data
    let output = OutputData::new(
        "test".to_string(),
        vec![OutputVariable {
            name: "V(1)".to_string(),
            unit: "V".to_string(),
        }],
        vec![vec![1.0, 2.0, 3.0]],
        None,
    );

    // Then: the structure should store all fields correctly
    assert_eq!(output.analysis_type, "test");
    assert_eq!(output.num_variables(), 1);
    assert_eq!(output.num_points(), 1);
    assert_eq!(output.data[0].len(), 3);
}
