#![warn(clippy::use_self)]
#![warn(clippy::option_if_let_else)]
#![warn(clippy::suboptimal_flops)]
#![warn(clippy::derive_partial_eq_without_eq)]
#![warn(clippy::or_fun_call)]
#![warn(clippy::too_many_arguments)]
#![warn(clippy::len_zero)]
#![warn(clippy::manual_range_contains)]
#![warn(clippy::manual_strip)]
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
use log::info;
use miette::{Diagnostic, Result};
use thiserror::Error;

use splice::backends::{
    Backend, BackendError, Backends, CsvBackend, HtmlBackend, NetworkBackend, PlotBackend,
    RawBackend,
};
use splice::frontends::serde::SerdeFormat;
use splice::frontends::{
    Frontend, Frontends, KicadFrontend, NetworkFrontend, SelectFrontend, SerdeFrontend,
    SpiceFrontend,
};
use splice::sim::{SimulationCommand, SimulatorError, simulation_result::SimulationResults};
use splice::solver::pipeline::{SolverInput, SolverOutput};
use splice::solver::{FaerSolver, FaerSparseSolver, NalgebraSolver, RSparseSolver, Solvers};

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

/// Main entry point for the Splice CLI
///
/// Follows the transformation pipeline pattern:
/// CLI → Frontend → Simulation → Solver → Results → Backend → Output
/// Wrap an I/O error as a backend error.
fn to_backend_error(e: std::io::Error) -> BackendError {
    BackendError::IoError(e.to_string())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    initialize_logging(cli.verbose)?;

    if cli.frontend == Frontends::Network && cli.backend == Backends::Network {
        splice::network::network_loop(cli.solver);
    }

    info!("Splice - a blazingly fast circuit simulator");
    let frontend: Box<dyn Frontend> = (&cli).try_into()?;
    let simulation = frontend.simulation()?;
    let prepared_sim = splice::sim::prepare_simulation(simulation, cli.autotune)?;
    let results: SimulationResults = SimulationRequest(prepared_sim, cli.solver)
        .try_into()
        .map_err(|e: SimulatorError| miette::miette!(e))?;
    let backend: Box<dyn Backend> =
        BackendRequest(&cli, cli.path.as_deref().unwrap_or("")).try_into()?;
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

/// Create Frontend from CLI arguments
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
impl TryFrom<&Cli> for Box<dyn Frontend> {
    type Error = miette::Report;

    fn try_from(cli: &Cli) -> Result<Self> {
        let path = cli.path.as_ref().ok_or(ApplicationError::NoPathGiven)?;

        info!("Read schematic");

        let frontend: Self = match cli.frontend {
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
}

/// Run simulation with specified solver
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
struct SimulationRequest(splice::frontends::Simulation, Solvers);

impl TryFrom<SimulationRequest> for SimulationResults {
    type Error = SimulatorError;

    fn try_from(
        SimulationRequest(simulation, solver_type): SimulationRequest,
    ) -> Result<Self, Self::Error> {
        info!("Simulate!");

        let command = simulation
            .commands
            .first()
            .cloned()
            .unwrap_or(SimulationCommand::Op);
        let input = SolverInput::from_simulation(simulation.clone(), command, None);
        let output = match solver_type {
            Solvers::Rsparse => run_sim_pipeline::<RSparseSolver>(input),
            Solvers::Nalgebra => run_sim_pipeline::<NalgebraSolver>(input),
            Solvers::Faer => run_sim_pipeline::<FaerSolver>(input),
            Solvers::FaerSparse => run_sim_pipeline::<FaerSparseSolver>(input),
        }?;
        let sim_result = output.into_simulation_result();

        Ok(Self {
            results: vec![sim_result],
            options: simulation.options,
        })
    }
}

/// Generic solver pipeline runner
fn run_sim_pipeline<T: splice::solver::Solver + 'static>(
    input: SolverInput,
) -> Result<SolverOutput, SimulatorError> {
    use splice::sim::Simulator;
    let mut simulator: Simulator<T> = Simulator::from(input.simulation);
    let results = simulator.run()?;
    let command = input.command;
    Ok(SolverOutput::from_results(results)
        .into_iter()
        .next()
        .unwrap_or_else(|| SolverOutput::failed(command, 0)))
}

/// Create Backend from CLI arguments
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
struct BackendRequest<'a>(&'a Cli, &'a str);

impl TryFrom<BackendRequest<'_>> for Box<dyn Backend> {
    type Error = miette::Report;

    fn try_from(BackendRequest(cli, path): BackendRequest<'_>) -> Result<Self> {
        let backend: Self = match cli.backend {
            Backends::Csv => Box::new(CsvBackend::new()),
            Backends::Raw => Box::new(RawBackend::new("raw".into(), path.to_string())),
            Backends::Plot => Box::new(PlotBackend::new("plots".into(), path.to_string())),
            Backends::Network => {
                let default_addr = "0.0.0.0:8081".to_string();
                let addr = std::env::var("SPLICE_NETWORK_ADDR").unwrap_or(default_addr);
                let listener = std::net::TcpListener::bind(&addr).map_err(to_backend_error)?;
                let (stream, _) = listener.accept().map_err(to_backend_error)?;
                Box::new(NetworkBackend::new(stream))
            }
            Backends::Html => Box::new(HtmlBackend::new(
                "reports".into(),
                format!("Simulation Report: {}", path),
            )),
        };

        Ok(backend)
    }
}
