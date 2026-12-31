//! Command line interface definition.
//!
//! [`Cli`] is the entry point of the transformation pipeline: it is converted
//! into the selected frontend ([`crate::frontends`]) and backend
//! ([`crate::backends`]) implementations via `TryFrom`.

use clap::{Parser, Subcommand};
use miette::Diagnostic;
use thiserror::Error;

use crate::backends::Backends;
use crate::frontends::Frontends;
use crate::solver::Solvers;

/// Splice CLI arguments
#[derive(Parser)]
#[command(version, about, long_about = None)]
pub struct Cli {
    /// Optional subcommand
    #[command(subcommand)]
    pub command: Option<Command>,

    /// Input format of the circuit
    #[arg(short, long, default_value = "select")]
    pub frontend: Frontends,

    /// Linear solver backend
    #[arg(short, long, default_value = "auto", global = true)]
    pub solver: Solvers,

    /// Log verbosity level (default: info on a terminal, error when piped)
    #[arg(short, long, global = true)]
    pub verbose: Option<log::Level>,

    /// Output format of the results
    #[arg(short, long, default_value = "csv")]
    pub backend: Backends,

    /// Input file path
    pub path: Option<String>,
}

/// Optional subcommands
#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Run the network simulation server (listens on `SPLICE_NETWORK_ADDR`)
    Serve,
    /// Run the Model Context Protocol server over stdio
    Mcp,
    /// List or show help for supported models and commands
    Models {
        /// Topic name or alias (case-insensitive). Omit to list all topics.
        name: Option<String>,
    },
}

/// Errors raised while interpreting CLI arguments.
#[derive(Debug, Error, Diagnostic)]
pub enum CliError {
    /// No input path was provided.
    #[error("No Path given")]
    #[diagnostic(help("try setting a path when using Splice in cli mode"))]
    NoPathGiven,
}
