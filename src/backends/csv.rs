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
            _ => Err(BackendError::Unimplemented),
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

    /// Output AC analysis data in CSV format
    fn output_ac_data(data: &OutputData) -> Result<(), BackendError> {
        if data.data.is_empty() {
            return Ok(());
        }

        // Get frequencies from metadata
        let frequencies = match &data.metadata {
            Some(crate::backends::pipeline::Metadata::Ac { frequencies }) => frequencies,
            _ => return Err(BackendError::Unimplemented),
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
            _ => return Err(BackendError::Unimplemented),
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
