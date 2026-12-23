use super::*;
use crate::backends::pipeline::{Metadata, OutputData, OutputVariable};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

fn create_temp_dir() -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("duration_since")
        .as_nanos();
    let temp_path = format!(
        "{}/splice_raw_test_{}",
        std::env::temp_dir().to_str().expect("to_str"),
        timestamp
    );
    fs::create_dir_all(&temp_path).expect("create directory");
    temp_path
}

fn cleanup_dir(path: &str) {
    let _ = fs::remove_dir_all(path);
}

/// Test RawBackend creation with custom parameters
///
/// **Given** custom output directory and prefix strings
/// **When** RawBackend::new() is called with these parameters
/// **Then** the backend should store them correctly
///
/// **Characterization**
/// - Constructor stores the given output dir and prefix.
///
/// Tags: [contract,backend]
#[test]
fn test_raw_backend_creation() {
    // Given: custom output directory and prefix strings
    // When: RawBackend::new() is called with these parameters
    let backend = RawBackend::new("output".into(), "circuit".into());
    // Then: the backend should store them correctly
    assert_eq!(backend.output_dir, "output");
    assert_eq!(backend.prefix, "circuit");
}

/// Test RawBackend default initialization
///
/// **Given** no explicit parameters
/// **When** RawBackend::default() is called
/// **Then** default values should be used
///
/// **Characterization**
/// - Asserts the documented default directory and prefix.
///
/// Tags: [contract,backend]
#[test]
fn test_raw_backend_default() {
    // Given: no explicit parameters
    // When: RawBackend::default() is called
    let backend = RawBackend::default();
    // Then: default values should be used
    assert_eq!(backend.output_dir, "raw");
    assert_eq!(backend.prefix, "output");
}

/// Test RawBackend OP analysis output
///
/// **Given** a RawBackend and OP OutputData with variables
/// **When** output_data() is called
/// **Then** a binary file should be created
///
/// **Characterization**
/// - Writes a real file and checks it exists and is non-empty; the binary
/// - content is not parsed, so format errors pass.
///
/// Tags: [contract,backend,integration]
#[test]
fn test_raw_backend_op() {
    // Given: a RawBackend and OP OutputData with variables
    let dir = create_temp_dir();
    let backend = RawBackend::new(dir.clone(), "test".into());

    let variables = vec![
        OutputVariable {
            name: "V(1)".into(),
            unit: "V".into(),
        },
        OutputVariable {
            name: "I(R1)".into(),
            unit: "A".into(),
        },
    ];
    let data = vec![vec![5.0, 0.001], vec![3.3, 0.0005]];
    let output_data = OutputData::new("op".into(), variables, data, None);

    // When: output_data() is called
    backend.output_data(output_data).expect("backend output");

    // Then: a binary file should be created
    let mut filename = PathBuf::from(&dir);
    filename.push("test_op.raw");
    assert!(filename.exists());

    // Verify file size (header + variables + metadata + data)
    let metadata = fs::metadata(&filename).expect("file metadata");
    assert!(metadata.len() > 0);

    cleanup_dir(&dir);
}

/// Test RawBackend DC analysis output
///
/// **Given** a RawBackend and DC OutputData with metadata
/// **When** output_data() is called
/// **Then** a binary file should be created with DC metadata
///
/// **Characterization**
/// - Same as OP: file existence only, DC metadata encoding is not verified.
///
/// Tags: [contract,backend,integration]
#[test]
fn test_raw_backend_dc() {
    // Given: a RawBackend and DC OutputData with metadata
    let dir = create_temp_dir();
    let backend = RawBackend::new(dir.clone(), "test".into());

    let variables = vec![OutputVariable {
        name: "V(out)".into(),
        unit: "V".into(),
    }];
    let data = vec![vec![1.0], vec![2.0], vec![3.0]];
    let metadata = Metadata::Dc {
        parameter: "Vsource".into(),
        values: vec![0.0, 1.0, 2.0],
        second_parameter: None,
        second_values: None,
    };
    let output_data = OutputData::new("dc".into(), variables, data, Some(metadata));

    // When: output_data() is called
    backend.output_data(output_data).expect("backend output");

    // Then: a binary file should be created with DC metadata
    let mut filename = PathBuf::from(&dir);
    filename.push("test_dc.raw");
    assert!(filename.exists());

    cleanup_dir(&dir);
}

/// Test RawBackend AC analysis output
///
/// **Given** a RawBackend and AC OutputData with frequency metadata
/// **When** output_data() is called
/// **Then** a binary file should be created with AC metadata
///
/// **Characterization**
/// - File existence only; the AC frequency metadata is not round-tripped.
///
/// Tags: [contract,backend,integration]
#[test]
fn test_raw_backend_ac() {
    // Given: a RawBackend and AC OutputData with frequency metadata
    let dir = create_temp_dir();
    let backend = RawBackend::new(dir.clone(), "test".into());

    let variables = vec![OutputVariable {
        name: "V(out)".into(),
        unit: "V".into(),
    }];
    let data = vec![vec![1.0], vec![2.0], vec![3.0]];
    let frequencies = vec![100.0, 1000.0, 10000.0];
    let metadata = Metadata::Ac { frequencies };
    let output_data = OutputData::new("ac".into(), variables, data, Some(metadata));

    // When: output_data() is called
    backend.output_data(output_data).expect("backend output");

    // Then: a binary file should be created with AC metadata
    let mut filename = PathBuf::from(&dir);
    filename.push("test_ac.raw");
    assert!(filename.exists());

    cleanup_dir(&dir);
}

/// Test RawBackend TRAN analysis output
///
/// **Given** a RawBackend and TRAN OutputData with time points metadata
/// **When** output_data() is called
/// **Then** a binary file should be created with TRAN metadata
///
/// **Characterization**
/// - File existence only; the TRAN time points are not round-tripped.
///
/// Tags: [contract,backend,integration]
#[test]
fn test_raw_backend_tran() {
    // Given: a RawBackend and TRAN OutputData with time points metadata
    let dir = create_temp_dir();
    let backend = RawBackend::new(dir.clone(), "test".into());

    let variables = vec![OutputVariable {
        name: "V(node)".into(),
        unit: "V".into(),
    }];
    let data = vec![vec![0.0], vec![1.0], vec![2.0], vec![3.0]];
    let time_points = vec![0.0, 0.001, 0.002, 0.003];
    let metadata = Metadata::Tran { time_points };
    let output_data = OutputData::new("tran".into(), variables, data, Some(metadata));

    // When: output_data() is called
    backend.output_data(output_data).expect("backend output");

    // Then: a binary file should be created with TRAN metadata
    let mut filename = PathBuf::from(&dir);
    filename.push("test_tran.raw");
    assert!(filename.exists());

    cleanup_dir(&dir);
}

/// Test RawBackend with unknown analysis type
///
/// **Given** a RawBackend and OutputData with unknown analysis type
/// **When** output_data() is called
/// **Then** it should return a ValidationError
///
/// **Characterization**
/// - Matches ValidationError and its message, not just any error.
///
/// Tags: [contract,backend,boundary]
#[test]
fn test_raw_backend_unknown_analysis_type() {
    // Given: a RawBackend and OutputData with unknown analysis type
    let dir = create_temp_dir();
    let backend = RawBackend::new(dir.clone(), "test".into());

    let output_data = OutputData::new("unknown".into(), vec![], vec![], None);
    // When: output_data() is called
    let result = backend.output_data(output_data);

    // Then: it should return a ValidationError
    assert!(result.is_err());
    match result.unwrap_err() {
        BackendError::ValidationError(msg) => {
            assert!(msg.contains("Unknown analysis type"));
        }
        _ => panic!("Expected ValidationError"),
    }

    cleanup_dir(&dir);
}

/// Test RawBackend with empty data
///
/// **Given** a RawBackend and empty OutputData
/// **When** output_data() is called
/// **Then** an empty binary file should be created
///
/// **Characterization**
/// - Empty OP data still writes a file; boundary behavior of the writer.
///
/// Tags: [contract,backend,boundary]
#[test]
fn test_raw_backend_empty_data() {
    // Given: a RawBackend and empty OutputData
    let dir = create_temp_dir();
    let backend = RawBackend::new(dir.clone(), "test".into());

    let output_data = OutputData::new("op".into(), vec![], vec![], None);
    // When: output_data() is called
    backend.output_data(output_data).expect("backend output");

    // Then: an empty binary file should be created
    let mut filename = PathBuf::from(&dir);
    filename.push("test_op.raw");
    assert!(filename.exists());

    cleanup_dir(&dir);
}

/// Test RawBackend creates nested directories
///
/// **Given** a RawBackend with a nested output path
/// **When** output_data() is called
/// **Then** the nested directory structure should be created
///
/// **Characterization**
/// - Nested output directory must be created before writing; real filesystem check.
///
/// Tags: [contract,backend,integration]
#[test]
fn test_raw_backend_creates_directory() {
    // Given: a RawBackend with a nested output path
    let dir = create_temp_dir();
    let nested_path = format!("{}/nested/output", dir);
    let backend = RawBackend::new(nested_path.clone(), "test".into());

    let variables = vec![OutputVariable {
        name: "V(1)".into(),
        unit: "V".into(),
    }];
    let data = vec![vec![1.0]];
    let output_data = OutputData::new("op".into(), variables, data, None);

    // When: output_data() is called
    backend.output_data(output_data).expect("backend output");

    // Then: the nested directory structure should be created
    let mut filename = PathBuf::from(&nested_path);
    filename.push("test_op.raw");
    assert!(filename.exists());

    cleanup_dir(&dir);
}
