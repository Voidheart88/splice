use super::{Backend, OutputData};
use crate::spot::Numeric;
use crate::BackendError;
use serde::{Deserialize, Serialize};
use std::net::TcpStream;

#[derive(Debug, Serialize, Deserialize)]
struct NetworkResponse {
    status: String,
    results: Vec<NetworkSimulationResult>,
    error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct NetworkSimulationResult {
    r#type: String,
    variables: Vec<NetworkVariable>,
}

#[derive(Debug, Serialize, Deserialize)]
struct NetworkVariable {
    name: String,
    unit: String,
    value: Numeric,
}

pub struct NetworkBackend {
    stream: TcpStream,
}

impl Backend for NetworkBackend {
    fn output_data(&self, data: OutputData) -> Result<(), BackendError> {
        // Convert OutputData to network format and send
        let response = self.convert_output_data(&data)?;
        let mut stream = self.stream.try_clone()?; // Todo - mut should not happen in a data transformation pattern codebase
        msgpack_write(&mut stream, &response)?; // Todo - mut should not happen in a data transformation pattern codebase
        Ok(())
    }
}

impl NetworkBackend {
    pub const fn new(stream: TcpStream) -> Self {
        Self { stream }
    }

    fn build_network_variables(
        variables: &[crate::backends::pipeline::OutputVariable],
        row: &[crate::spot::Numeric],
    ) -> Vec<NetworkVariable> {
        variables
            .iter()
            .zip(row.iter())
            .map(|(var, &value)| NetworkVariable {
                name: var.name.clone(),
                unit: var.unit.clone(),
                value,
            })
            .collect()
    }

    fn convert_output_data(&self, data: &OutputData) -> Result<NetworkResponse, BackendError> {
        let variables = data
            .data
            .first()
            .map_or_else(Vec::new, |row| Self::build_network_variables(&data.variables, row));

        let result = NetworkSimulationResult {
            r#type: data.analysis_type.clone(),
            variables,
        };

        Ok(NetworkResponse {
            status: "success".to_string(),
            results: vec![result],
            error: None,
        })
    }
}

fn msgpack_write(stream: &mut TcpStream, value: &impl Serialize) -> Result<(), BackendError> {
    rmp_serde::encode::write(stream, value)
        .map_err(|e| BackendError::MessagePackEncodeError(e.to_string()))
}
