use super::{Backend, OutputData};
use crate::backends::BackendError;

/// A backend for outputting simulation results as plots.
///
/// # Future Work
///
/// This backend is a placeholder for future plotting functionality.
/// The plotting implementation will need to be refactored to work with
/// the `OutputData` type from the transformation pipeline.
///
/// Currently returns `BackendError::Unimplemented` for all operations.
#[allow(dead_code)] // `pth` stored for future plotting implementation
pub struct PlotBackend {
    pth: String,
}

impl Backend for PlotBackend {
    /// Output prepared data as a plot
    fn output_data(&self, _data: OutputData) -> Result<(), BackendError> {
        Err(BackendError::Unimplemented)
    }
}

impl PlotBackend {
    /// Creates a new `PlotBackend` instance.
    ///
    /// # Parameters
    ///
    /// - `pth`: The file path where the plot will be saved.
    ///
    /// # Returns
    ///
    /// A new `PlotBackend` instance.
    pub const fn new(pth: String) -> Self {
        Self { pth }
    }
}
