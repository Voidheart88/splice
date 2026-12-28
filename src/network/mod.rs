//! Network Module - TCP server for Splice
//!
//! Contains [`network_loop`] - the MessagePack request-response server loop
//! started by the `serve` subcommand.

use std::collections::HashMap;
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

use log::{error, info};

use crate::frontends::FrontendError;
use crate::frontends::serde::{ProcessSerdeElement, SerdeCircuit};
use crate::models::Elements;
use crate::prelude::*;
use crate::solver::{
    FaerSolver, FaerSparseSolver, NalgebraSolver, RSparseSolver, SolverSelector, SpliceKluSolver,
    SpliceSolver,
};

/// Run a simulation with a specific solver
fn run_sim<T: Solver>(sim: Simulation) -> Result<SimulationResults, SimulatorError> {
    let prepared = PreparedSimulation::try_from(sim)?;
    let mut sim: Simulator<T> = Simulator::try_from(prepared)?;
    sim.run()
}

/// Simple network server that handles circuit simulation requests.
/// Uses `SPLICE_NETWORK_ADDR` (defaulting to `0.0.0.0:8080`) for receiving circuits and sending results.
pub fn network_loop(solver: Solvers) {
    let addr = std::env::var("SPLICE_NETWORK_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".to_string());
    let listener = match TcpListener::bind(&addr) {
        Ok(l) => l,
        Err(e) => {
            error!("Failed to bind to {addr}: {e}");
            return;
        }
    };

    info!("Network server listening on {addr}");

    // Server loop: runs forever, handling each incoming connection.
    listener.incoming().for_each(|stream_res| {
        let stream = match stream_res {
            Ok(s) => s,
            Err(e) => {
                error!("Accept error: {e}");
                return;
            }
        };
        if let Err(e) = handle_network_connection(stream, solver) {
            error!("Connection handling error: {e}");
        }
    });
}

/// Handle a single network connection with request-response pattern
fn handle_network_connection(
    mut stream: TcpStream,
    solver: Solvers,
) -> Result<(), Box<dyn std::error::Error>> {
    let circuit: SerdeCircuit = match rmp_serde::decode::from_read(&stream) {
        Ok(c) => c,
        Err(e) => {
            error!("Failed to decode circuit: {e}");
            let error_response = serde_json::json!({
                "status": "error",
                "error": format!("Failed to decode circuit: {e}"),
            });
            rmp_serde::encode::write(&mut stream, &error_response)?;
            return Err(Box::new(e));
        }
    };

    info!("Received circuit with {} elements", circuit.elements.len());

    let simulation = match Simulation::try_from(circuit) {
        Ok(s) => s,
        Err(e) => {
            error!("Failed to convert circuit to simulation: {e}");
            let error_response = serde_json::json!({
                "status": "error",
                "error": format!("Failed to convert circuit: {e}"),
            });
            rmp_serde::encode::write(&mut stream, &error_response)?;
            return Err(Box::new(e));
        }
    };

    let results = match solver {
        Solvers::Rsparse => run_sim::<RSparseSolver>(simulation),
        Solvers::Nalgebra => run_sim::<NalgebraSolver>(simulation),
        Solvers::Faer => run_sim::<FaerSolver>(simulation),
        Solvers::FaerSparse => run_sim::<FaerSparseSolver>(simulation),
        Solvers::Splice => run_sim::<SpliceSolver>(simulation),
        Solvers::SpliceKlu => run_sim::<SpliceKluSolver>(simulation),
        Solvers::Auto => match SolverSelector::for_simulation(&simulation) {
            Solvers::SpliceKlu => run_sim::<SpliceKluSolver>(simulation),
            _ => run_sim::<SpliceSolver>(simulation),
        },
    };

    let results = match results {
        Ok(r) => r,
        Err(e) => {
            error!("Simulation failed: {e}");
            let error_response = serde_json::json!({
                "status": "error",
                "error": format!("Simulation failed: {e}"),
            });
            rmp_serde::encode::write(&mut stream, &error_response)?;
            return Err(Box::new(e));
        }
    };

    rmp_serde::encode::write(&mut stream, &results)?;

    info!("Successfully processed simulation request");
    Ok(())
}

impl TryFrom<SerdeCircuit> for Simulation {
    type Error = FrontendError;

    fn try_from(circuit: SerdeCircuit) -> Result<Self, Self::Error> {
        let mut variables: Vec<Variable> = Vec::new();
        let mut var_map: HashMap<Arc<str>, usize> = HashMap::new();

        // The frontend builds the store as it processes (slice 4: no
        // intermediate `Vec<Element>`).
        let mut store = Elements::default();
        circuit.elements.iter().for_each(|element| {
            let processed = element.process(&mut variables, &mut var_map);
            store.push_element(&processed);
        });

        let commands = circuit.simulations.into_iter().map(Into::into).collect();
        let options = circuit
            .options
            .into_iter()
            .map(SimulationOption::try_from)
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Self::new(
            commands,
            options,
            store,
            variables,
            vec![],
            HashMap::new(),
        ))
    }
}
