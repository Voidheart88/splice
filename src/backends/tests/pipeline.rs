//! Tests for backend pipeline transformation

use crate::backends::pipeline::*;
use crate::models::{Unit, Variable};

#[test]
fn test_prepare_op_output() {
    // Test operating point output preparation
    let data = vec![
        (Variable::new("V1".into(), Unit::Volt, 0), 5.0),
        (Variable::new("V2".into(), Unit::Volt, 1), 3.3),
    ];
    
    let output = prepare_op_output(&data);
    
    assert_eq!(output.analysis_type, "op");
    assert_eq!(output.num_variables(), 2);
    assert_eq!(output.num_points(), 1);
}

#[test]
fn test_prepare_tran_output() {
    // Test transient output preparation
    let data = vec![
        (0.0, vec![
            (Variable::new("V1".into(), Unit::Volt, 0), 0.0),
        ]),
        (1.0, vec![
            (Variable::new("V1".into(), Unit::Volt, 0), 1.0),
        ]),
    ];
    
    let output = prepare_tran_output(&data);
    
    assert_eq!(output.analysis_type, "tran");
    assert_eq!(output.num_variables(), 1);
    assert_eq!(output.num_points(), 2);
    
    // Check metadata
    if let Some(Metadata::Tran { time_points }) = output.metadata {
        assert_eq!(time_points.len(), 2);
        assert_eq!(time_points[0], 0.0);
        assert_eq!(time_points[1], 1.0);
    } else {
        panic!("Expected Tran metadata");
    }
}

#[test]
fn test_output_data_structure() {
    let output = OutputData::new(
        "test".to_string(),
        vec![OutputVariable {
            name: "V(1)".to_string(),
            unit: "V".to_string(),
        }],
        vec![vec![1.0, 2.0, 3.0]],
        None,
    );
    
    assert_eq!(output.analysis_type, "test");
    assert_eq!(output.num_variables(), 1);
    assert_eq!(output.num_points(), 1);
    assert_eq!(output.data[0].len(), 3);
}
