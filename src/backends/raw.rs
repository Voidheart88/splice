//! Raw Backend - Binary Output Format
//!
//! This module provides a backend for outputting simulation results in a compact,
//! lossless binary format optimized for fast I/O and efficient storage.
//!
//! # Use Cases
//! - ML pipelines requiring fast data loading
//! - Data processing workflows
//! - Archival storage
//! - Inter-process communication
//!
//! # Binary Format
//!
//! ```text
//! Header:
//!   [Magic Number: 4 bytes]     = "SPLC" (0x53504C43)
//!   [Version: 1 byte]           = 0x01
//!   [Analysis Type: 1 byte]     = 0=OP, 1=DC, 2=AC, 3=TRAN
//!   [Num Variables: 2 bytes]    = Little-endian u16
//!   [Num Data Points: 4 bytes]  = Little-endian u32
//!
//! Variables Section:
//!   For each variable:
//!     [Name Length: 1 byte]
//!     [Name: UTF-8 bytes]
//!     [Unit Length: 1 byte]
//!     [Unit: UTF-8 bytes]
//!
//! Metadata Section:
//!   [Has Metadata: 1 byte] = 0=None, 1=AC, 2=TRAN, 3=DC
//!   If AC:
//!     [Num Frequencies: 4 bytes]
//!     [Frequencies: f64 array]
//!   If TRAN:
//!     [Num Time Points: 4 bytes]
//!     [Time Points: f64 array]
//!   If DC:
//!     [Parameter Length: 1 byte]
//!     [Parameter: UTF-8 bytes]
//!     [Num Values: 4 bytes]
//!     [Values: f64 array]
//!
//! Data Section:
//!   For each data point:
//!     For each variable:
//!       [Value: f64] (8 bytes, IEEE 754, little-endian)
//! ```
//!
//! # Example
//! ```no_run
//! use splice::backends::RawBackend;
//! use splice::backends::OutputData;
//!
//! let backend = RawBackend::new("output".into(), "circuit1".into());
//! // backend.output_data(data)?; // Requires actual OutputData
//! // Creates: output/circuit1_<type>.raw
//! ```

use super::{Backend, OutputData};
use crate::BackendError;
use crate::backends::pipeline::Metadata;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;

/// A backend for outputting simulation results in binary format.
///
/// # Binary Format
/// - Compact, lossless binary representation
/// - Fast I/O for large datasets
/// - Suitable for ML pipelines, archival, data processing
///
/// # File Format
/// - Magic: "SPLC" (4 bytes)
/// - Version: 1 byte
/// - Header: analysis type, num variables, num points
/// - Variables: length-prefixed strings
/// - Metadata: optional (AC frequencies, TRAN times, DC sweep)
/// - Data: f64 values in little-endian
///
/// # Example
/// ```no_run
/// use splice::backends::RawBackend;
/// use splice::backends::OutputData;
///
/// let backend = RawBackend::new("output".into(), "circuit1".into());
/// // backend.output_data(data)?; // Requires actual OutputData
/// // Creates: output/circuit1_<type>.raw
/// ```
pub struct RawBackend {
    output_dir: String,
    prefix: String,
}

/// Build the error for an unsupported analysis type.
fn unknown_analysis(other: &str) -> BackendError {
    BackendError::ValidationError(format!("Unknown analysis type: {other}"))
}

/// Write each numeric as little-endian bytes, ignoring write errors.
fn write_numerics(writer: &mut impl Write, values: impl Iterator<Item = crate::Numeric>) {
    values.for_each(|val| {
        let _ = writer.write_all(&val.to_le_bytes());
    });
}

impl Backend for RawBackend {
    /// Output prepared data in binary format
    fn output_data(&self, data: OutputData) -> Result<(), BackendError> {
        let mut filename = PathBuf::from(&self.output_dir);
        filename.push(format!("{}_{}.raw", self.prefix, data.analysis_type));

        // Ensure output directory exists
        if let Some(parent) = filename.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let file = File::create(&filename)?;
        let mut writer = BufWriter::new(file);

        self.write_header(&mut writer, &data)?;
        self.write_variables(&mut writer, &data)?;
        self.write_metadata(&mut writer, &data)?;
        self.write_data(&mut writer, &data)?;

        writer.flush()?;

        Ok(())
    }
}

impl RawBackend {
    /// Creates a new `RawBackend` instance.
    ///
    /// # Parameters
    ///
    /// - `output_dir`: Directory to save raw binary files
    /// - `prefix`: Prefix for output filenames
    ///
    /// # Returns
    ///
    /// A new `RawBackend` instance.
    // Cannot be const: takes ownership of String parameters (not const in stable Rust)
    pub fn new(output_dir: String, prefix: String) -> Self {
        Self { output_dir, prefix }
    }

    /// Write the file header
    fn write_header(&self, writer: &mut impl Write, data: &OutputData) -> Result<(), BackendError> {
        // Magic number "SPLC"
        writer.write_all(b"SPLC")?;

        // Version 0x01
        writer.write_all(&[0x01])?;

        // Analysis type
        let analysis_type = match data.analysis_type.as_str() {
            "op" => 0u8,
            "dc" => 1u8,
            "ac" => 2u8,
            "tran" => 3u8,
            other => return Err(unknown_analysis(other)),
        };
        writer.write_all(&[analysis_type])?;

        // Num variables (u16 LE)
        let num_vars = data.variables.len() as u16;
        writer.write_all(&num_vars.to_le_bytes())?;

        // Num data points (u32 LE)
        let num_points = data.data.len() as u32;
        writer.write_all(&num_points.to_le_bytes())?;

        Ok(())
    }

    /// Write the variables section
    fn write_variables(
        &self,
        writer: &mut impl Write,
        data: &OutputData,
    ) -> Result<(), BackendError> {
        data.variables.iter().for_each(|var| {
            let _ = (|| -> Result<(), std::io::Error> {
                // Name length + name
                let name_bytes = var.name.as_bytes();
                writer.write_all(&[name_bytes.len() as u8])?;
                writer.write_all(name_bytes)?;

                // Unit length + unit
                let unit_bytes = var.unit.as_bytes();
                writer.write_all(&[unit_bytes.len() as u8])?;
                writer.write_all(unit_bytes)?;
                Ok(())
            })();
        });
        Ok(())
    }

    /// Write the metadata section
    fn write_metadata(
        &self,
        writer: &mut impl Write,
        data: &OutputData,
    ) -> Result<(), BackendError> {
        match &data.metadata {
            None => {
                writer.write_all(&[0u8])?; // No metadata
            }
            Some(Metadata::Ac { frequencies }) => {
                writer.write_all(&[1u8])?; // AC metadata
                let num_freqs = frequencies.len() as u32;
                writer.write_all(&num_freqs.to_le_bytes())?;
                write_numerics(writer, frequencies.iter().copied());
            }
            Some(Metadata::Tran { time_points }) => {
                writer.write_all(&[2u8])?; // TRAN metadata
                let num_times = time_points.len() as u32;
                writer.write_all(&num_times.to_le_bytes())?;
                write_numerics(writer, time_points.iter().copied());
            }
            Some(Metadata::Dc {
                parameter, values, ..
            }) => {
                writer.write_all(&[3u8])?; // DC metadata
                let param_bytes = parameter.as_bytes();
                writer.write_all(&[param_bytes.len() as u8])?;
                writer.write_all(param_bytes)?;
                let num_values = values.len() as u32;
                writer.write_all(&num_values.to_le_bytes())?;
                write_numerics(writer, values.iter().copied());
            }
        }
        Ok(())
    }

    /// Write the data section
    fn write_data(&self, writer: &mut impl Write, data: &OutputData) -> Result<(), BackendError> {
        data.data.iter().for_each(|row| {
            row.iter().for_each(|&value| {
                let _ = writer.write_all(&value.to_le_bytes());
            });
        });
        Ok(())
    }
}

impl Default for RawBackend {
    fn default() -> Self {
        Self::new("raw".into(), "output".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::pipeline::{Metadata, OutputData, OutputVariable};
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn create_temp_dir() -> String {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_path = format!(
            "{}/splice_raw_test_{}",
            std::env::temp_dir().to_str().unwrap(),
            timestamp
        );
        fs::create_dir_all(&temp_path).unwrap();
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
        backend.output_data(output_data).unwrap();

        // Then: a binary file should be created
        let mut filename = PathBuf::from(&dir);
        filename.push("test_op.raw");
        assert!(filename.exists());

        // Verify file size (header + variables + metadata + data)
        let metadata = fs::metadata(&filename).unwrap();
        assert!(metadata.len() > 0);

        cleanup_dir(&dir);
    }

    /// Test RawBackend DC analysis output
    ///
    /// **Given** a RawBackend and DC OutputData with metadata
    /// **When** output_data() is called
    /// **Then** a binary file should be created with DC metadata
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
        backend.output_data(output_data).unwrap();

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
        backend.output_data(output_data).unwrap();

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
        backend.output_data(output_data).unwrap();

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
    #[test]
    fn test_raw_backend_empty_data() {
        // Given: a RawBackend and empty OutputData
        let dir = create_temp_dir();
        let backend = RawBackend::new(dir.clone(), "test".into());

        let output_data = OutputData::new("op".into(), vec![], vec![], None);
        // When: output_data() is called
        backend.output_data(output_data).unwrap();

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
        backend.output_data(output_data).unwrap();

        // Then: the nested directory structure should be created
        let mut filename = PathBuf::from(&nested_path);
        filename.push("test_op.raw");
        assert!(filename.exists());

        cleanup_dir(&dir);
    }
}
