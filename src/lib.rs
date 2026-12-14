#![deny(unsafe_code)]
#![allow(clippy::missing_const_for_fn)]
#![warn(clippy::use_self)]
#![warn(clippy::option_if_let_else)]
#![warn(clippy::suboptimal_flops)]
#![warn(clippy::derive_partial_eq_without_eq)]
#![warn(clippy::or_fun_call)]
#![warn(clippy::too_many_arguments)]
#![warn(clippy::len_zero)]
#![warn(clippy::manual_range_contains)]
#![warn(clippy::manual_strip)]
#![warn(clippy::single_match)]
#![warn(clippy::derivable_impls)]
#![warn(clippy::collapsible_if)]
#![warn(clippy::redundant_clone)]
#![warn(clippy::ptr_arg)]

//! Splice - A blazingly fast circuit simulator
//!
//! This library provides circuit simulation capabilities with multiple solver backends.
//!
//! # Modules
//!
//! - `frontends` - Input parsers (SPICE, YAML, JSON)
//! - `models` - Circuit element implementations
//! - `sim` - Simulation engine and integration methods
//! - `solver` - Linear algebra solver backends
//! - `spot` - Type aliases and physical constants
//!
//! # Public API for Benchmarks
//!
//! The following functions are exposed for benchmarking (marked with `#[doc(hidden)]`):
//! - [`run_sim_for_benchmark()`] - Run simulation without returning results
//! - [`run_sim_with_results()`] - Run simulation and return results
//!
//! # Feature Flags
//!
//! - `bench-internals` - Enables benchmark utilities

// Public API module
pub mod api;

// CLI definition - public for the binary
pub mod cli;

// Unified pipeline error type
pub mod error;

// Internal modules - public for CLI but hidden from docs
#[doc(hidden)]
pub mod backends;
#[doc(hidden)]
pub mod frontends;
#[doc(hidden)]
pub mod models;
#[doc(hidden)]
pub mod network;
#[doc(hidden)]
pub mod sim;
#[doc(hidden)]
pub mod solver;
pub mod spot;

// Re-export the minimal public API
pub use api::*;
pub use error::SpliceError;
pub use models::Element;
pub use spot::ComplexNumeric;
pub use spot::Numeric;
pub use spot::{ELE_CHRG, KB, TEMP, UT};
pub use spot::{NUMERIC_ONE, NUMERIC_PI, NUMERIC_TEN, NUMERIC_TWO, NUMERIC_ZERO};

// Internal re-exports - hidden from docs
#[doc(hidden)]
pub use backends::{Backend, BackendError};
#[doc(hidden)]
pub use frontends::{Frontend, FrontendError};
#[doc(hidden)]
pub use models::Variable;

use frontends::Simulation;
use sim::Simulator;
use sim::simulation_result::SimulationResults;
use solver::Solver;

/// Run a simulation with a specific solver for benchmarking
///
/// This function is exposed for benchmarking purposes and returns a simple Result.
/// It runs the simulation to completion without returning detailed results.
///
/// # Type Parameters
///
/// * `T` - The solver type (must implement [`Solver`])
///
/// # Example
///
/// ```no_run
/// use splice::{run_sim_for_benchmark, solver::FaerSolver, frontends::Simulation};
///
/// // let sim: Simulation = /* ... */;
/// // run_sim_for_benchmark::<FaerSolver>(sim)?;
/// ```
#[doc(hidden)]
pub fn run_sim_for_benchmark<T: Solver>(sim: Simulation) -> Result<(), String> {
    let mut sim: Simulator<T> = Simulator::try_from(sim).map_err(|e| format!("{e:?}"))?;
    match sim.run() {
        Ok(_) => Ok(()),
        Err(e) => Err(format!("{e:?}")),
    }
}

/// Run a simulation with a specific solver and return results
///
/// This function is exposed for benchmarking purposes to get detailed simulation results.
/// It returns the complete [`SimulationResults`] for analysis.
///
/// # Type Parameters
///
/// * `T` - The solver type (must implement [`Solver`])
///
/// # Example
///
/// ```no_run
/// use splice::{run_sim_with_results, solver::FaerSolver, frontends::Simulation};
///
/// // let sim: Simulation = /* ... */;
/// // let results = run_sim_with_results::<FaerSolver>(sim)?;
/// ```
#[doc(hidden)]
pub fn run_sim_with_results<T: Solver>(sim: Simulation) -> Result<SimulationResults, String> {
    let mut sim: Simulator<T> = Simulator::try_from(sim).map_err(|e| format!("{e:?}"))?;
    match sim.run() {
        Ok(results) => Ok(results),
        Err(e) => Err(format!("{e:?}")),
    }
}

// Internal helper - not part of public API
#[cfg(feature = "bench-internals")]
#[doc(hidden)]
pub mod bench_prelude;

// Regression tests for identified issues
#[cfg(test)]
mod tests {
    pub mod api_coverage; // FIXME: Just put a mod.rs in the tests folder and do this there
    pub mod cli_coverage; // FIXME: Just put a mod.rs in the tests folder and do this there
    pub mod frontends_coverage; // FIXME: Just put a mod.rs in the tests folder and do this there
    pub mod lib_coverage; // FIXME: Just put a mod.rs in the tests folder and do this there
    pub mod regression; // FIXME: Just put a mod.rs in the tests folder and do this there
}
