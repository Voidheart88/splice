//! Simulation tests

use std::sync::Arc;
use crate::SimulationResults;
use crate::frontends::Simulation;
use crate::models::{
    CapacitorBundle, Element, ISourceBundle, ResistorBundle, Unit, VSourceBundle, VSourceSinBundle,
    VSourceStepBundle, Variable,
};
use crate::sim::Simulator;
use crate::sim::commands::{ACMode, SimulationCommand};
use crate::sim::get_vsource_value;
use crate::sim::is_vsource_with_name;
use crate::sim::options::{IntegrationMethodEnum, SimulationOption};
use crate::sim::simulation_result::Sim;
use crate::solver::{FaerSolver, NalgebraSolver, RSparseSolver, Solver};
use crate::spot::*;

mod integration;
mod newton_armijo;
mod preparation;
mod simulation_result;
mod ac;
mod assembly;
mod dc;
mod initial_guess;
mod op;
mod options;
mod tran;
