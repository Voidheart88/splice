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
//! Create network frontend on port 8080:
//!
//! ```ignore
//! # use splice::frontends::network::NetworkFrontend;
//! let frontend = NetworkFrontend::new(8080)?;
//! // Blocks until connection received
//! // let simulation = frontend.simulation()?;
//! ```

// FIXME: Since network is not realy a front- or backend, we might refactor these parts to the network module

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
use crate::sim::options::SimulationOption;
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
        let mut variables: Vec<Variable> = Vec::new();
        let mut var_map: HashMap<Arc<str>, usize> = HashMap::new();

        let elements: Vec<Element> = circuit
            .elements
            .iter()
            .map(|element| element.process(&mut variables, &mut var_map))
            .collect();

        let commands = circuit.simulations.into_iter().map(Into::into).collect();

        let options = circuit
            .options
            .into_iter()
            .map(SimulationOption::try_from)
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Simulation {
            elements,
            commands,
            options,
            variables,
            subcircuits: vec![],
            models: HashMap::new(),
        })
    }

    pub const fn get_port(&self) -> u16 {
        self.port
    }
}
