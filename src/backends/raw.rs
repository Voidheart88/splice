use super::{Backend, OutputData};
use crate::BackendError;
use crate::sim::simulation_result::SimulationResults;

pub struct RawBackend {}

impl Backend for RawBackend {
    fn output(&self, _res: SimulationResults) -> Result<(), BackendError> {
        // Use the default implementation which calls output_data()
        Backend::output(self, _res)
    }
    
    fn output_data(&self, _data: OutputData) -> Result<(), BackendError> {
        Err(BackendError::Unimplemented)
    }
}

impl RawBackend {
    pub fn new() -> Self {
        Self {}
    }
}
