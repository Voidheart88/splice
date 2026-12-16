use std::io::Write;

use super::{Backend, OutputData};
use crate::BackendError;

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
        match data.analysis_type.as_str() {
            "op" => Self::output_op_data(&data),
            "dc" => Self::output_dc_data(&data),
            "ac" => Self::output_ac_data(&data),
            "tran" => Self::output_tran_data(&data),
            other => Err(BackendError::ValidationError(format!(
                "Unknown analysis type: {}",
                other
            ))),
        }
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

impl CsvBackend {
    /// Creates a new `CsvBackend` instance.
    ///
    /// # Returns
    ///
    /// A new instance of `CsvBackend`.
    pub const fn new() -> Self {
        Self {}
    }

    /// Output operating point data in CSV format
    fn output_op_data(data: &OutputData) -> Result<(), BackendError> {
        if data.data.is_empty() {
            return Ok(());
        }
        let stdout = std::io::stdout();
        let mut out = std::io::BufWriter::new(stdout.lock());

        // Header
        let mut first = true;
        data.variables
            .iter()
            .try_for_each(|v| write_value(&mut out, &v.name, &mut first))?;
        end_row(&mut out)?;

        // Data rows
        data.data.iter().try_for_each(|row| {
            let mut first = true;
            row.iter()
                .try_for_each(|v| write_value(&mut out, v, &mut first))?;
            end_row(&mut out)
        })?;

        out.flush()?;
        Ok(())
    }

    /// Output DC sweep data in CSV format
    fn output_dc_data(data: &OutputData) -> Result<(), BackendError> {
        if data.data.is_empty() {
            return Ok(());
        }

        // Get DC sweep info from metadata
        let (parameter, sweep_values, second) = match &data.metadata {
            Some(crate::backends::pipeline::Metadata::Dc {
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

        let stdout = std::io::stdout();
        let mut out = std::io::BufWriter::new(stdout.lock());

        // Header with sweep parameter(s)
        let mut first = true;
        write_value(&mut out, &parameter, &mut first)?;
        if let Some((second_parameter, _)) = second {
            write_value(&mut out, &second_parameter, &mut first)?;
        }
        data.variables
            .iter()
            .try_for_each(|v| write_value(&mut out, &v.name, &mut first))?;
        end_row(&mut out)?;

        // Data with sweep values; points are outer-major, so the outer
        // value repeats once per inner value.
        let inner_len = second.map_or(1, |(_, values)| values.len().max(1));
        data.data.iter().enumerate().try_for_each(|(i, row)| {
            let mut first = true;
            write_value(
                &mut out,
                sweep_values.get(i / inner_len).unwrap_or(&0.0),
                &mut first,
            )?;
            if let Some((_, inner_values)) = second {
                let inner = inner_values.get(i % inner_len).unwrap_or(&0.0);
                write_value(&mut out, inner, &mut first)?;
            }
            row.iter()
                .try_for_each(|v| write_value(&mut out, v, &mut first))?;
            end_row(&mut out)
        })?;

        out.flush()?;
        Ok(())
    }

    /// Output AC analysis data in CSV format
    fn output_ac_data(data: &OutputData) -> Result<(), BackendError> {
        if data.data.is_empty() {
            return Ok(());
        }

        // Get frequencies from metadata
        let frequencies = match &data.metadata {
            Some(crate::backends::pipeline::Metadata::Ac { frequencies }) => frequencies,
            Some(other) => return Err(metadata_error("AC", "Ac", other)),
            None => return Err(missing_metadata("AC frequencies missing")),
        };

        let stdout = std::io::stdout();
        let mut out = std::io::BufWriter::new(stdout.lock());

        // Header
        let mut first = true;
        write_value(&mut out, &"frequency", &mut first)?;
        data.variables
            .iter()
            .try_for_each(|v| write_value(&mut out, &v.name, &mut first))?;
        end_row(&mut out)?;

        // Data rows (frequency first)
        data.data.iter().enumerate().try_for_each(|(i, row)| {
            let mut first = true;
            write_value(&mut out, &frequencies[i], &mut first)?;
            row.iter()
                .try_for_each(|v| write_value(&mut out, v, &mut first))?;
            end_row(&mut out)
        })?;

        out.flush()?;
        Ok(())
    }

    /// Output transient analysis data in CSV format
    fn output_tran_data(data: &OutputData) -> Result<(), BackendError> {
        if data.data.is_empty() {
            return Ok(());
        }

        // Get time points from metadata
        let time_points = match &data.metadata {
            Some(crate::backends::pipeline::Metadata::Tran { time_points }) => time_points,
            Some(other) => return Err(metadata_error("TRAN", "Tran", other)),
            None => return Err(missing_metadata("TRAN time points missing")),
        };

        let stdout = std::io::stdout();
        let mut out = std::io::BufWriter::new(stdout.lock());

        // Header
        let mut first = true;
        write_value(&mut out, &"time", &mut first)?;
        data.variables
            .iter()
            .try_for_each(|v| write_value(&mut out, &v.name, &mut first))?;
        end_row(&mut out)?;

        // Data rows (time first)
        data.data.iter().enumerate().try_for_each(|(i, row)| {
            let mut first = true;
            write_value(&mut out, &time_points[i], &mut first)?;
            row.iter()
                .try_for_each(|v| write_value(&mut out, v, &mut first))?;
            end_row(&mut out)
        })?;

        out.flush()?;
        Ok(())
    }
}
