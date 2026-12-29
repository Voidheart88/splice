//! Simulation options and their defaults.
//!
//! [`SimulationOptions`] is the typed form of the `.options` directive
//! (tolerances, iteration cap, temperature, integration method, gmin, ...):
//! frontends emit [`SimulationOption`] values, which are applied once.

use serde::Serialize;
use std::sync::Arc;

use crate::solver::Solvers;
use crate::spot::CELSIUS_OFFSET;
use crate::spot::DEFAULT_ABSTOL;
use crate::spot::DEFAULT_MAXITER;
use crate::spot::DEFAULT_RELTOL;
use crate::spot::Numeric;
use crate::spot::TEMP;

/// Simulation options that can be set via .options command
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub enum SimulationOption {
    Out(Vec<Arc<str>>),
    IntegrationMethod(IntegrationMethodEnum),
    /// Minimum conductance added between every node and ground (default: 1e-12 S)
    /// Prevents singular matrices in circuits with floating nodes
    GMin(Numeric),
    /// Shunt resistance from every node to ground (ngspice semantics; off
    /// by default). When set, a 1/RSHUNT conductance is added from every
    /// node to ground in every analysis
    RShunt(Numeric),
    /// Relative tolerance for Newton convergence
    RelTol(Numeric),
    /// Absolute tolerance for Newton convergence
    AbsTol(Numeric),
    /// Maximum number of Newton iterations
    MaxIter(usize),
    /// Circuit temperature in degrees Celsius (default: 27 C)
    Temp(Numeric),
    /// Derive simulation settings from the circuit structure.
    ///
    /// Consumed by the preparation stage ([`crate::sim::preparation`]), which
    /// strips it and prepends the suggested options.
    AutoTune(bool),
    /// Linear solver backend to use.
    ///
    /// Consumed by the simulation pipeline ([`crate::sim::pipeline`]) before
    /// the option list is folded into [`SimulationOptions`].
    Solver(Solvers),
}

impl SimulationOption {
    /// Interpret an autotune flag value.
    ///
    /// An absent value or anything but `0`/`false` enables autotune.
    pub fn autotune_from_flag(value: Option<&str>) -> Self {
        let enabled = value.is_none_or(|value| {
            let value = value.trim();
            !(value == "0" || value.eq_ignore_ascii_case("false"))
        });
        Self::AutoTune(enabled)
    }
}

/// Default values for simulation options
pub mod defaults {
    use crate::spot::Numeric;

    /// Default minimum conductance (1e-12 S)
    pub const GMIN: Numeric = 1e-12;

    /// Default shunt resistance (0 = off, like ngspice). A set RSHUNT
    /// shunts every node; floating rows keep their GMIN guard
    pub const RSHUNT: Numeric = 0.0;
}

/// Typed simulation settings, parsed once from the [`SimulationOption`] list.
///
/// The option list is the wire format produced by the frontends; this struct is
/// the internal representation used by the simulator, so the hot path reads
/// plain fields instead of scanning the list for every use.
#[derive(Debug, Clone, PartialEq)]
pub struct SimulationOptions {
    /// Output variables to record (`.out`).
    pub out: Option<Vec<Arc<str>>>,
    /// Integration method for transient analysis.
    pub integration: IntegrationMethodEnum,
    /// Minimum conductance added between every node and ground.
    pub gmin: Numeric,
    /// Shunt resistance from every node to ground.
    pub rshunt: Numeric,
    /// Relative tolerance for Newton convergence.
    pub reltol: Numeric,
    /// Absolute tolerance for Newton convergence.
    pub abstol: Numeric,
    /// Maximum number of Newton iterations.
    pub maxiter: usize,
    /// Circuit temperature in kelvin (`.options temp` is given in celsius).
    pub temp: Numeric,
}

impl Default for SimulationOptions {
    fn default() -> Self {
        Self {
            out: None,
            integration: IntegrationMethodEnum::BackwardEuler,
            gmin: defaults::GMIN,
            rshunt: defaults::RSHUNT,
            reltol: DEFAULT_RELTOL,
            abstol: DEFAULT_ABSTOL,
            maxiter: DEFAULT_MAXITER,
            temp: TEMP,
        }
    }
}

impl SimulationOptions {
    /// Applies one option on top of the current settings.
    #[must_use]
    fn with(mut self, option: &SimulationOption) -> Self {
        match option {
            SimulationOption::Out(vars) => self.out = Some(vars.clone()),
            SimulationOption::IntegrationMethod(method) => self.integration = method.clone(),
            SimulationOption::GMin(value) => self.gmin = *value,
            SimulationOption::RShunt(value) => self.rshunt = *value,
            SimulationOption::RelTol(value) => self.reltol = *value,
            SimulationOption::AbsTol(value) => self.abstol = *value,
            SimulationOption::MaxIter(value) => self.maxiter = *value,
            SimulationOption::Temp(value) => self.temp = *value + CELSIUS_OFFSET,
            // Consumed by the preparation stage, which strips it before the
            // option list is folded - it never influences the typed settings.
            SimulationOption::AutoTune(_) => {}
            // Consumed by the simulation pipeline before the options are folded.
            SimulationOption::Solver(_) => {}
        }
        self
    }
}

impl From<&[SimulationOption]> for SimulationOptions {
    fn from(options: &[SimulationOption]) -> Self {
        options
            .iter()
            .fold(Self::default(), |settings, option| settings.with(option))
    }
}

impl From<Vec<SimulationOption>> for SimulationOptions {
    fn from(options: Vec<SimulationOption>) -> Self {
        Self::from(options.as_slice())
    }
}

/// Integration method enum - this wraps the trait objects
/// We use this to serialize/deserialize integration methods
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum IntegrationMethodEnum {
    #[serde(rename = "be")]
    BackwardEuler,
    #[serde(rename = "trapezoidal")]
    Trapezoidal,
    #[serde(rename = "gear")]
    GearBdf { order: usize },
}

impl IntegrationMethodEnum {
    /// Get the name of the integration method
    pub const fn name(&self) -> &'static str {
        match self {
            Self::BackwardEuler => "Backward Euler",
            Self::Trapezoidal => "Trapezoidal",
            Self::GearBdf { order } => match order {
                1 => "BDF1",
                2 => "BDF2",
                3 => "BDF3",
                4 => "BDF4",
                5 => "BDF5",
                6 => "BDF6",
                _ => "BDF",
            },
        }
    }
}

#[derive(Serialize)]
struct OutWrapper<'a> {
    r#type: &'static str,
    variables: Vec<&'a str>,
}

#[derive(Serialize)]
struct IntegrationMethodWrapper<'a> {
    r#type: &'static str,
    method: &'a IntegrationMethodEnum,
}

#[derive(Serialize)]
struct NumericOptionWrapper {
    r#type: &'static str,
    value: Numeric,
}

#[derive(Serialize)]
struct MaxIterWrapper {
    r#type: &'static str,
    value: usize,
}

#[derive(Serialize)]
struct BoolOptionWrapper {
    r#type: &'static str,
    value: bool,
}

#[derive(Serialize)]
struct SolverOptionWrapper {
    r#type: &'static str,
    value: &'static str,
}

impl Serialize for SimulationOption {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            Self::Out(vars) => OutWrapper {
                r#type: "out",
                variables: vars.iter().map(|v| v.as_ref()).collect(),
            }
            .serialize(serializer),
            Self::IntegrationMethod(method) => IntegrationMethodWrapper {
                r#type: "integration",
                method,
            }
            .serialize(serializer),
            Self::GMin(value) => NumericOptionWrapper {
                r#type: "gmin",
                value: *value,
            }
            .serialize(serializer),
            Self::RShunt(value) => NumericOptionWrapper {
                r#type: "rshunt",
                value: *value,
            }
            .serialize(serializer),
            Self::RelTol(value) => NumericOptionWrapper {
                r#type: "reltol",
                value: *value,
            }
            .serialize(serializer),
            Self::AbsTol(value) => NumericOptionWrapper {
                r#type: "abstol",
                value: *value,
            }
            .serialize(serializer),
            Self::MaxIter(value) => MaxIterWrapper {
                r#type: "maxiter",
                value: *value,
            }
            .serialize(serializer),
            Self::Temp(value) => NumericOptionWrapper {
                r#type: "temp",
                value: *value,
            }
            .serialize(serializer),
            Self::AutoTune(value) => BoolOptionWrapper {
                r#type: "autotune",
                value: *value,
            }
            .serialize(serializer),
            Self::Solver(solver) => SolverOptionWrapper {
                r#type: "solver",
                value: solver.name(),
            }
            .serialize(serializer),
        }
    }
}
