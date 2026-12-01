use std::collections::HashSet;
use std::sync::Arc;

use super::{Backend, OutputData};
use crate::models::Variable;
use crate::sim::options::SimulationOption;
use crate::sim::simulation_result::Sim;
use crate::spot::*;
use crate::{BackendError, sim::simulation_result::SimulationResults};

/// A backend for outputting simulation results as CSV.
pub struct CsvBackend {}

impl Backend for CsvBackend {
    /// Outputs the simulation results in CSV format.
    ///
    /// # Arguments
    ///
    /// * `results` - A collection of simulation results to output.
    ///
    /// # Errors
    ///
    /// Returns a `BackendError` if there is a problem with the output.
    fn output(&self, results: SimulationResults) -> Result<(), BackendError> {
        // Use the default implementation which calls output_data()
        Backend::output(self, results)
    }
    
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
    pub fn new() -> Self {
        CsvBackend {}
    }

    /// Outputs operating point simulation results in CSV format.
    ///
    /// # Arguments
    ///
    /// * `results` - A vector of tuples containing variables and their corresponding values.
    fn output_op(results: &Vec<(Variable, Numeric)>) {
        // FIXME: This should be an iterator
        for res in results {
            println!("{},{},{}", res.0.name(), res.1, res.0.unit())
        }
    }

    /// Outputs DC sweep simulation results in CSV format.
    ///
    /// # Arguments
    ///
    /// * `data` - A vector of vectors, where each inner vector contains tuples of variables and their values for each step.
    /// * `options` - A vector of Simulation options.
    fn output_dc(data: &Vec<Vec<(Variable, Numeric)>>, options: Vec<SimulationOption>) {
        // Collect the variable names specified in the options.
        let mut filtered_headers = HashSet::new();
        // FIXME: This should be an iterator and it also nests too deep
        for option in options {
            // Directly unpack the Out variant since it's irrefutable.
            if let SimulationOption::Out(vars) = option {
                // FIXME: This should be an iterator
                for var in vars {
                    filtered_headers.insert(var);
                }
            }
        }

        // If no filtering is specified, use all headers.
        if filtered_headers.is_empty() {
            // FIXME: This should be an iterator
            for step_data in data {
                // FIXME: This should be an iterator
                for (var, _) in step_data {
                    filtered_headers.insert(var.name());
                }
            }
        }

        let headers: Vec<_> = filtered_headers.into_iter().collect();

        // Iterate over each step data and collect values based on filtered headers.
        // FIXME: This should be an iterator
        for step_data in data.iter() {
            let mut values = vec![];
            // FIXME: This should be an iterator
            for header in &headers {
                let mut value_str = String::new();
                // FIXME: This should be an iterator
                for (var, val) in step_data {
                    if &var.name() == header {
                        value_str = format!("{val}");
                        break;
                    }
                }
                values.push(value_str);
            }
            println!("{}", values.join(","));
        }
    }

    /// Outputs Transient simulation results in CSV format.
    ///
    /// # Arguments
    ///
    /// * `data` - A vector of tuples, where each tuple contains a timestep and a vector of tuples with variables and their numeric values.
    fn output_tran(data: &Vec<(Numeric, Vec<(Variable, Numeric)>)>) {
        let mut headers: HashSet<Arc<str>> = HashSet::new();
        // FIXME: This should be an iterator
        for (_, step_data) in data {
            // FIXME: This should be an iterator
            for (var, _) in step_data {
                headers.insert(var.name());
            }
        }
        let mut headers: Vec<_> = headers.into_iter().collect();
        headers.sort();

        let mut header_row = vec!["Time".to_string()];
        // FIXME: This should be an iterator
        for header in &headers {
            header_row.push(format!("{header}"));
        }
        println!("{}", header_row.join(","));
        // FIXME: This should be an iterator
        for (step_time, step_data) in data.iter() {
            let mut values = vec![format!("{}", step_time)];
            // FIXME: This should be an iterator
            for header in &headers {
                let mut value_str = String::new();
                // FIXME: This should be an iterator
                for (var, val) in step_data {
                    if &var.name() == header {
                        value_str = format!("{}", val);
                        break;
                    }
                }
                values.push(value_str);
            }
            println!("{}", values.join(","));
        }
    }

    /// Outputs AC sweep simulation results in CSV format.
    ///
    /// # Arguments
    ///
    /// * `data` - A vector of tuples, where each tuple contains a frequency and a vector of tuples with variables and their complex values.
    fn output_ac(data: &Vec<(Numeric, Vec<(Variable, ComplexNumeric)>)>) {
        let mut headers: HashSet<Arc<str>> = HashSet::new();
        // FIXME: This should be an iterator
        for (_, step_data) in data {
            // FIXME: This should be an iterator
            for (var, _) in step_data {
                headers.insert(var.name());
            }
        }
        let mut headers: Vec<_> = headers.into_iter().collect();
        headers.sort();

        let mut header_row = vec!["Frequency".to_string()];
        for header in &headers {
            header_row.push(format!("{header} (Real)"));
            header_row.push(format!("{header} (Imag)"));
        }
        println!("{}", header_row.join(","));
        // FIXME: This should be an iterator
        for (step_time, step_data) in data.iter() {
            let mut values = vec![format!("{}", step_time)];
            for header in &headers {
                let mut value_str_real = String::new();
                let mut value_str_imag = String::new();
                for (var, val) in step_data {
                    if &var.name() == header {
                        value_str_real = format!("{}", val.re);
                        value_str_imag = format!("{}", val.im);
                        break;
                    }
                }
                values.push(value_str_real);
                values.push(value_str_imag);
            }
            println!("{}", values.join(","));
        }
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
            let values: Vec<String> = row.iter().map(|v| format!("{}", v)).collect();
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
            let values: Vec<String> = row.iter().map(|v| format!("{}", v)).collect();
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
        let mut headers = vec!["frequency".to_string()];
        headers.extend(data.variables.iter().map(|v| v.name.clone()));
        println!("{}", headers.join(","));
        
        // Print data
        for (i, row) in data.data.iter().enumerate() {
            let mut values = vec![format!("{}", frequencies[i])];
            values.extend(row.iter().map(|v| format!("{}", v)));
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
        let mut headers = vec!["time".to_string()];
        headers.extend(data.variables.iter().map(|v| v.name.clone()));
        println!("{}", headers.join(","));
        
        // Print data
        for (i, row) in data.data.iter().enumerate() {
            let mut values = vec![format!("{}", time_points[i])];
            values.extend(row.iter().map(|v| format!("{}", v)));
            println!("{}", values.join(","));
        }
        
        Ok(())
    }
}
