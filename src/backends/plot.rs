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
pub struct PlotBackend;

impl Backend for PlotBackend {
    /// Output prepared data as a plot
    fn output_data(&self, _data: OutputData) -> Result<(), BackendError> {
        Err(BackendError::Unimplemented)
    }
}

impl Default for PlotBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl PlotBackend {
    /// Creates a new `PlotBackend` instance.
    ///
    /// # Returns
    ///
    /// A new `PlotBackend` instance.
    pub const fn new() -> Self {
        Self
    }
}
