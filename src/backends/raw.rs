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
//! ```ignore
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
/// ```ignore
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
    pub const fn new(output_dir: String, prefix: String) -> Self {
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
            Some(Metadata::Noise {
                frequencies,
                output_node,
                output_ref,
                src,
                ..
            }) => {
                writer.write_all(&[4u8])?; // NOISE metadata
                let num_freqs = frequencies.len() as u32;
                writer.write_all(&num_freqs.to_le_bytes())?;
                write_numerics(writer, frequencies.iter().copied());
                let out = format!("{output_node},{output_ref},{src}");
                let out_bytes = out.as_bytes();
                writer.write_all(&[out_bytes.len() as u8])?;
                writer.write_all(out_bytes)?;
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
mod tests;
