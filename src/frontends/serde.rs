//! Serde Frontend - Parse serialized circuit descriptions (YAML/JSON)
//!
//! # Transformation Pipeline
//!
//! ```text
//! File → Deserialize → SerdeCircuit → Simulation
//! ```
//!
//! This frontend is simple because the data is already structured.
//! The heavy lifting is done by serde deserialization.
//!
//! # Example
//!
//! Load circuit from YAML or JSON file:
//!
//! ```ignore
//! # use splice::frontends::serde::{SerdeFrontend, SerdeFormat};
//! let frontend = SerdeFrontend::try_new_from_path("circuit.yaml", SerdeFormat::Yaml)?;
//! let simulation = frontend.simulation()?;
//! ```

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::sync::Arc;

use super::{Element, Frontend, FrontendError, Simulation};

use crate::models::CoupledInductorsBundle;
use crate::models::Elements;
use crate::models::SerdeCoupledInductors;
use crate::models::Variable;
use crate::models::bjt::serde::{SerdeBjt0, SerdeBjt1};
use crate::models::capacitor::serde::SerdeCapacitor;
use crate::models::controlled_sources::serde::{SerdeCCCS, SerdeCCVS, SerdeVCCS, SerdeVCVS};
use crate::models::diode::serde::SerdeDiode;
use crate::models::gain::serde::SerdeGain;
use crate::models::inductor::serde::SerdeInductor;
use crate::models::integrator::serde::SerdeIntegrator;
use crate::models::isource::serde::SerdeISource;
use crate::models::isource_pulse::serde::SerdeISourcePulse;
use crate::models::isource_sine::serde::SerdeISourceSin;
use crate::models::isource_step::serde::SerdeISourceStep;
use crate::models::mosfet::serde::SerdeMos0;
use crate::models::resistor::serde::SerdeResistor;
use crate::models::summer::serde::SerdeSummer;
use crate::models::vsource::serde::SerdeVSource;
use crate::models::vsource_pulse::serde::SerdeVSourcePulse;
use crate::models::vsource_sine::serde::SerdeVSourceSin;
use crate::models::vsource_step::serde::SerdeVSourceStep;
use crate::sim::commands::ACMode;
use crate::sim::commands::{AcSweep, SimulationCommand};
use crate::sim::options::{IntegrationMethodEnum, SimulationOption};
use crate::spot::*;
use serde::{Deserialize, Serialize};

/// Represents the types of electrical elements that can be defined in a circuit.
/// Each variant corresponds to a specific circuit element (e.g., resistor, capacitor).
#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "type")]
pub enum SerdeElement {
    #[serde(rename = "resistor")]
    Resistor(SerdeResistor),
    #[serde(rename = "inductor")]
    Inductor(SerdeInductor),
    #[serde(rename = "coupled_inductors")]
    CoupledInductors(SerdeCoupledInductors),
    #[serde(rename = "capacitor")]
    Capacitor(SerdeCapacitor),
    #[serde(rename = "vsource")]
    VSource(SerdeVSource),
    #[serde(rename = "vsource_sine")]
    VSourceSin(SerdeVSourceSin),
    #[serde(rename = "vsource_step")]
    VSourceStep(SerdeVSourceStep),
    #[serde(rename = "vsource_pulse")]
    VSourcePulse(SerdeVSourcePulse),
    #[serde(rename = "isource")]
    ISource(SerdeISource),
    #[serde(rename = "isource_sine")]
    ISourceSin(SerdeISourceSin),
    #[serde(rename = "isource_step")]
    ISourceStep(SerdeISourceStep),
    #[serde(rename = "isource_pulse")]
    ISourcePulse(SerdeISourcePulse),
    #[serde(rename = "diode")]
    Diode(SerdeDiode),
    #[serde(rename = "mosfet")]
    Mosfet(SerdeMos0),
    #[serde(rename = "bjt0")]
    Bjt0(SerdeBjt0),
    #[serde(rename = "bjt1")]
    Bjt1(SerdeBjt1),
    #[serde(rename = "gain")]
    Gain(SerdeGain),
    #[serde(rename = "integrator")]
    Integrator(SerdeIntegrator),
    #[serde(rename = "summer")]
    Summer(SerdeSummer),
    #[serde(rename = "vcvs")]
    VCVS(SerdeVCVS),
    #[serde(rename = "vccs")]
    VCCS(SerdeVCCS),
    #[serde(rename = "cccs")]
    CCCS(SerdeCCCS),
    #[serde(rename = "ccvs")]
    CCVS(SerdeCCVS),
}

/// Represents the types of simulations that can be performed on a circuit.
/// Each variant corresponds to a specific simulation type (e.g., OP, DC, AC, transient).
#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename = "simulations")]
pub enum SerdeSimulation {
    #[serde(rename = "op")]
    OP,
    #[serde(rename = "dc")]
    DC(SerdeDC),
    #[serde(rename = "ac")]
    AC(SerdeAC),
    #[serde(rename = "tran")]
    Tran(SerdeTran),
}

/// Configuration for a DC sweep simulation.
/// Specifies the source, start voltage, stop voltage, and step size.
#[derive(Debug, Deserialize, Serialize)]
pub struct SerdeDC {
    source: String,
    vstart: Numeric,
    vstop: Numeric,
    vstep: Numeric,
}

impl SerdeDC {
    pub fn source(&self) -> &str {
        &self.source
    }

    pub const fn vstart(&self) -> Numeric {
        self.vstart
    }

    pub const fn vstop(&self) -> Numeric {
        self.vstop
    }

    pub const fn vstep(&self) -> Numeric {
        self.vstep
    }

    pub const fn new(source: String, vstart: Numeric, vstop: Numeric, vstep: Numeric) -> Self {
        Self {
            source,
            vstart,
            vstop,
            vstep,
        }
    }
}

/// Configuration for an AC analysis simulation.
/// Specifies the start frequency, stop frequency, and number of steps.
#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename = "simulations")]
pub struct SerdeAC {
    fstart: Numeric,
    fstop: Numeric,
    fstep: usize,
}

impl SerdeAC {
    pub const fn fstart(&self) -> Numeric {
        self.fstart
    }

    pub const fn fstop(&self) -> Numeric {
        self.fstop
    }

    pub const fn fstep(&self) -> usize {
        self.fstep
    }
}

/// Configuration for an AC analysis simulation.
/// Specifies the start frequency, stop frequency, and number of steps.
#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename = "simulations")]
pub struct SerdeTran {
    tstep: Numeric,
    tend: Numeric,
}

impl SerdeTran {
    pub const fn tstep(&self) -> Numeric {
        self.tstep
    }

    pub const fn tend(&self) -> Numeric {
        self.tend
    }
}

/// Represents simulation output options.
/// Simulation option for serialized circuit formats (YAML/JSON).
/// Supports output variables, integration method, GMIN, and RSHUNT.
#[derive(Default, Debug, Deserialize, Serialize)]
#[serde(rename = "option")]
pub struct SerdeOption {
    /// The output variable or node to save.
    pub out: Option<String>,
    /// Integration method: "be"/"backward_euler", "trapezoidal"/"traps", or "gear"/"bdf"
    pub integration: Option<String>,
    /// Minimum conductance to ground (default: 1e-12 S)
    pub gmin: Option<Numeric>,
    /// Shunt resistance to ground (default: 1e9 Ω)
    pub rshunt: Option<Numeric>,
    /// Circuit temperature in degrees Celsius (default: 27 C)
    pub temp: Option<Numeric>,
    /// Derive simulation settings from the circuit structure.
    pub autotune: Option<bool>,
}

/// Represents a circuit defined in a serialization format (e.g., YAML or JSON).
/// Contains a list of elements, simulations, and options.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename = "circuit")]
pub struct SerdeCircuit {
    pub elements: Vec<SerdeElement>,
    pub simulations: Vec<SerdeSimulation>,
    #[serde(default)]
    pub options: Vec<SerdeOption>,
}

/// Frontend for parsing and processing circuit definitions from serialized formats (YAML/JSON).
/// Converts serialized circuit data into internal representations for simulation.
pub struct SerdeFrontend {
    commands: Vec<SimulationCommand>,
    options: Vec<SimulationOption>,
    /// The element store built while processing the wire elements.
    store: Elements,
    variables: Vec<Variable>,
}

/// Specifies the serialization format for the circuit definition.
pub enum SerdeFormat {
    /// YAML format.
    Yaml,
    /// JSON format.
    Json,
}

impl SerdeFrontend {
    /// Attempts to create a new `SerdeFrontend` by reading a circuit definition from a file.
    ///
    /// # Arguments
    ///
    /// * `path` - The path to the file containing the circuit definition.
    /// * `format` - The format of the file (YAML or JSON).
    ///
    /// # Returns
    ///
    /// * `Result<Self, FrontendError>` - A new `SerdeFrontend` instance if successful, or an error.
    pub fn try_new_from_path(path: String, format: SerdeFormat) -> Result<Self, FrontendError> {
        let mut circuit_string = String::new();
        match File::open(path) {
            Ok(mut file) => file.read_to_string(&mut circuit_string)?,
            Err(err) => return Err(FrontendError::FileReadError(format!("{err}"))),
        };

        Self::try_new_from_string(circuit_string, format)
    }

    /// Attempts to create a new `SerdeFrontend` by parsing a circuit definition from a string.
    ///
    /// # Arguments
    ///
    /// * `circuit_string` - The string containing the circuit definition.
    /// * `format` - The format of the string (YAML or JSON).
    ///
    /// # Returns
    ///
    /// * `Result<Self, FrontendError>` - A new `SerdeFrontend` instance if successful, or an error.
    pub(crate) fn try_new_from_string(
        circuit_string: String,
        format: SerdeFormat,
    ) -> Result<Self, FrontendError> {
        let circuit: SerdeCircuit = match format {
            SerdeFormat::Yaml => serde_yml::from_str(&circuit_string)?,
            SerdeFormat::Json => serde_json::from_str(&circuit_string)?,
        };

        let mut variables: Vec<Variable> = Vec::new();
        let mut var_map: HashMap<Arc<str>, usize> = HashMap::new();

        // The frontend builds the store as it processes (slice 4: no
        // intermediate `Vec<Element>`).
        let mut store = Elements::default();
        circuit.elements.iter().for_each(|element| {
            let processed = element.process(&mut variables, &mut var_map);
            store.push_element(&processed);
        });

        let commands = circuit.simulations.into_iter().map(Into::into).collect();
        let options = circuit
            .options
            .into_iter()
            .map(SimulationOption::try_from)
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Self {
            commands,
            options,
            store,
            variables,
        })
    }
}

impl From<SerdeSimulation> for SimulationCommand {
    fn from(simulation: SerdeSimulation) -> Self {
        match simulation {
            SerdeSimulation::OP => Self::Op,
            SerdeSimulation::DC(serdedc) => Self::Dc(
                Arc::from(serdedc.source),
                serdedc.vstart,
                serdedc.vstop,
                serdedc.vstep,
                None,
            ),
            SerdeSimulation::AC(serdeac) => Self::Ac(AcSweep::new(
                serdeac.fstart,
                serdeac.fstop,
                serdeac.fstep,
                ACMode::Dec,
            )),
            SerdeSimulation::Tran(serdetran) => Self::Tran(serdetran.tstep, serdetran.tend, false),
        }
    }
}

impl TryFrom<SerdeOption> for SimulationOption {
    type Error = FrontendError;

    /// Converts a serialized option into a simulation option.
    ///
    /// # Errors
    ///
    /// Returns [`FrontendError::ParseError`] if the integration method name is
    /// unknown (e.g. the removed `forward_euler`).
    fn try_from(option: SerdeOption) -> Result<Self, Self::Error> {
        // Check for GMIN first
        if let Some(gmin) = option.gmin {
            return Ok(Self::GMin(gmin));
        }

        // Check for RSHUNT
        if let Some(rshunt) = option.rshunt {
            return Ok(Self::RShunt(rshunt));
        }

        // Check for temperature
        if let Some(temp) = option.temp {
            return Ok(Self::Temp(temp));
        }

        // Check for autotune
        if let Some(autotune) = option.autotune {
            return Ok(Self::AutoTune(autotune));
        }

        // Check for integration method
        if let Some(method) = option.integration {
            return Ok(Self::IntegrationMethod(parse_integration_method(&method)?));
        }

        // Default to OUT (backward compatibility)
        let out_name = option.out.unwrap_or_default();
        Ok(Self::Out(vec![Arc::from(out_name.as_str())]))
    }
}

/// Parses an integration method name from a serialized option.
///
/// # Errors
///
/// Returns [`FrontendError::ParseError`] for unknown method names.
fn parse_integration_method(method: &str) -> Result<IntegrationMethodEnum, FrontendError> {
    match method {
        "be" | "backward_euler" => Ok(IntegrationMethodEnum::BackwardEuler),
        "trapezoidal" | "traps" => Ok(IntegrationMethodEnum::Trapezoidal),
        "gear" | "bdf" => Ok(IntegrationMethodEnum::GearBdf { order: 2 }),
        _ => Err(FrontendError::ParseError(format!(
            "Unknown integration method '{method}'. Valid methods: be, backward_euler, trapezoidal, traps, gear, bdf"
        ))),
    }
}

impl Frontend for SerdeFrontend {
    /// Transform deserialized circuit into Simulation
    ///
    /// # Transformation
    ///
    /// `SerdeCircuit → Simulation`
    ///
    /// This is a simple pass-through since the data is already structured.
    fn simulation(&self) -> Result<Simulation, FrontendError> {
        Ok(Simulation::new(
            self.commands.clone(),
            self.options.clone(),
            self.store.clone(),
            self.variables.clone(),
            vec![],
            HashMap::new(),
        ))
    }
}

/// Trait for processing serialized circuit elements into internal representations.
pub trait ProcessSerdeElement {
    /// Processes the element, updating the provided vectors and hashmap.
    ///
    /// # Arguments
    ///
    /// * `variables` - A mutable reference to the vector of variables.
    /// * `var_map` - A mutable reference to the hashmap mapping variable names to indices.
    ///
    /// # Returns
    ///
    /// The created `Element`.
    fn process(
        &self,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
    ) -> Element;
}

impl ProcessSerdeElement for SerdeElement {
    fn process(
        &self,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
    ) -> Element {
        match self {
            Self::Resistor(ele) => ele.process(variables, var_map),
            Self::Inductor(ele) => ele.process(variables, var_map),
            Self::CoupledInductors(ele) => ele.process(variables, var_map),
            Self::Capacitor(ele) => ele.process(variables, var_map),
            Self::VSource(ele) => ele.process(variables, var_map),
            Self::VSourceSin(ele) => ele.process(variables, var_map),
            Self::VSourceStep(ele) => ele.process(variables, var_map),
            Self::VSourcePulse(ele) => ele.process(variables, var_map),
            Self::ISource(ele) => ele.process(variables, var_map),
            Self::ISourceSin(ele) => ele.process(variables, var_map),
            Self::ISourceStep(ele) => ele.process(variables, var_map),
            Self::ISourcePulse(ele) => ele.process(variables, var_map),
            Self::Diode(ele) => ele.process(variables, var_map),
            Self::Bjt0(ele) => ele.process(variables, var_map),
            Self::Bjt1(ele) => ele.process(variables, var_map),
            Self::Mosfet(ele) => ele.process(variables, var_map),
            Self::Gain(ele) => ele.process(variables, var_map),
            Self::Integrator(ele) => ele.process(variables, var_map),
            Self::Summer(ele) => ele.process(variables, var_map),
            Self::VCVS(ele) => ele.process(variables, var_map),
            Self::VCCS(ele) => ele.process(variables, var_map),
            Self::CCCS(ele) => ele.process(variables, var_map),
            Self::CCVS(ele) => ele.process(variables, var_map),
        }
    }
}

impl ProcessSerdeElement for SerdeCoupledInductors {
    fn process(&self, _: &mut Vec<Variable>, _: &mut HashMap<Arc<str>, usize>) -> Element {
        let coupled_inductors = CoupledInductorsBundle::new(
            Arc::from(self.name.as_str()),
            Arc::from(self.inductor1.as_str()),
            Arc::from(self.inductor2.as_str()),
            self.coupling_factor,
        );
        Element::CoupledInductors(coupled_inductors)
    }
}

#[cfg(test)]
mod tests;
