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

        // Print header
        let headers: Vec<String> = data.variables.iter().map(|v| v.name.clone()).collect();
        println!("{}", headers.join(","));

        // Print data
        data.data.iter().for_each(|row| {
            let values: Vec<String> = row.iter().map(|v| format!("{v}")).collect();
            println!("{}", values.join(","));
        });

        Ok(())
    }

    /// Output DC sweep data in CSV format
    fn output_dc_data(data: &OutputData) -> Result<(), BackendError> {
        if data.data.is_empty() {
            return Ok(());
        }

        // Get DC sweep info from metadata
        let (parameter, sweep_values) = match &data.metadata {
            Some(crate::backends::pipeline::Metadata::Dc { parameter, values }) => {
                (parameter.as_str(), values.as_slice())
            }
            Some(other) => return Err(metadata_error("DC", "Dc", other)),
            None => return Err(missing_metadata("DC sweep parameter missing")),
        };

        // Print header with sweep parameter
        let headers = std::iter::once(parameter.to_string())
            .chain(data.variables.iter().map(|v| v.name.clone()))
            .collect::<Vec<_>>();
        println!("{}", headers.join(","));

        // Print data with sweep values
        data.data.iter().enumerate().for_each(|(i, row)| {
            let values = std::iter::once(format!("{}", sweep_values.get(i).unwrap_or(&0.0)))
                .chain(row.iter().map(|v| format!("{v}")))
                .collect::<Vec<_>>();
            println!("{}", values.join(","));
        });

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

        // Print header
        let headers = std::iter::once("frequency".to_string())
            .chain(data.variables.iter().map(|v| v.name.clone()))
            .collect::<Vec<_>>();
        println!("{}", headers.join(","));

        // Print data
        data.data.iter().enumerate().for_each(|(i, row)| {
            let values = std::iter::once(format!("{}", frequencies[i]))
                .chain(row.iter().map(|v| format!("{v}")))
                .collect::<Vec<_>>();
            println!("{}", values.join(","));
        });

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

        // Print header
        let headers = std::iter::once("time".to_string())
            .chain(data.variables.iter().map(|v| v.name.clone()))
            .collect::<Vec<_>>();
        println!("{}", headers.join(","));

        // Print data
        data.data.iter().enumerate().for_each(|(i, row)| {
            let values = std::iter::once(format!("{}", time_points[i]))
                .chain(row.iter().map(|v| format!("{v}")))
                .collect::<Vec<_>>();
            println!("{}", values.join(","));
        });

        Ok(())
    }
}
