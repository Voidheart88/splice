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
pub use api::*;

// CLI runner - the binary only needs `run`
mod runner;
pub use runner::run;

// Unified pipeline error type
pub(crate) mod error;

// Internal modules - not reachable from outside the crate.
pub(crate) mod backends;
pub(crate) mod cli;
pub(crate) mod network;

// Crate-private common vocabulary
pub(crate) mod prelude;

/// Declare an internal module that is `pub` only for the benchmark binaries.
///
/// The benchmarks are external crates (`harness = false`) that are built with
/// the `bench-internals` feature, so they can only see the internals when the
/// feature is enabled - the default build keeps everything crate-private.
macro_rules! bench_visible_module {
    ($($name:ident),+ $(,)?) => {
        $(
            #[cfg(not(feature = "bench-internals"))]
            pub(crate) mod $name;

            #[cfg(feature = "bench-internals")]
            #[doc(hidden)]
            pub mod $name;
        )+
    };
}

bench_visible_module!(frontends, models, sim, solver, spot);

// Crate-internal re-exports: the modules refer to `crate::X` for these.
pub(crate) use backends::BackendError;
pub(crate) use frontends::FrontendError;
pub(crate) use models::Variable;

use crate::prelude::*;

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
/// ```ignore
/// use splice::{run_sim_for_benchmark, solver::FaerSolver, frontends::Simulation};
///
/// // let sim: Simulation = /* ... */;
/// // run_sim_for_benchmark::<FaerSolver>(sim)?;
/// ```
#[doc(hidden)]
pub fn run_sim_for_benchmark<T: Solver>(sim: Simulation) -> Result<(), String> {
    let prepared = PreparedSimulation::try_from(sim).map_err(|e| format!("{e:?}"))?;
    let mut sim: Simulator<T> = Simulator::try_from(prepared).map_err(|e| format!("{e:?}"))?;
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
/// ```ignore
/// use splice::{run_sim_with_results, solver::FaerSolver, frontends::Simulation};
///
/// // let sim: Simulation = /* ... */;
/// // let results = run_sim_with_results::<FaerSolver>(sim)?;
/// ```
#[doc(hidden)]
pub fn run_sim_with_results<T: Solver>(sim: Simulation) -> Result<SimulationResults, String> {
    let prepared = PreparedSimulation::try_from(sim).map_err(|e| format!("{e:?}"))?;
    let mut sim: Simulator<T> = Simulator::try_from(prepared).map_err(|e| format!("{e:?}"))?;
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
mod tests;
