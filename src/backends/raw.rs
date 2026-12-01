use super::{Backend, OutputData};
use crate::BackendError;

pub struct RawBackend {}

impl Backend for RawBackend {
    fn output_data(&self, _data: OutputData) -> Result<(), BackendError> {
        Err(BackendError::Unimplemented)
    }
}

impl RawBackend {
    pub fn new() -> Self {
        Self {}
    }
}
