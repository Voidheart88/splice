//! Internal prelude - the common vocabulary of the crate.
//!
//! This module is crate-private. It re-exports the types that nearly every
//! internal module needs, so module headers stay short:
//!
//! ```ignore
//! use crate::prelude::*;
//! ```
//!
//! It is deliberately small: only broadly shared items belong here. Anything
//! with a narrow audience stays an explicit import in its consumer.

pub use crate::frontends::Simulation;
pub use crate::models::{Element, Unit, Variable};
pub use crate::sim::commands::{AcSweep, SimulationCommand};
pub use crate::sim::options::{IntegrationMethodEnum, SimulationOption};
pub use crate::sim::preparation::PreparedSimulation;
pub use crate::sim::simulation_result::{Sim, SimulationResults, VariableTable};
pub use crate::sim::{Simulator, SimulatorError};
pub use crate::solver::{LinearSystem, Solver, SolverError, Solvers};
