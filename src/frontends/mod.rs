pub mod frontend_utils;
pub mod help;
pub mod kicad;
pub mod ngspice;
pub mod serde;
pub mod spice;
pub mod spice_parser_helpers;
pub mod splice;

pub use frontend_utils::validate_unique_elements;

use std::collections::HashMap;
use std::io;
use std::sync::Arc;

use clap::ValueEnum;
use miette::Diagnostic;
use thiserror::Error;

use crate::cli::Cli;
use crate::cli::CliError::NoPathGiven;
use crate::error::SpliceError;
use crate::frontends::spice::{ModelParams, SubCircuit};
use crate::models::variable_utils::VariableBuilder;
use crate::models::*;
use crate::sim::commands::SimulationCommand;
use crate::sim::options::SimulationOption;
use crate::solver::Solvers;
use crate::spot::Numeric;
pub use kicad::KicadFrontend;
pub use ngspice::NgspiceFrontend;
pub use serde::SerdeFrontend;
pub use spice::SpiceFrontend;
pub use splice::SpliceFrontend;

/// Supported frontends for CLI selection.
#[derive(Copy, Clone, ValueEnum, PartialEq, Eq, PartialOrd, Ord)]
pub enum Frontends {
    Splice,
    Spice,
    Ngspice,
    Yaml,
    Json,
    Kicad,
    Select,
}

#[derive(Debug, Error, Diagnostic)]
pub enum FrontendError {
    #[error("A suitable frontend could not be found")]
    #[diagnostic(help(
        "No frontend found that can handle the given input.\n Please check if the file format is supported."
    ))]
    FrontendNotFound,

    #[error("Element {0} already in circuit")]
    #[diagnostic(help("Rename one of the elements: {0}"))]
    ElementDouble(String),

    #[error("IO Error: {0}")]
    #[diagnostic(help("Check the path"))]
    IoError(String),

    #[error("Parse Error \n{0}")]
    #[diagnostic(help("Check Element"))]
    ParseError(String),

    #[error("Parse Command Error")]
    #[diagnostic(help("{0}"))]
    ParseCommandError(String),

    #[error("FileReadError")]
    #[diagnostic(help("{0}"))]
    FileReadError(String),

    #[error("MessagePack decode error: {0}")]
    #[diagnostic(help("Invalid MessagePack data received"))]
    MessagePackDecodeError(String),

    #[error("MessagePack encode error: {0}")]
    #[diagnostic(help("Failed to encode MessagePack data"))]
    MessagePackEncodeError(String),
}

impl From<io::Error> for FrontendError {
    fn from(error: io::Error) -> Self {
        Self::IoError(format!("{error}"))
    }
}

impl From<rmp_serde::decode::Error> for FrontendError {
    fn from(error: rmp_serde::decode::Error) -> Self {
        Self::MessagePackDecodeError(error.to_string())
    }
}

impl From<rmp_serde::encode::Error> for FrontendError {
    fn from(error: rmp_serde::encode::Error) -> Self {
        Self::MessagePackEncodeError(error.to_string())
    }
}

impl From<std::num::ParseFloatError> for FrontendError {
    fn from(error: std::num::ParseFloatError) -> Self {
        Self::ParseCommandError(format!("{error}"))
    }
}

impl From<std::num::ParseIntError> for FrontendError {
    fn from(error: std::num::ParseIntError) -> Self {
        Self::ParseCommandError(format!("{error}"))
    }
}

impl From<serde_json::Error> for FrontendError {
    fn from(error: serde_json::Error) -> Self {
        Self::ParseCommandError(format!("{error}"))
    }
}

impl From<serde_yml::Error> for FrontendError {
    fn from(error: serde_yml::Error) -> Self {
        Self::ParseCommandError(format!("{error}"))
    }
}

pub struct SelectFrontend {}

impl SelectFrontend {
    /// Automatically select a frontend from a file extension
    ///
    /// # Arguments
    ///
    /// * `pth` - Path to the circuit file
    ///
    /// # Returns
    ///
    /// * `Ok(Box<dyn Frontend>)` - The appropriate frontend for the file extension
    /// * `Err(FrontendError::FrontendNotFound)` - Unknown file extension
    ///
    /// # Supported Extensions
    ///
    /// - `.yml`, `.yaml` - YAML format (SerdeFrontend)
    /// - `.json` - JSON format (SerdeFrontend)
    /// - `.kicad_sch` - KiCad schematic (KicadFrontend)
    /// - `.spl`, `.splice`, `.cir`, `.lib` - Splice netlist (SpliceFrontend)
    /// - `.sp`, `.net` - ngspice netlist (NgspiceFrontend)
    ///
    /// **Mutation coverage**
    /// - `src/frontends/mod.rs` — `SelectFrontend::try_from_path`
    ///   - Kills mutant: `delete match arm "yml" in SelectFrontend::try_from_path` (tested by `test_try_from_path_yml_extension`)
    ///   - Kills mutant: `delete match arm "yaml" in SelectFrontend::try_from_path` (tested by `test_try_from_path_yaml_extension`)
    ///   - Kills mutant: `delete match arm "json" in SelectFrontend::try_from_path` (tested by `test_try_from_path_json_extension`)
    ///   - Kills mutant: `delete match arm "kicad_sch" in SelectFrontend::try_from_path` (tested by `test_try_from_path_kicad_sch_extension`)
    ///   - Kills mutant: `delete match arm "cir" in SelectFrontend::try_from_path` (tested by `test_try_from_path_cir_extension`)
    ///   - Kills mutant: `delete match arm "lib" in SelectFrontend::try_from_path` (tested by `test_try_from_path_lib_extension`)
    ///   - Kills mutant: `delete match arm "sp" in SelectFrontend::try_from_path` (tested by `test_try_from_path_sp_extension`)
    ///   - Kills mutant: `delete match arm "net" in SelectFrontend::try_from_path` (tested by `test_try_from_path_net_extension`)
    ///   - Kills mutant: `replace _ => Err(FrontendError::FrontendNotFound) with Ok(...)` (tested by `test_try_from_path_unknown_extension`, `test_try_from_path_no_extension`)
    pub fn try_from_path(pth: String) -> Result<Box<dyn Frontend>, FrontendError> {
        let end = pth
            .split(".")
            .last()
            .ok_or(FrontendError::FrontendNotFound)?;
        match end {
            "yml" => Ok(Box::new(SerdeFrontend::try_new_from_path(
                pth,
                serde::SerdeFormat::Yaml,
            )?)),
            "yaml" => Ok(Box::new(SerdeFrontend::try_new_from_path(
                pth,
                serde::SerdeFormat::Yaml,
            )?)),
            "json" => Ok(Box::new(SerdeFrontend::try_new_from_path(
                pth,
                serde::SerdeFormat::Json,
            )?)),
            "kicad_sch" => Ok(Box::new(KicadFrontend::try_new_from_path(pth)?)),
            "cir" | "lib" | "spl" | "splice" => Ok(Box::new(SpliceFrontend::new(pth))),
            "sp" | "net" => Ok(Box::new(NgspiceFrontend::new(pth))),
            _ => Err(FrontendError::FrontendNotFound),
        }
    }
}

/// Target kind for an initial condition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IcTargetKind {
    /// Resolve as node voltage first, then as an element branch current (`I(name)`).
    Auto,
    /// Node voltage.
    Node,
    /// Element branch current (resolved to `I(name)` variable).
    BranchCurrent,
}

/// Initial condition entry.
#[derive(Debug, Clone, PartialEq)]
pub struct InitialCondition {
    pub name: Arc<str>,
    pub value: Numeric,
    pub kind: IcTargetKind,
}

impl InitialCondition {
    #[must_use]
    pub fn node(name: impl Into<Arc<str>>, value: Numeric) -> Self {
        Self {
            name: name.into(),
            value,
            kind: IcTargetKind::Node,
        }
    }

    #[must_use]
    pub fn branch_current(name: impl Into<Arc<str>>, value: Numeric) -> Self {
        Self {
            name: name.into(),
            value,
            kind: IcTargetKind::BranchCurrent,
        }
    }

    #[must_use]
    pub fn auto(name: impl Into<Arc<str>>, value: Numeric) -> Self {
        Self {
            name: name.into(),
            value,
            kind: IcTargetKind::Auto,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Simulation {
    pub commands: Vec<SimulationCommand>,
    pub options: Vec<SimulationOption>,
    /// The element store - the SoA interchange format the frontends build
    /// as they parse and the Simulator consumes (slice 4: the only device
    /// representation; the `Vec<Element>` field is gone).
    pub store: Elements,
    pub variables: Vec<Variable>,
    pub subcircuits: Vec<SubCircuit>,
    pub models: HashMap<String, ModelParams>,
    /// Parameter sweep specifications (`.step`).
    pub steps: Vec<crate::sim::commands::StepSpec>,
    /// Initial conditions (`.ic` / top-level `ic {}`).
    pub initial_conditions: Vec<InitialCondition>,
}

impl Simulation {
    /// Assembles a simulation from the frontend's parsed data. The store
    /// arrives built: every frontend pushes its elements as it parses them
    /// (the producer side of the AoS -> SoA migration, goal plan:
    /// `docs/notes/aos-soa-goal-plan-2026-12-27.md`).
    pub const fn new(
        commands: Vec<SimulationCommand>,
        options: Vec<SimulationOption>,
        store: Elements,
        variables: Vec<Variable>,
        subcircuits: Vec<SubCircuit>,
        models: HashMap<String, ModelParams>,
    ) -> Self {
        Self {
            commands,
            options,
            store,
            variables,
            subcircuits,
            models,
            steps: Vec::new(),
            initial_conditions: Vec::new(),
        }
    }

    /// Attach step sweep specifications.
    #[must_use]
    pub fn with_steps(mut self, steps: Vec<crate::sim::commands::StepSpec>) -> Self {
        self.steps = steps;
        self
    }

    /// Attach initial conditions.
    #[must_use]
    pub fn with_initial_conditions(mut self, initial_conditions: Vec<InitialCondition>) -> Self {
        self.initial_conditions = initial_conditions;
        self
    }
}

/// The Frontend trait defines the interface between the choosen frontend
/// and the simulator.
pub trait Frontend {
    /// The provided circuit method must be implemented by the frontend and returns
    /// a circuit.
    /// This Simulation consists of a vector with `CircuitElements` and a vector of commands
    fn simulation(&self) -> Result<Simulation, FrontendError>;
}

/// A frontend decorated with CLI-level settings that are not part of the
/// input format.
///
/// Today this is the solver backend: the CLI selects it, but it belongs to the
/// simulation data, so the decorated frontend appends it as a
/// [`SimulationOption::Solver`] to every produced simulation.
struct ConfiguredFrontend {
    inner: Box<dyn Frontend>,
    solver: Solvers,
}

impl Frontend for ConfiguredFrontend {
    fn simulation(&self) -> Result<Simulation, FrontendError> {
        let mut simulation = self.inner.simulation()?;
        simulation
            .options
            .push(SimulationOption::Solver(self.solver));
        Ok(simulation)
    }
}

impl TryFrom<Box<dyn Frontend>> for Simulation {
    type Error = FrontendError;

    /// Runs the selected frontend and produces the raw simulation.
    ///
    /// # Errors
    ///
    /// Returns the frontend's parse or I/O error.
    fn try_from(frontend: Box<dyn Frontend>) -> Result<Self, Self::Error> {
        frontend.simulation()
    }
}

impl TryFrom<&Cli> for Box<dyn Frontend> {
    type Error = SpliceError;

    /// Selects the frontend requested on the command line.
    ///
    /// # Errors
    ///
    /// Fails when no path was given, the file cannot be read, or the selected
    /// frontend cannot be constructed.
    fn try_from(cli: &Cli) -> Result<Self, Self::Error> {
        let path = cli.path.as_ref().ok_or(NoPathGiven)?;

        log::info!("Read schematic");

        let frontend: Self = match cli.frontend {
            Frontends::Splice => Box::new(SpliceFrontend::new(path.clone())),
            Frontends::Spice => Box::new(SpiceFrontend::new(path.clone())),
            Frontends::Ngspice => Box::new(NgspiceFrontend::new(path.clone())),
            Frontends::Yaml => Box::new(SerdeFrontend::try_new_from_path(
                path.clone(),
                serde::SerdeFormat::Yaml,
            )?),
            Frontends::Json => Box::new(SerdeFrontend::try_new_from_path(
                path.clone(),
                serde::SerdeFormat::Json,
            )?),
            Frontends::Kicad => Box::new(KicadFrontend::new()),
            Frontends::Select => SelectFrontend::try_from_path(path.clone())?,
        };

        // The solver backend is CLI-level configuration but belongs to the
        // simulation data - carry it through the frontend.
        Ok(Box::new(ConfiguredFrontend {
            inner: frontend,
            solver: cli.solver,
        }))
    }
}

/// Looks up or creates a variable in a variable pool.
///
/// Delegates to [`crate::models::variable_utils::VariableBuilder`], the single
/// implementation of the lookup/create logic.
///
/// # Arguments
///
/// * `inp` - The name of the variable to look up or create, as a string slice.
/// * `unit` - The unit of the variable (type `Unit`).
/// * `variables` - A mutable reference to the vector storing all variables.
/// * `var_map` - A mutable reference to the `HashMap` mapping variable names to their indices in `variables`.
///
/// # Returns
///
/// * `Some(Variable)` - If `inp` is not "0" (The Reference-Node), returns the found or newly created variable.
/// * `None` - If `inp` is "0" (The Reference-Node), returns `None` because the Variable isnt needed.
pub fn get_variable(
    inp: &str,
    unit: Unit,
    variables: &mut Vec<Variable>,
    var_map: &mut HashMap<Arc<str>, usize>,
) -> Option<Variable> {
    // SPICE ground alias: `gnd` in any case is node 0 (ngspice compatible).
    // KiCad keeps its own net names, so the alias lives here and not in
    // the shared variable builder.
    let node = if inp.eq_ignore_ascii_case("gnd") {
        "0"
    } else {
        inp
    };
    VariableBuilder::with_index(variables.len()).get_or_create(node, unit, var_map, variables)
}

/// Like `get_variable` but errors on electrical/thermal domain mismatch.
pub fn get_variable_checked(
    inp: &str,
    unit: Unit,
    variables: &mut Vec<Variable>,
    var_map: &mut HashMap<Arc<str>, usize>,
) -> Result<Option<Variable>, FrontendError> {
    let node = if inp.eq_ignore_ascii_case("gnd") {
        "0"
    } else {
        inp
    };
    if node == "0" {
        return Ok(None);
    }
    if let Some(&idx) = var_map.get(node) {
        let existing = variables[idx].unit();
        let conflict = matches!(
            (existing, unit),
            (Unit::Volt, Unit::Kelvin) | (Unit::Kelvin, Unit::Volt)
        );
        if conflict {
            return Err(FrontendError::ParseError(format!(
                "node '{node}' used as both electrical and thermal domain"
            )));
        }
        return Ok(Some(variables[idx].clone()));
    }
    Ok(VariableBuilder::with_index(variables.len()).get_or_create(node, unit, var_map, variables))
}

/// Public function to create a Simulation from SPICE code for benchmarking
/// This provides access to the SpiceParser for external benchmarks
/// Parses directly from string without creating temporary files
#[cfg(any(test, feature = "bench-internals"))]
#[doc(hidden)]
pub fn create_simulation_from_spice(spice_code: &str) -> Result<Simulation, FrontendError> {
    use crate::frontends::spice::SpiceFrontend;
    SpiceFrontend::parse_spice_code(spice_code)
}

#[cfg(test)]
mod tests;
