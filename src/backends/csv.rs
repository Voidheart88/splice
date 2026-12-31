use std::io::Write;

use super::{Backend, OutputData};
use crate::BackendError;
use crate::backends::pipeline::Metadata;

/// Build a validation error for unexpected analysis metadata.
fn metadata_error(analysis: &str, expected: &str, got: &impl std::fmt::Debug) -> BackendError {
    let message = format!("{analysis} analysis requires {expected} metadata, got {got:?}");
    BackendError::ValidationError(message)
}

/// Build a validation error for missing analysis metadata.
fn missing_metadata(message: &str) -> BackendError {
    BackendError::ValidationError(message.to_string())
}

/// A backend for outputting simulation results as CSV.
#[derive(Default)]
pub struct CsvBackend {}

impl Backend for CsvBackend {
    /// Output prepared data in CSV format
    fn output_data(&self, data: OutputData) -> Result<(), BackendError> {
        let stdout = std::io::stdout();
        let mut out = std::io::BufWriter::new(stdout.lock());
        Self::write_table(&data, &mut out)?;
        out.flush()?;
        Ok(())
    }
}

/// Stream one CSV value, writing the separator before every value but the
/// first of a row.
fn write_value(
    out: &mut impl std::io::Write,
    value: &impl std::fmt::Display,
    first: &mut bool,
) -> Result<(), BackendError> {
    if !*first {
        out.write_all(b",")?;
    }
    *first = false;
    write!(out, "{value}")?;
    Ok(())
}

/// Terminate a CSV row.
fn end_row(out: &mut impl std::io::Write) -> Result<(), BackendError> {
    out.write_all(b"\n")?;
    Ok(())
}

fn write_step_header(
    data: &OutputData,
    out: &mut impl Write,
    first: &mut bool,
) -> Result<(), BackendError> {
    if let Some((name, _)) = &data.step {
        write_value(out, &format!("step_{name}"), first)?;
    }
    Ok(())
}

fn write_step_value(
    data: &OutputData,
    out: &mut impl Write,
    first: &mut bool,
) -> Result<(), BackendError> {
    if let Some((_, value)) = &data.step {
        write_value(out, value, first)?;
    }
    Ok(())
}

impl CsvBackend {
    /// Creates a new `CsvBackend` instance.
    ///
    /// # Returns
    ///
    /// A new instance of `CsvBackend`.
    pub const fn new() -> Self {
        Self {}
    }

    /// Write one analysis result as CSV rows into `out`.
    ///
    /// This is the shared formatting of the CLI output and the MCP table
    /// slices - the backend itself only binds it to stdout.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::ValidationError`] for an unknown analysis type
    /// or missing metadata and [`BackendError::IoError`] on write failures.
    pub fn write_table(data: &OutputData, out: &mut impl Write) -> Result<(), BackendError> {
        match data.analysis_type.as_str() {
            "op" => Self::write_op_data(data, out),
            "dc" => Self::write_dc_data(data, out),
            "ac" => Self::write_ac_data(data, out),
            "tran" => Self::write_tran_data(data, out),
            "noise" => Self::write_noise_data(data, out),
            other => Err(BackendError::ValidationError(format!(
                "Unknown analysis type: {}",
                other
            ))),
        }
    }

    /// Write operating point data in CSV format
    fn write_op_data(data: &OutputData, out: &mut impl Write) -> Result<(), BackendError> {
        if data.data.is_empty() {
            return Ok(());
        }

        // Header
        let mut first = true;
        write_step_header(data, out, &mut first)?;
        data.variables
            .iter()
            .try_for_each(|v| write_value(out, &v.name, &mut first))?;
        end_row(out)?;

        // Data rows
        data.data.iter().try_for_each(|row| {
            let mut first = true;
            write_step_value(data, out, &mut first)?;
            row.iter()
                .try_for_each(|v| write_value(out, v, &mut first))?;
            end_row(out)
        })
    }

    /// Write DC sweep data in CSV format
    fn write_dc_data(data: &OutputData, out: &mut impl Write) -> Result<(), BackendError> {
        if data.data.is_empty() {
            return Ok(());
        }

        // Get DC sweep info from metadata
        let (parameter, sweep_values, second) = match &data.metadata {
            Some(Metadata::Dc {
                parameter,
                values,
                second_parameter,
                second_values,
            }) => (
                parameter.as_str(),
                values.as_slice(),
                second_parameter.as_deref().zip(second_values.as_deref()),
            ),
            Some(other) => return Err(metadata_error("DC", "Dc", other)),
            None => return Err(missing_metadata("DC sweep parameter missing")),
        };

        // Header with sweep parameter(s)
        let mut first = true;
        write_step_header(data, out, &mut first)?;
        write_value(out, &parameter, &mut first)?;
        if let Some((second_parameter, _)) = second {
            write_value(out, &second_parameter, &mut first)?;
        }
        data.variables
            .iter()
            .try_for_each(|v| write_value(out, &v.name, &mut first))?;
        end_row(out)?;

        // Data with sweep values; points are outer-major, so the outer
        // value repeats once per inner value.
        let inner_len = second.map_or(1, |(_, values)| values.len().max(1));
        data.data.iter().enumerate().try_for_each(|(i, row)| {
            let mut first = true;
            write_step_value(data, out, &mut first)?;
            write_value(
                out,
                sweep_values.get(i / inner_len).unwrap_or(&0.0),
                &mut first,
            )?;
            if let Some((_, inner_values)) = second {
                let inner = inner_values.get(i % inner_len).unwrap_or(&0.0);
                write_value(out, inner, &mut first)?;
            }
            row.iter()
                .try_for_each(|v| write_value(out, v, &mut first))?;
            end_row(out)
        })
    }

    /// Write AC analysis data in CSV format
    fn write_ac_data(data: &OutputData, out: &mut impl Write) -> Result<(), BackendError> {
        if data.data.is_empty() {
            return Ok(());
        }

        // Get frequencies from metadata
        let frequencies = match &data.metadata {
            Some(Metadata::Ac { frequencies }) => frequencies,
            Some(other) => return Err(metadata_error("AC", "Ac", other)),
            None => return Err(missing_metadata("AC frequencies missing")),
        };

        // Header
        let mut first = true;
        write_step_header(data, out, &mut first)?;
        write_value(out, &"frequency", &mut first)?;
        data.variables
            .iter()
            .try_for_each(|v| write_value(out, &v.name, &mut first))?;
        end_row(out)?;

        // Data rows (frequency first)
        data.data.iter().enumerate().try_for_each(|(i, row)| {
            let mut first = true;
            write_step_value(data, out, &mut first)?;
            write_value(out, &frequencies[i], &mut first)?;
            row.iter()
                .try_for_each(|v| write_value(out, v, &mut first))?;
            end_row(out)
        })
    }

    /// Write transient analysis data in CSV format
    fn write_tran_data(data: &OutputData, out: &mut impl Write) -> Result<(), BackendError> {
        if data.data.is_empty() {
            return Ok(());
        }

        // Get time points from metadata
        let time_points = match &data.metadata {
            Some(Metadata::Tran { time_points }) => time_points,
            Some(other) => return Err(metadata_error("TRAN", "Tran", other)),
            None => return Err(missing_metadata("TRAN time points missing")),
        };

        // Header
        let mut first = true;
        write_step_header(data, out, &mut first)?;
        write_value(out, &"time", &mut first)?;
        data.variables
            .iter()
            .try_for_each(|v| write_value(out, &v.name, &mut first))?;
        end_row(out)?;

        // Data rows (time first)
        data.data.iter().enumerate().try_for_each(|(i, row)| {
            let mut first = true;
            write_step_value(data, out, &mut first)?;
            write_value(out, &time_points[i], &mut first)?;
            row.iter()
                .try_for_each(|v| write_value(out, v, &mut first))?;
            end_row(out)
        })
    }

    /// Write noise analysis data in CSV format
    fn write_noise_data(data: &OutputData, out: &mut impl Write) -> Result<(), BackendError> {
        if data.data.is_empty() {
            return Ok(());
        }

        let frequencies = match &data.metadata {
            Some(Metadata::Noise { frequencies, .. }) => frequencies,
            Some(other) => return Err(metadata_error("NOISE", "Noise", other)),
            None => return Err(missing_metadata("NOISE frequencies missing")),
        };

        let mut first = true;
        write_step_header(data, out, &mut first)?;
        write_value(out, &"frequency", &mut first)?;
        data.variables
            .iter()
            .try_for_each(|v| write_value(out, &v.name, &mut first))?;
        end_row(out)?;

        data.data.iter().enumerate().try_for_each(|(i, row)| {
            let mut first = true;
            write_step_value(data, out, &mut first)?;
            write_value(out, &frequencies[i], &mut first)?;
            row.iter()
                .try_for_each(|v| write_value(out, v, &mut first))?;
            end_row(out)
        })
    }
}
