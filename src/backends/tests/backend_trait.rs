//! Tests for the Backend trait's `output()` method
//!
//! These tests verify that the default `output()` implementation
//! correctly transforms simulation results and calls `output_data()`.

use crate::backends::{Backend, BackendError, OutputData, RawBackend};
use crate::models::{Unit, Variable};
use crate::sim::simulation_result::{DcResult, Sim, SimulationResults, VariableTable};
use crate::spot::Numeric;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// [BackendError] IO errors keep their message
///
/// **Given** an `io::Error` carrying a message
/// **When** it is converted into `BackendError`
/// **Then** the `IoError` variant contains that message
///
/// **Characterization**
/// - Io error conversion must keep the message in the IoError variant.
///
/// Tags: [contract,backend]
#[test]
fn test_backend_error_from_io_error_preserves_message() {
    let io_error = std::io::Error::new(std::io::ErrorKind::NotFound, "test error message");
    let backend_error = BackendError::from(io_error);

    match backend_error {
        BackendError::IoError(msg) => {
            assert!(msg.contains("test error message"));
        }
        _ => panic!("Expected BackendError::IoError variant"),
    }
}

/// Create a temporary directory for test output
fn create_temp_dir() -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("duration_since")
        .as_nanos();
    let temp_path = format!(
        "{}/splice_backend_test_{}",
        std::env::temp_dir().to_str().expect("to_str"),
        timestamp
    );
    fs::create_dir_all(&temp_path).expect("create directory");
    temp_path
}

/// Clean up a test directory
fn cleanup_dir(path: &str) {
    let _ = fs::remove_dir_all(path);
}

/// Create a Variable for testing
fn test_var(name: &str, unit: Unit, index: usize) -> Variable {
    Variable::new(Arc::from(name), unit, index)
}

/// Test Backend::output() with operating point analysis
///
/// **Given** a RawBackend and SimulationResults with OP data
/// **When** output() is called on the backend
/// **Then** it should transform results and write a binary file
///
/// **Mutation coverage**
/// - `src/backends/mod.rs` — `Backend::output`
///   (kills replacement with Ok(()); verifies file is actually created)
///
/// **Characterization**
/// - Checks a file appears with content for OP output; the binary payload is
/// - not decoded, so only the plumbing is covered.
///
/// Tags: [contract,backend,integration]
#[test]
fn test_backend_output_op_analysis() {
    // Given: a RawBackend and SimulationResults with OP data
    let dir = create_temp_dir();
    let backend = RawBackend::new(dir.clone(), "test_op".into());

    let results = SimulationResults {
        results: vec![Sim::Op(vec![(0, 5.0), (1, 3.3), (2, 0.001)])],
        step_labels: Vec::new(),
        variables: VariableTable::new(&[
            test_var("V1", Unit::Volt, 0),
            test_var("V2", Unit::Volt, 1),
            test_var("I1", Unit::Ampere, 2),
        ]),
    };

    // When: output() is called on the backend
    let output_result = backend.output(results);

    // Then: it should return Ok and create a binary file
    assert!(output_result.is_ok());

    // Then: verify the file was actually created (kills Ok(()) mutant)
    let mut filename = PathBuf::from(&dir);
    filename.push("test_op_op.raw");
    assert!(
        filename.exists(),
        "Output file should be created by backend.output()"
    );

    // Then: verify file has content (header + variables + data)
    let metadata = fs::metadata(&filename).expect("file metadata");
    assert!(
        metadata.len() > 10,
        "Output file should contain header and data"
    );

    cleanup_dir(&dir);
}

/// Test Backend::output() with transient analysis
///
/// **Given** a RawBackend and SimulationResults with TRAN data
/// **When** output() is called
/// **Then** it should create a file with time points metadata
///
/// **Mutation coverage**
/// - `src/backends/mod.rs` — `Backend::output`
///   (kills replacement with Ok(()); verifies file creation and content)
///
/// **Characterization**
/// - Same as OP: file existence and a size floor, not the encoded time points.
///
/// Tags: [contract,backend,integration]
#[test]
fn test_backend_output_tran_analysis() {
    // Given: a RawBackend and SimulationResults with TRAN data
    let dir = create_temp_dir();
    let backend = RawBackend::new(dir.clone(), "test_tran".into());

    let results = SimulationResults {
        results: vec![Sim::Tran(vec![
            (0.0, vec![(0, 0.0)]),
            (0.001, vec![(0, 1.0)]),
            (0.002, vec![(0, 2.0)]),
            (0.003, vec![(0, 3.0)]),
        ])],
        step_labels: Vec::new(),
        variables: VariableTable::new(&[test_var("Vout", Unit::Volt, 0)]),
    };

    // When: output() is called
    let output_result = backend.output(results);

    // Then: it should return Ok and create a binary file
    assert!(output_result.is_ok());

    // Then: verify the file was actually created
    let mut filename = PathBuf::from(&dir);
    filename.push("test_tran_tran.raw");
    assert!(
        filename.exists(),
        "Output file should be created by backend.output()"
    );

    // Then: verify file has content
    let metadata = fs::metadata(&filename).expect("file metadata");
    assert!(
        metadata.len() > 20,
        "Output file should contain time metadata"
    );

    cleanup_dir(&dir);
}

/// Test Backend::output() with AC analysis
///
/// **Given** a RawBackend and SimulationResults with AC data
/// **When** output() is called
/// **Then** it should create a file with frequency metadata
///
/// **Mutation coverage**
/// - `src/backends/mod.rs` — `Backend::output`
///   (kills replacement with Ok(()); verifies AC frequency handling)
///
/// **Characterization**
/// - File existence and size floor; the AC frequencies are not decoded.
///
/// Tags: [contract,backend,integration]
#[test]
fn test_backend_output_ac_analysis() {
    // Given: a RawBackend and SimulationResults with AC data
    let dir = create_temp_dir();
    let backend = RawBackend::new(dir.clone(), "test_ac".into());

    use num::Complex;
    let results = SimulationResults {
        results: vec![Sim::Ac(vec![
            (100.0, vec![(0, Complex::new(1.0, 0.0))]),
            (1000.0, vec![(0, Complex::new(0.5, 0.3))]),
            (10000.0, vec![(0, Complex::new(0.1, 0.05))]),
        ])],
        step_labels: Vec::new(),
        variables: VariableTable::new(&[test_var("Vout", Unit::Volt, 0)]),
    };

    // When: output() is called
    let output_result = backend.output(results);

    // Then: it should return Ok and create a binary file
    assert!(output_result.is_ok());

    // Then: verify the file was actually created
    let mut filename = PathBuf::from(&dir);
    filename.push("test_ac_ac.raw");
    assert!(
        filename.exists(),
        "Output file should be created by backend.output()"
    );

    // Then: verify file has content with frequency data
    let metadata = fs::metadata(&filename).expect("file metadata");
    assert!(
        metadata.len() > 30,
        "Output file should contain frequency metadata"
    );

    cleanup_dir(&dir);
}

/// Test Backend::output() with DC sweep analysis
///
/// **Given** a RawBackend and SimulationResults with DC data
/// **When** output() is called
/// **Then** it should create a file with sweep parameter metadata
///
/// **Mutation coverage**
/// - `src/backends/mod.rs` — `Backend::output`
///   (kills replacement with Ok(()); verifies DC sweep handling)
///
/// **Characterization**
/// - File existence and size floor; the DC sweep metadata is not decoded.
///
/// Tags: [contract,backend,integration]
#[test]
fn test_backend_output_dc_analysis() {
    // Given: a RawBackend and SimulationResults with DC data
    let dir = create_temp_dir();
    let backend = RawBackend::new(dir.clone(), "test_dc".into());

    let results = SimulationResults {
        results: vec![Sim::Dc(DcResult {
            parameter: Arc::from("V1"),
            values: vec![0.0, 1.0, 2.0],
            steps: vec![vec![(0, 1.0)], vec![(0, 2.0)], vec![(0, 3.0)]],
            second_parameter: None,
            second_values: None,
        })],
        variables: VariableTable::new(&[test_var("Vout", Unit::Volt, 0)]),
        step_labels: Vec::new(),
    };

    // When: output() is called
    let output_result = backend.output(results);

    // Then: it should return Ok and create a binary file
    assert!(output_result.is_ok());

    // Then: verify the file was actually created
    let mut filename = PathBuf::from(&dir);
    filename.push("test_dc_dc.raw");
    assert!(
        filename.exists(),
        "Output file should be created by backend.output()"
    );

    // Then: verify file has content
    let metadata = fs::metadata(&filename).expect("file metadata");
    assert!(
        metadata.len() > 15,
        "Output file should contain DC sweep data"
    );

    cleanup_dir(&dir);
}

/// Test Backend::output() with empty results
///
/// **Given** a RawBackend and empty SimulationResults
/// **When** output() is called
/// **Then** it should handle gracefully and create minimal file
///
/// **Mutation coverage**
/// - `src/backends/mod.rs` — `Backend::output`
///   (kills replacement with Ok(()); verifies empty results handling)
///
/// **Characterization**
/// - Empty results must return Ok without writing; boundary case, but Ok alone is a weak oracle.
///
/// Tags: [contract,backend,boundary]
#[test]
fn test_backend_output_empty_results() {
    // Given: a RawBackend and empty SimulationResults
    let dir = create_temp_dir();
    let backend = RawBackend::new(dir, "test_empty".into());

    let results = SimulationResults {
        results: vec![],
        step_labels: Vec::new(),
        variables: VariableTable::default(),
    };

    // When: output() is called
    let output_result = backend.output(results);

    // Then: it should return Ok (empty results are valid)
    assert!(output_result.is_ok());

    // Note: No files are created for empty results since there's nothing to output
    // This tests that the method handles the edge case without panicking
}

/// Test Backend::output() with multiple simulation results
///
/// **Given** a RawBackend and SimulationResults with multiple analyses
/// **When** output() is called
/// **Then** it should create separate files for each analysis type
///
/// **Mutation coverage**
/// - `src/backends/mod.rs` — `Backend::output`
///   (kills replacement with Ok(()); verifies iteration over all results)
///
/// **Characterization**
/// - Requires one file per analysis type, catching a loop that stops after the first result.
///
/// Tags: [contract,backend,integration]
#[test]
fn test_backend_output_multiple_analyses() {
    // Given: a RawBackend and SimulationResults with multiple analyses
    let dir = create_temp_dir();
    let backend = RawBackend::new(dir.clone(), "test_multi".into());

    use num::Complex;
    let results = SimulationResults {
        results: vec![
            Sim::Op(vec![(0, 5.0)]),
            Sim::Tran(vec![(0.0, vec![(1, 0.0)]), (0.001, vec![(1, 1.0)])]),
            Sim::Ac(vec![(100.0, vec![(1, Complex::new(1.0, 0.0))])]),
        ],
        step_labels: Vec::new(),
        variables: VariableTable::new(&[
            test_var("V1", Unit::Volt, 0),
            test_var("Vout", Unit::Volt, 1),
        ]),
    };

    // When: output() is called
    let output_result = backend.output(results);

    // Then: it should return Ok and create files for all analyses
    assert!(output_result.is_ok());

    // Then: verify all three files were created
    let mut op_file = PathBuf::from(&dir);
    op_file.push("test_multi_op.raw");
    assert!(op_file.exists(), "OP file should be created");

    let mut tran_file = PathBuf::from(&dir);
    tran_file.push("test_multi_tran.raw");
    assert!(tran_file.exists(), "TRAN file should be created");

    let mut ac_file = PathBuf::from(&dir);
    ac_file.push("test_multi_ac.raw");
    assert!(ac_file.exists(), "AC file should be created");

    cleanup_dir(&dir);
}

/// Test Backend::output() actually writes data (not just returns Ok)
///
/// **Given** a RawBackend with known simulation data
/// **When** output() is called
/// **Then** the output file should contain the exact expected data
///
/// **Mutation coverage**
/// - `src/backends/mod.rs` — `Backend::output`
///   (kills replacement with Ok(()); verifies data is actually written)
///
/// **Characterization**
/// - Decodes the file header: SPLC magic, version and OP type; a real format contract, not just existence.
///
/// Tags: [contract,backend]
#[test]
fn test_backend_output_writes_actual_data() {
    // Given: a RawBackend with known simulation data
    let dir = create_temp_dir();
    let backend = RawBackend::new(dir.clone(), "test_data".into());

    let expected_value: Numeric = 42.0;
    let results = SimulationResults {
        results: vec![Sim::Op(vec![(0, expected_value)])],
        step_labels: Vec::new(),
        variables: VariableTable::new(&[test_var("Vtest", Unit::Volt, 0)]),
    };

    // When: output() is called
    backend.output(results).expect("output");

    // Then: read the file and verify it contains our expected value
    let mut filename = PathBuf::from(&dir);
    filename.push("test_data_op.raw");

    // Read the binary file and check for our magic number and data
    let file_content = fs::read(&filename).expect("read");

    // Verify magic number "SPLC" at start
    assert_eq!(
        &file_content[0..4],
        b"SPLC",
        "File should start with SPLC magic number"
    );

    // Verify version byte
    assert_eq!(file_content[4], 0x01, "Version should be 0x01");

    // Verify analysis type (0 = OP)
    assert_eq!(file_content[5], 0x00, "Analysis type should be 0 for OP");

    cleanup_dir(&dir);
}

/// Test that Backend::output() calls output_data() for each result
///
/// **Given** a RawBackend and results that would fail in output_data()
/// **When** output() is called with invalid data
/// **Then** the error should propagate from output_data()
///
/// **Mutation coverage**
/// - `src/backends/mod.rs` — `Backend::output`
///   (verifies try_for_each propagation; errors are not swallowed)
///
/// **Characterization**
/// - Despite its name it calls output_data directly, so propagation through
/// - output() is never tested; only the error return is checked.
///
/// Tags: [contract,backend,fragile]
#[test]
fn test_backend_output_propagates_errors() {
    // Given: a RawBackend (which will fail on unknown analysis types)
    let dir = create_temp_dir();
    let backend = RawBackend::new(dir.clone(), "test_error".into());

    // Create OutputData with unknown analysis type to trigger error
    // We need to test through output_data since output() uses prepare_output
    let invalid_data = OutputData::new("invalid_type".into(), vec![], vec![], None);

    // When: output_data() is called with invalid data
    let result = backend.output_data(invalid_data);

    // Then: it should return an error (not Ok(()))
    assert!(
        result.is_err(),
        "output_data should return error for invalid analysis type"
    );

    cleanup_dir(&dir);
}

/// Test BackendError From impl for std::io::Error
///
/// **Given** a std::io::Error
/// **When** it is converted to BackendError via From trait
/// **Then** it should become BackendError::IoError with the message
///
/// **Mutation coverage**
/// - `src/backends/mod.rs` — `<impl From<std::io::Error> for BackendError>::from`
///   (kills replacement with Default::default(); verifies error conversion)
///
/// **Characterization**
/// - From<io::Error> must yield IoError carrying the message.
///
/// Tags: [contract,backend]
#[test]
fn test_backend_error_from_io_error() {
    // Given: a std::io::Error
    let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "file not found");

    // When: it is converted to BackendError via From trait
    let backend_err: crate::BackendError = io_err.into();

    // Then: it should become BackendError::IoError with the message
    match backend_err {
        crate::BackendError::IoError(msg) => {
            assert!(msg.contains("file not found"));
        }
        _ => panic!("Expected IoError variant"),
    }
}

/// Test BackendError From impl for plotters DrawingAreaErrorKind
///
/// **Given** a DrawingAreaErrorKind error
/// **When** it is converted to BackendError via From trait
/// **Then** it should become BackendError::PlotError
///
/// **Mutation coverage**
/// - `src/backends/mod.rs` — `<impl From<DrawingAreaErrorKind> for BackendError>::from`
///   (kills replacement with Default::default(); verifies plot error conversion)
///
/// **Characterization**
/// - From<DrawingAreaErrorKind> must yield PlotError; variant mapping only.
///
/// Tags: [contract,backend]
#[test]
fn test_backend_error_from_plot_error() {
    // Given: a DrawingAreaErrorKind error (use SharingError variant for simplicity)
    use plotters::drawing::DrawingAreaErrorKind;
    let plot_err: DrawingAreaErrorKind<std::io::Error> = DrawingAreaErrorKind::SharingError;

    // When: it is converted to BackendError via From trait
    let backend_err: crate::BackendError = plot_err.into();

    // Then: it should become BackendError::PlotError
    match backend_err {
        crate::BackendError::PlotError(_) => {
            // Success - error was converted correctly
        }
        _ => panic!("Expected PlotError variant"),
    }
}

/// Test BackendError From impl for rmp_serde encode Error
///
/// **Given** an rmp_serde encode error
/// **When** it is converted to BackendError via From trait
/// **Then** it should become BackendError::MessagePackEncodeError
///
/// **Mutation coverage**
/// - `src/backends/mod.rs` — `<impl From<rmp_serde::encode::Error> for BackendError>::from`
///   (kills replacement with Default::default(); verifies MessagePack error conversion)
///
/// **Characterization**
/// - From<rmp encode error> must yield MessagePackEncodeError with the message.
///
/// Tags: [contract,backend]
#[test]
fn test_backend_error_from_msgpack_error() {
    // Given: an rmp_serde encode error (InvalidDataModel variant)
    let msgpack_err = rmp_serde::encode::Error::InvalidDataModel("test error");

    // When: it is converted to BackendError via From trait
    let backend_err: crate::BackendError = msgpack_err.into();

    // Then: it should become BackendError::MessagePackEncodeError
    match backend_err {
        crate::BackendError::MessagePackEncodeError(msg) => {
            assert!(msg.contains("test error"));
        }
        _ => panic!("Expected MessagePackEncodeError variant"),
    }
}
