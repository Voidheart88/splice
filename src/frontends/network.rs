//! Network Frontend - Receive circuits over TCP network connection
//!
//! # Transformation Pipeline
//!
//! ```text
//! Network → MessagePack → SerdeCircuit → Simulation
//! ```
//!
//! This frontend accepts TCP connections and receives serialized circuits.
//!
//! # Example
//!
//! ```no_run
//! // Create network frontend on port 8080
//! // Requires network port availability
//! // let frontend = NetworkFrontend::new(8080)?;
//! // Blocks until connection received
//! // let simulation = frontend.simulation()?;
//! ```

use std::collections::HashMap;
use std::net::TcpListener;
use std::sync::Arc;

use super::Element;
use super::Frontend;
use super::FrontendError;
use super::Simulation;
use super::Variable;
use super::serde::ProcessSerdeElement;
use super::serde::SerdeCircuit;
use rmp_serde::decode::from_read;

pub struct NetworkFrontend {
    listener: TcpListener,
    port: u16,
}

impl Frontend for NetworkFrontend {
    /// Transform network-received circuit into Simulation
    ///
    /// # Transformation Pipeline
    ///
    /// ```text
    /// TCP Stream → MessagePack → SerdeCircuit → Simulation
    /// ```
    ///
    /// # Note
    ///
    /// This method blocks until a connection is received.
    fn simulation(&self) -> Result<Simulation, FrontendError> {
        let (stream, _) = self.listener.accept()?;
        let circuit: SerdeCircuit = from_read(&stream)?;
        self.convert_circuit(circuit)
    }
}

impl NetworkFrontend {
    pub fn new(port: u16) -> Result<Self, FrontendError> {
        let listener = TcpListener::bind(format!("0.0.0.0:{port}"))?;
        Ok(Self { listener, port })
    }

    fn convert_circuit(&self, circuit: SerdeCircuit) -> Result<Simulation, FrontendError> {
        let mut elements: Vec<Element> = Vec::new();
        let mut variables: Vec<Variable> = Vec::new();
        let mut var_map: HashMap<Arc<str>, usize> = HashMap::new();

        circuit.elements.iter().for_each(|element| {
            element.process(&mut variables, &mut elements, &mut var_map);
        });

        let commands = circuit.simulations.into_iter().map(Into::into).collect();

        let options = circuit.options.into_iter().map(Into::into).collect();

        Ok(Simulation {
            elements,
            commands,
            options,
            variables,
        })
    }

    pub const fn get_port(&self) -> u16 {
        self.port
    }
}
