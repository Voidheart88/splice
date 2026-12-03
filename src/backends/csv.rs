use super::{Backend, OutputData};
use crate::BackendError;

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
        for row in &data.data {
            let values: Vec<String> = row.iter().map(|v| format!("{v}")).collect();
            println!("{}", values.join(","));
        }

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
            Some(other) => {
                return Err(BackendError::ValidationError(format!(
                    "DC analysis requires Dc metadata, got {:?}",
                    other
                )));
            }
            None => {
                return Err(BackendError::ValidationError(
                    "DC analysis requires metadata with sweep parameter".to_string(),
                ));
            }
        };

        // Print header with sweep parameter
        let mut headers = vec![parameter.to_string()];
        headers.extend(data.variables.iter().map(|v| v.name.clone()));
        println!("{}", headers.join(","));

        // Print data with sweep values
        for (i, row) in data.data.iter().enumerate() {
            let mut values = vec![format!("{}", sweep_values.get(i).unwrap_or(&0.0))];
            values.extend(row.iter().map(|v| format!("{v}")));
            println!("{}", values.join(","));
        }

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
            Some(other) => {
                return Err(BackendError::ValidationError(format!(
                    "AC analysis requires Ac metadata, got {:?}",
                    other
                )));
            }
            None => {
                return Err(BackendError::ValidationError(
                    "AC analysis requires metadata with frequencies".to_string(),
                ));
            }
        };

        // Print header
        let mut headers = vec!["frequency".to_string()]; // Todo - mut should not happen in a data transformation pattern codebase
        headers.extend(data.variables.iter().map(|v| v.name.clone()));
        println!("{}", headers.join(","));

        // Print data
        for (i, row) in data.data.iter().enumerate() {
            let mut values = vec![format!("{}", frequencies[i])]; // Todo - mut should not happen in a data transformation pattern codebase
            values.extend(row.iter().map(|v| format!("{v}")));
            println!("{}", values.join(","));
        }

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
            Some(other) => {
                return Err(BackendError::ValidationError(format!(
                    "TRAN analysis requires Tran metadata, got {:?}",
                    other
                )));
            }
            None => {
                return Err(BackendError::ValidationError(
                    "TRAN analysis requires metadata with time points".to_string(),
                ));
            }
        };

        // Print header
        let mut headers = vec!["time".to_string()]; // Todo - mut should not happen in a data transformation pattern codebase
        headers.extend(data.variables.iter().map(|v| v.name.clone()));
        println!("{}", headers.join(","));

        // Print data
        for (i, row) in data.data.iter().enumerate() {
            let mut values = vec![format!("{}", time_points[i])]; // Todo - mut should not happen in a data transformation pattern codebase
            values.extend(row.iter().map(|v| format!("{v}")));
            println!("{}", values.join(","));
        }

        Ok(())
    }
}
