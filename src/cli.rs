//! Command line interface definition.
//!
//! [`Cli`] is the entry point of the transformation pipeline: it is converted
//! into the selected frontend ([`crate::frontends`]) and backend
//! ([`crate::backends`]) implementations via `TryFrom`.

use clap::Parser;
use miette::Diagnostic;
use thiserror::Error;

use crate::backends::Backends;
use crate::frontends::Frontends;
use crate::solver::Solvers;

/// Splice CLI arguments
#[derive(Parser)]
#[command(version, about, long_about = None)]
pub struct Cli {
    /// Input format of the circuit
    #[arg(short, long, default_value = "select")]
    pub frontend: Frontends,

    /// Linear solver backend
    #[arg(short, long, default_value = "faer-sparse")]
    pub solver: Solvers,

    /// Log verbosity level
    #[arg(short, long, default_value = "error")]
    pub verbose: log::Level,

    /// Output format of the results
    #[arg(short, long, default_value = "csv")]
    pub backend: Backends,

    /// Automatically tune simulation options
    #[arg(long, default_value = "false")]
    pub autotune: bool,

    /// Input file path
    pub path: Option<String>,
}

/// Errors raised while interpreting CLI arguments.
#[derive(Debug, Error, Diagnostic)]
pub enum CliError {
    /// No input path was provided.
    #[error("No Path given")]
    #[diagnostic(help("try setting a path when using Splice in cli mode"))]
    NoPathGiven,
}
