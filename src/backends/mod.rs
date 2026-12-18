mod csv;
mod html;
mod interactive;
pub mod pipeline;
mod plot;
mod raw;

use num::ToPrimitive;

pub use csv::CsvBackend;
pub use html::HtmlBackend;
pub use pipeline::{OutputData, prepare_output};
pub use plot::PlotBackend;
pub use raw::RawBackend;

use clap::ValueEnum;
use miette::Diagnostic;
use plotters::drawing::DrawingAreaErrorKind;
use thiserror::Error;

use crate::cli::Cli;
use crate::error::SpliceError;
use crate::prelude::SimulationResults;
use crate::spot::Numeric;

/// Error that can occur during output.
#[derive(Debug, Error, Diagnostic)]
pub enum BackendError {
    /// Error that occurs when the output option is not implemented.
    #[error("This output option is not implemented")]
    #[diagnostic(help("Choose a different output option or implement this one"))]
    Unimplemented,

    /// Error that occurs during plotting.
    #[error("An error occurred during plotting: {0}")]
    PlotError(String),

    /// Error that occurs when data validation fails.
    #[error("Data validation error: {0}")]
    ValidationError(String),

    /// Error that occurs when no min/max value can be found for plotting.
    #[error("Cannot find Max or Min value for plotting")]
    #[diagnostic(help("This is an error and should be reported on GitHub"))]
    CantFindMaxMin,

    #[error("MessagePack encode error: {0}")]
    #[diagnostic(help("Failed to encode MessagePack data"))]
    MessagePackEncodeError(String),
    #[error("IO error: {0}")]
    #[diagnostic(help("Check file permissions and paths"))]
    IoError(String),
}

impl From<DrawingAreaErrorKind<std::io::Error>> for BackendError {
    fn from(err: DrawingAreaErrorKind<std::io::Error>) -> Self {
        Self::PlotError(format!("{err:?}"))
    }
}

impl From<std::io::Error> for BackendError {
    fn from(err: std::io::Error) -> Self {
        Self::IoError(err.to_string())
    }
}

impl From<rmp_serde::encode::Error> for BackendError {
    fn from(err: rmp_serde::encode::Error) -> Self {
        Self::MessagePackEncodeError(err.to_string())
    }
}

/// Enum for selecting different output options.
#[derive(Copy, Clone, ValueEnum, PartialEq, Eq, PartialOrd, Ord)]
pub enum Backends {
    /// CSV output.
    Csv,
    /// Raw output.
    Raw,
    /// Plot output.
    Plot,
    /// HTML report output with embedded plots.
    Html,
}

/// Trait for various output types.
///
/// # Transformation Pipeline
///
/// Backends follow a clear transformation pattern:
///
/// ```text
/// SimulationResults → OutputData → File/Network
/// ```
///
/// Implementations should:
/// 1. Implement `output_data()` for the actual output logic
/// 2. Optionally override `output()` for custom preparation
///
/// # Example
///
/// ```ignore
/// use splice::backends::{Backend, OutputData, BackendError};
///
/// // Implement backend trait
/// // impl Backend for MyBackend {
/// //     fn output_data(&self, data: OutputData) -> Result<(), BackendError> {
/// //         // Write data to file/network/etc.
/// //     }
/// // }
/// ```
pub trait Backend {
    /// Perform output for pre-prepared output data
    ///
    /// This is the primary method to implement. It receives
    /// backend-agnostic output data and writes it to the destination.
    ///
    /// # Parameters
    ///
    /// - `data`: Output data to write
    ///
    /// # Returns
    ///
    /// A `Result` which is `Ok` if the output was successful,
    /// or an `BackendError` if an error occurred.
    fn output_data(&self, data: OutputData) -> Result<(), BackendError>;

    /// Perform output for simulation results
    ///
    /// This is a convenience method that prepares the output data
    /// and then calls `output_data()`. Override this if you need
    /// custom preparation logic.
    ///
    /// # Parameters
    ///
    /// - `results`: Simulation results to output
    ///
    /// # Returns
    ///
    /// A `Result` which is `Ok` if the output was successful,
    /// or an `BackendError` if an error occurred.
    fn output(&self, results: SimulationResults) -> Result<(), BackendError> {
        let output_data_list = prepare_output(&results)?;
        output_data_list
            .into_iter()
            .try_for_each(|data| self.output_data(data))?;
        Ok(())
    }
}

impl TryFrom<&Cli> for Box<dyn Backend> {
    type Error = SpliceError;

    /// Selects the backend requested on the command line.
    ///
    /// # Errors
    ///
    /// Fails when the backend cannot be constructed.
    fn try_from(cli: &Cli) -> Result<Self, Self::Error> {
        let path = cli.path.as_deref().unwrap_or("");

        let backend: Self = match cli.backend {
            Backends::Csv => Box::new(CsvBackend::new()),
            Backends::Raw => Box::new(RawBackend::new("raw".into(), path.to_string())),
            Backends::Plot => Box::new(PlotBackend::new("plots".into(), path.to_string())),
            Backends::Html => Box::new(HtmlBackend::new(
                "reports".into(),
                format!("Simulation Report: {}", path),
            )),
        };

        Ok(backend)
    }
}

/// Convert a magnitude to decibels for plotting, floored at -100 dB.
///
/// Shared by the static SVG plot backend and the interactive HTML plot so
/// both display the same curve for AC analysis.
pub fn db_scale(value: Numeric) -> Numeric {
    if value > 0.0 {
        20.0 * value.log10()
    } else {
        -100.0
    }
}

/// Converts a [`Numeric`] into the `f64` the plotting crates require.
///
/// `Numeric` is an alias today, but it may become any numeric type: the
/// conversion is explicit and goes through [`num::ToPrimitive`] instead of
/// assuming the alias.
pub fn to_plot_f64(value: Numeric) -> f64 {
    value
        .to_f64()
        .expect("Numeric converts to f64 for plotting")
}

#[cfg(test)]
mod tests;
