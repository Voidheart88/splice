//! CLI runner - the imperative shell around the transformation pipeline.
//!
//! [`run`] parses the command line and drives
//! `CLI → Frontend → Simulation → Solver → Results → Backend → Output`.

use clap::Parser;
use log::info;
use miette::Result;
use std::io::IsTerminal;

use crate::backends::Backend;
use crate::cli::{Cli, Command};
use crate::frontends::Frontend;
use crate::network::network_loop;
use crate::prelude::*;

fn render_help_topic(topic: &str) -> Result<String> {
    crate::help::render_topic(topic).map_err(|message| miette::miette!(message))
}
/// Run the Splice CLI.
///
/// # Errors
///
/// Returns any error of the transformation pipeline, converted into the
/// crate's unified `SpliceError` and rendered as a diagnostic report.
pub fn run() -> Result<()> {
    let cli = Cli::parse();
    initialize_logging(cli.verbose)?;

    match &cli.command {
        Some(Command::Serve) => {
            network_loop(cli.solver);
            return Ok(());
        }
        Some(Command::Mcp) => {
            crate::mcp::mcp_loop()?;
            return Ok(());
        }
        Some(Command::Models { name }) => {
            let text = match name.as_deref() {
                Some(topic) => render_help_topic(topic)?,
                None => crate::help::render_topic_list(),
            };
            println!("{text}");
            return Ok(());
        }
        None => {}
    }

    info!("Splice - a blazingly fast circuit simulator");
    let frontend: Box<dyn Frontend> = (&cli).try_into()?;
    let simulation: Simulation = frontend.try_into()?;
    let results: SimulationResults = simulation.try_into()?;
    let backend: Box<dyn Backend> = (&cli).try_into()?;
    backend.output(results)?;

    info!("Finished without Errors");
    Ok(())
}

/// Initialize logging system
///
/// Without an explicit `--verbose` level the default depends on the output:
/// `info` on an interactive terminal, `error` when stdout is piped (keeps
/// machine-readable output clean).
///
/// Side effect: Initializes global logger
fn initialize_logging(level: Option<log::Level>) -> Result<()> {
    let level = level.unwrap_or_else(|| default_level(std::io::stdout().is_terminal()));
    simple_logger::init_with_level(level).expect(
        "Failed to initialize logger. This should not happen and indicates a system configuration issue.",
    );
    Ok(())
}

/// Default log level: `info` on a terminal, `error` when piped.
pub const fn default_level(interactive: bool) -> log::Level {
    if interactive {
        log::Level::Info
    } else {
        log::Level::Error
    }
}
