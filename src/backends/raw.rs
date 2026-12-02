use super::{Backend, OutputData};
use crate::BackendError;

#[derive(Default)]
pub struct RawBackend {}

impl Backend for RawBackend {
    fn output_data(&self, _data: OutputData) -> Result<(), BackendError> {
        Err(BackendError::Unimplemented)
    }
}

impl RawBackend {
    pub const fn new() -> Self {
        Self {}
    }
}
