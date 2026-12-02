#![warn(clippy::use_self)]
#![warn(clippy::option_if_let_else)]
#![warn(clippy::suboptimal_flops)]
#![warn(clippy::derive_partial_eq_without_eq)]
#![warn(clippy::or_fun_call)]
#![warn(clippy::too_many_arguments)]
#![warn(clippy::len_zero)]
#![warn(clippy::manual_range_contains)]
#![warn(clippy::strip_prefix)]
#![warn(clippy::single_match)]
#![warn(clippy::derivable_impls)]
#![warn(clippy::collapsible_if)]
#![warn(clippy::redundant_clone)]
#![warn(clippy::ptr_arg)]

//! Splice CLI - Circuit Simulator Command Line Interface
//!
//! This is the main entry point for the Splice circuit simulator CLI.
//! For library usage, see the `splice` crate documentation.
//!
//! # Transformation Pipeline
//!
//! The main function follows a clear transformation pipeline:
//!
//! ```text
//! CLI → Frontend → Simulation → Solver → Results → Backend → Output
//! ```
//!
//! Each stage is implemented as a separate function for clarity and testability.

use clap::Parser;
use log::{error, info};
use miette::{Diagnostic, Result};
use thiserror::Error;

use splice::frontends::serde::{ProcessSerdeElement, SerdeCircuit, SerdeFormat};
use splice::models::{Element, Variable};
use splice::sim::Simulator;
use splice::sim::{SimulationCommand, SimulatorError, simulation_result::SimulationResults};
use splice::solver::pipeline::{SolverInput, SolverOutput};
use splice::solver::{FaerSolver, FaerSparseSolver, NalgebraSolver, RSparseSolver, Solvers};

// Import from modules directly (pub(crate) items accessible within crate)
use splice::backends::{
    Backend, BackendError, Backends, CsvBackend, NetworkBackend, PlotBackend, RawBackend,
};
use splice::frontends::{
    Frontend, FrontendError, Frontends, KicadFrontend, NetworkFrontend, SelectFrontend,
    SerdeFrontend, SpiceFrontend,
};

/// Splice CLI arguments
#[derive(Parser)]
#[command(version, about, long_about = None)]
struct Cli {
    #[arg(short, long, default_value = "select")]
    frontend: Frontends,

    #[arg(short, long, default_value = "faer-sparse")]
    solver: Solvers,

    #[arg(short, long, default_value = "error")]
    verbose: log::Level,

    #[arg(short, long, default_value = "csv")]
    backend: Backends,

    #[arg(long, default_value = "false")]
    autotune: bool,

    path: Option<String>,
}

/// Application-specific errors
#[derive(Debug, Error, Diagnostic)]
enum ApplicationError {
    #[error("No Path given")]
    #[diagnostic(help("try setting a path when using Splice in cli mode"))]
    NoPathGiven,
}

/// Run a simulation with a specific solver (internal helper)
fn run_sim<T: splice::solver::Solver>(
    sim: splice::frontends::Simulation,
) -> Result<SimulationResults, SimulatorError> {
    let mut sim: Simulator<T> = Simulator::from(sim);
    sim.run()
}

// FIXME: This belongs to the network or Frontend
/// Simple network server that handles circuit simulation requests
/// Uses a single port (8080) for both receiving circuits and sending results
fn network_loop(solver: Solvers) {
    // Start listener on port 8080
    let listener = match std::net::TcpListener::bind("0.0.0.0:8080") {
        Ok(l) => l,
        Err(e) => {
            error!("Failed to bind to port 8080: {}", e);
            return;
        }
    };

    info!("Network server started on port 8080 (single-port mode)");

    loop {
        // Accept incoming connection
        let (stream, addr) = match listener.accept() {
            Ok(conn) => conn,
            Err(e) => {
                error!("Failed to accept connection: {}", e);
                continue;
            }
        };

        info!("New connection from {}", addr);

        // Handle the connection in a simple request-response manner
        if let Err(e) = handle_network_connection(stream, solver) {
            error!("Connection handling error: {}", e);
        }
    }
}

// FIXME: This belongs to the network or Frontend. It also does not follow the pipeline Style
/// Handle a single network connection with request-response pattern
fn handle_network_connection(
    stream: std::net::TcpStream,
    solver: Solvers,
) -> Result<(), Box<dyn std::error::Error>> {
    // Read circuit from stream
    let circuit: SerdeCircuit = match rmp_serde::decode::from_read(&stream) {
        Ok(c) => c,
        Err(e) => {
            error!("Failed to decode circuit: {}", e);
            // Send error response
            let error_response = serde_json::json!({
                "status": "error",
                "error": format!("Failed to decode circuit: {}", e),
                "details": "Invalid MessagePack format"
            });
            let mut stream = stream.try_clone()?;
            rmp_serde::encode::write(&mut stream, &error_response)?;
            return Err(e.into());
        }
    };

    // Convert circuit to simulation
    let sim = match convert_serde_circuit_to_simulation(circuit) {
        Ok(s) => s,
        Err(e) => {
            error!("Failed to convert circuit: {}", e);
            let error_response = serde_json::json!({
                "status": "error",
                "error": format!("Circuit conversion failed: {}", e),
                "details": "Invalid circuit structure"
            });
            let mut stream = stream.try_clone()?;
            rmp_serde::encode::write(&mut stream, &error_response)?;
            return Err(e.into());
        }
    };

    // Run simulation
    let results = match solver {
        Solvers::Rsparse => run_sim::<RSparseSolver>(sim),
        Solvers::Nalgebra => run_sim::<NalgebraSolver>(sim),
        Solvers::Faer => run_sim::<FaerSolver>(sim),
        Solvers::FaerSparse => run_sim::<FaerSparseSolver>(sim),
    };

    let results = match results {
        Ok(res) => res,
        Err(e) => {
            error!("Simulation failed: {}", e);
            let error_response = serde_json::json!({
                "status": "error",
                "error": format!("Simulation failed: {}", e),
                "details": "Check circuit for convergence issues"
            });
            let mut stream = stream.try_clone()?;
            rmp_serde::encode::write(&mut stream, &error_response)?;
            return Err(e.into());
        }
    };

    // Send results back to client
    let mut stream = stream.try_clone()?;
    rmp_serde::encode::write(&mut stream, &results)?;

    info!("Successfully processed simulation request");
    Ok(())
}

// FIXME: This belongs to the SERDE F/E
/// Convert SerdeCircuit to Simulation (extracted from NetworkFrontend)
fn convert_serde_circuit_to_simulation(
    circuit: SerdeCircuit,
) -> Result<splice::frontends::Simulation, FrontendError> {
    use std::collections::HashMap;
    use std::sync::Arc;

    let mut elements: Vec<Element> = Vec::new();
    let mut variables: Vec<Variable> = Vec::new();
    let mut var_map: HashMap<Arc<str>, usize> = HashMap::new();

    circuit.elements.iter().for_each(|element| {
        element.process(&mut variables, &mut elements, &mut var_map);
    });

    let commands = circuit.simulations.into_iter().map(Into::into).collect();
    let options = circuit.options.into_iter().map(Into::into).collect();

    Ok(splice::frontends::Simulation {
        elements,
        commands,
        options,
        variables,
    })
}

/// Main entry point for the Splice CLI
///
/// Follows the transformation pipeline pattern:
/// CLI → Frontend → Simulation → Solver → Results → Backend → Output
fn main() -> Result<()> {
    let cli = Cli::parse();
    initialize_logging(cli.verbose)?;

    if cli.frontend == Frontends::Network && cli.backend == Backends::Network {
        network_loop(cli.solver);
    }

    info!("Splice - a blazingly fast circuit simulator");
    let frontend = create_frontend(&cli)?;
    let simulation = frontend.simulation()?;
    let prepared_sim = splice::sim::prepare_simulation(simulation, cli.autotune)?;
    let results = run_simulation(prepared_sim, cli.solver).map_err(|e| miette::miette!(e))?;

    // Stage 6: Create Backend (CLI + Path → Backend)
    let backend = create_backend(&cli, cli.path.as_deref().unwrap_or(""))?;

    // Stage 7: Output Results (Backend + Results → File/Network)
    backend.output(results)?;

    info!("Finished without Errors");
    Ok(())
}

/// Initialize logging system
///
/// Side effect: Initializes global logger
fn initialize_logging(level: log::Level) -> Result<()> {
    simple_logger::init_with_level(level)
        .expect("Failed to initialize logger. This should not happen and indicates a system configuration issue.");
    Ok(())
}

/// Stage 2: Create Frontend from CLI arguments
///
/// # Transformation
///
/// `Cli + Path → Box<dyn Frontend>`
///
/// # Frontend Types
///
/// - **SPICE**: Parses SPICE netlist files
/// - **YAML/JSON**: Parses serialized circuit descriptions
/// - **KiCad**: Parses KiCad schematic files
/// - **Network**: Receives circuits over TCP
/// - **Select**: Auto-detects format from file extension
fn create_frontend(cli: &Cli) -> Result<Box<dyn Frontend>> {
    let path = cli.path.as_ref().ok_or(ApplicationError::NoPathGiven)?;

    info!("Read schematic");

    let frontend: Box<dyn Frontend> = match cli.frontend {
        Frontends::Spice => Box::new(SpiceFrontend::new(path.clone())),
        Frontends::Yaml => Box::new(SerdeFrontend::try_new_from_path(
            path.clone(),
            SerdeFormat::Yaml,
        )?),
        Frontends::Json => Box::new(SerdeFrontend::try_new_from_path(
            path.clone(),
            SerdeFormat::Json,
        )?),
        Frontends::Network => {
            let frontend = NetworkFrontend::new(8080)?;
            info!("Network frontend started on port {}", frontend.get_port());
            Box::new(frontend)
        }
        Frontends::Kicad => Box::new(KicadFrontend::new()),
        Frontends::Select => SelectFrontend::try_from_path(path.clone())?,
    };

    Ok(frontend)
}

/// Stage 5: Run simulation with specified solver
///
/// # Transformation Pipeline
///
/// ```text
/// Simulation → SolverInput → Simulator → SolverOutput → SimulationResults
/// ```
///
/// # Solver Options
///
/// - **Rsparse**: Rust sparse matrix solver
/// - **Nalgebra**: Dense linear algebra library
/// - **Faer**: Fast Rust linear algebra
/// - **FaerSparse**: Sparse variant of Faer
fn run_simulation(
    simulation: splice::frontends::Simulation,
    solver_type: Solvers,
) -> Result<SimulationResults, SimulatorError> {
    info!("Simulate!");

    // Use first command from simulation (or default to Op)
    let command = simulation
        .commands
        .first()
        .cloned()
        .unwrap_or(SimulationCommand::Op);

    // Stage 5a: Build solver input
    let input = SolverInput::from_simulation(simulation.clone(), command, None);

    // Stage 5b: Run solver pipeline
    let output = run_solver_pipeline(input, solver_type)?;

    // Stage 5c: Convert output to results
    let sim_result = output.into_simulation_result();

    Ok(SimulationResults {
        results: vec![sim_result],
        options: simulation.options,
    })
}

/// Run solver using pipeline interface
///
/// # Transformation
///
/// `SolverInput + SolverType → SolverOutput`
fn run_solver_pipeline(
    input: SolverInput,
    solver_type: Solvers,
) -> Result<SolverOutput, SimulatorError> {
    match solver_type {
        Solvers::Rsparse => run_sim_pipeline::<RSparseSolver>(input),
        Solvers::Nalgebra => run_sim_pipeline::<NalgebraSolver>(input),
        Solvers::Faer => run_sim_pipeline::<FaerSolver>(input),
        Solvers::FaerSparse => run_sim_pipeline::<FaerSparseSolver>(input),
    }
}

/// Generic solver pipeline runner
fn run_sim_pipeline<T: splice::solver::Solver + 'static>(
    input: SolverInput,
) -> Result<SolverOutput, SimulatorError> {
    use splice::sim::Simulator;

    // Create simulator from input with specific solver type
    let mut simulator: Simulator<T> = Simulator::from(input.simulation);

    // Run simulation
    let results = simulator.run()?;

    // Convert to solver output
    let mut outputs = SolverOutput::from_results(results);

    // Return first output (for single command execution)
    Ok(outputs
        .pop()
        .unwrap_or_else(|| SolverOutput::failed(input.command, 0)))
}

/// Stage 6: Create Backend from CLI arguments
///
/// # Transformation
///
/// `Cli + Path → Box<dyn Backend>`
///
/// # Backend Types
///
/// - **CSV**: Writes results to CSV file
/// - **Raw**: Writes raw binary data
/// - **Plot**: Generates plots and saves to file
/// - **Network**: Sends results over TCP connection
fn create_backend(cli: &Cli, path: &str) -> Result<Box<dyn Backend>> {
    let backend: Box<dyn Backend> = match cli.backend {
        Backends::Csv => Box::new(CsvBackend::new()),
        Backends::Raw => Box::new(RawBackend::new()),
        Backends::Plot => Box::new(PlotBackend::new(path.to_string())),
        Backends::Network => {
            // Network backend requires accepting connection from frontend
            // Current implementation uses a temporary listener on port 8081
            let listener = std::net::TcpListener::bind("0.0.0.0:8081")
                .map_err(|e| BackendError::IoError(e.to_string()))?;
            let (stream, _) = listener
                .accept()
                .map_err(|e| BackendError::IoError(e.to_string()))?;
            Box::new(NetworkBackend::new(stream))
        }
    };

    Ok(backend)
}
