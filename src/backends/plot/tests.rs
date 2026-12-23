use super::*;
use crate::backends::pipeline::{OutputData, OutputVariable};

/// Test PlotBackend creation with custom parameters
///
/// **Given** custom output directory and prefix strings
/// **When** PlotBackend::new() is called with these parameters
/// **Then** the backend should store them correctly
///
/// **Characterization**
/// - Constructor stores the given output dir and prefix.
///
/// Tags: [contract,backend]
#[test]
fn test_plot_backend_creation() {
    // Given: custom output directory and prefix strings
    // When: PlotBackend::new() is called with these parameters
    let backend = PlotBackend::new("plots".into(), "test".into());
    // Then: the backend should store them correctly
    assert_eq!(backend.output_dir, "plots");
    assert_eq!(backend.prefix, "test");
}

/// Test PlotBackend default initialization
///
/// **Given** no explicit parameters
/// **When** PlotBackend::default() is called
/// **Then** default values should be used
///
/// **Characterization**
/// - Asserts the documented default directory and prefix.
///
/// Tags: [contract,backend]
#[test]
fn test_plot_backend_default() {
    // Given: no explicit parameters
    // When: PlotBackend::default() is called
    let backend = PlotBackend::default();
    // Then: default values should be used
    assert_eq!(backend.output_dir, "plots");
    assert_eq!(backend.prefix, "output");
}

/// Test PlotBackend with empty OP data
///
/// **Given** a PlotBackend and empty OP OutputData
/// **When** output_data() is called with empty data
/// **Then** it should succeed (no-op for empty data)
///
/// **Characterization**
/// - Empty OP data must be accepted as a no-op; boundary case for output_data.
///
/// Tags: [contract,backend,boundary]
#[test]
fn test_op_data_empty() {
    // Given: a PlotBackend and empty OP OutputData
    let backend = PlotBackend::new("plots".into(), "test".into());
    let data = OutputData::new("op".into(), vec![], vec![], None);
    // When: output_data() is called with empty data
    let result = backend.output_data(data);
    // Then: it should succeed (no-op for empty data)
    assert!(result.is_ok());
}

/// Test PlotBackend DC analysis with missing metadata
///
/// **Given** a PlotBackend and DC OutputData without metadata
/// **When** output_data() is called
/// **Then** it should return an error
///
/// **Characterization**
/// - DC data without metadata must error; checks the rule, not the error kind.
///
/// Tags: [contract,backend,boundary]
#[test]
fn test_dc_data_missing_metadata() {
    // Given: a PlotBackend and DC OutputData without metadata
    let backend = PlotBackend::new("plots".into(), "test".into());
    let variables = vec![OutputVariable {
        name: "V(1)".into(),
        unit: "V".into(),
    }];
    let data = OutputData::new("dc".into(), variables, vec![vec![1.0, 2.0]], None);
    // When: output_data() is called
    let result = backend.output_data(data);
    // Then: it should return an error
    assert!(result.is_err());
}

/// Test PlotBackend AC analysis with missing metadata
///
/// **Given** a PlotBackend and AC OutputData without metadata
/// **When** output_data() is called
/// **Then** it should return an error
///
/// **Characterization**
/// - AC data without metadata must error; checks the rule, not the error kind.
///
/// Tags: [contract,backend,boundary]
#[test]
fn test_ac_data_missing_metadata() {
    // Given: a PlotBackend and AC OutputData without metadata
    let backend = PlotBackend::new("plots".into(), "test".into());
    let variables = vec![OutputVariable {
        name: "V(1)".into(),
        unit: "V".into(),
    }];
    let data = OutputData::new("ac".into(), variables, vec![vec![1.0, 2.0]], None);
    // When: output_data() is called
    let result = backend.output_data(data);
    // Then: it should return an error
    assert!(result.is_err());
}

/// Test PlotBackend TRAN analysis with missing metadata
///
/// **Given** a PlotBackend and TRAN OutputData without metadata
/// **When** output_data() is called
/// **Then** it should return an error
///
/// **Characterization**
/// - TRAN data without metadata must error; checks the rule, not the error kind.
///
/// Tags: [contract,backend,boundary]
#[test]
fn test_tran_data_missing_metadata() {
    // Given: a PlotBackend and TRAN OutputData without metadata
    let backend = PlotBackend::new("plots".into(), "test".into());
    let variables = vec![OutputVariable {
        name: "V(1)".into(),
        unit: "V".into(),
    }];
    let data = OutputData::new("tran".into(), variables, vec![vec![1.0, 2.0]], None);
    // When: output_data() is called
    let result = backend.output_data(data);
    // Then: it should return an error
    assert!(result.is_err());
}

/// Test PlotBackend with unknown analysis type
///
/// **Given** a PlotBackend and OutputData with unknown analysis type
/// **When** output_data() is called
/// **Then** it should return an error
///
/// **Characterization**
/// - Unknown analysis type must error instead of being plotted.
///
/// Tags: [contract,backend,boundary]
#[test]
fn test_unknown_analysis_type() {
    // Given: a PlotBackend and OutputData with unknown analysis type
    let backend = PlotBackend::new("plots".into(), "test".into());
    let data = OutputData::new("unknown".into(), vec![], vec![], None);
    // When: output_data() is called
    let result = backend.output_data(data);
    // Then: it should return an error
    assert!(result.is_err());
}
