//! Simulation tests

use crate::SimulationResults;
use crate::frontends::Simulation;
use crate::models::{
    CapacitorBundle, Element, ISourceBundle, ResistorBundle, Unit, VSourceBundle, VSourceSinBundle,
    VSourceStepBundle, Variable,
};
use crate::sim::Simulator;
use crate::sim::commands::{ACMode, AcSweep, SimulationCommand};
use crate::sim::get_vsource_value;
use crate::sim::is_vsource_with_name;
use crate::sim::options::{IntegrationMethodEnum, SimulationOption};
use crate::sim::simulation_result::Sim;
use crate::solver::{FaerSolver, NalgebraSolver, RSparseSolver};
use crate::spot::*;
use std::collections::HashMap;

mod ac;
pub mod allocation;
mod assembly;
mod baseline_timing;
mod dc;
mod initial_guess;
mod integration;
mod model_kind;
mod newton_armijo;
mod newton_armijo_kill;
mod op;
mod options;
mod pipeline;
mod preparation;
mod simulation_result;
mod solver_parity;
mod tran;
