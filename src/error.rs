//! Unified error type for the Splice transformation pipeline.
//!
//! Each stage of the pipeline keeps its own specific error type
//! ([`FrontendError`], [`SimulatorError`], [`SolverError`], [`BackendError`]).
//! [`SpliceError`] composes them so the CLI and the binary can handle every
//! stage error through one type with `From` conversions.

use miette::Diagnostic;
use thiserror::Error;

use crate::backends::BackendError;
use crate::cli::CliError;
use crate::frontends::FrontendError;
use crate::sim::SimulatorError;
use crate::solver::SolverError;

/// Error raised by any stage of the transformation pipeline.
#[derive(Debug, Error, Diagnostic)]
pub enum SpliceError {
    /// CLI argument error.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Cli(#[from] CliError),

    /// Frontend (input parsing) error.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Frontend(#[from] FrontendError),

    /// Simulation error.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Simulation(#[from] SimulatorError),

    /// Linear solver error.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Solver(#[from] SolverError),

    /// Backend (output) error.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Backend(#[from] BackendError),
}
