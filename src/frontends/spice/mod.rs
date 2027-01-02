//! SPICE Frontend - Parse SPICE netlists into Simulation
//!
//! # Transformation Pipeline
//!
//! ```text
//! File → String → Tokens → Elements + Commands + Options → Simulation
//! ```
//!
//! # Example
//!
//! Create SPICE frontend and parse netlist:
//!
//! ```ignore
//! # use splice::frontends::spice::SpiceFrontend;
//! let frontend = SpiceFrontend::new("circuit.cir".to_string());
//! let simulation = frontend.simulation()?;
//! ```

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

mod ic;

pub(super) use log::trace;
use pest::{Parser, iterators::Pair};
use pest_derive::Parser;

use super::{
    Bjt1Bundle, CCCSBundle, CCVSBundle, CapacitorBundle, CoupledInductorsBundle, CswBundle,
    DiodeBundle, Element, GainBundle, ISourceBundle, ISourcePulseBundle, ISourceSinBundle,
    ISourceStepBundle, InductorBundle, Jfet0Bundle, Mos0Bundle, ResistorBundle, SwBundle, Unit,
    VCCSBundle, VCVSBundle, Variable, get_variable,
};
use super::{Frontend, FrontendError, Simulation, validate_unique_elements};
use crate::models::Elements;
use crate::models::VSourceBundle;
use crate::models::spice_utils::parse_spice_value;
use crate::models::vsource_pulse::VSourcePulseBundle;
use crate::models::vsource_sine::VSourceSinBundle;
use crate::models::vsource_step::VSourceStepBundle;
use crate::sim::commands::{ACMode, AcSweep, NoiseSpec, SimulationCommand};
use crate::sim::options::SimulationOption;
use crate::spot::Numeric;

#[derive(Parser, Debug)]
#[grammar = "frontends/pest/spice.pest"]
pub struct SpiceParser;

/// An element within a subcircuit.
#[derive(Debug, Clone)]
pub struct SubCircuitElement {
    pub elem_type: Arc<str>,
    pub name: Arc<str>,
    /// First node of the element, as written in the subcircuit body: an
    /// external pin name or an internal node.
    pub node_pos: Arc<str>,
    /// Second node of the element, as written in the subcircuit body.
    pub node_neg: Arc<str>,
    pub value: Arc<str>,
    /// Trailing tokens of the element line (currently parsed but unused).
    pub params: Vec<Arc<str>>,
}

/// A subcircuit definition.
#[derive(Debug, Clone)]
pub struct SubCircuit {
    pub name: String,
    /// External pin names, in declaration order.
    pub nodes: Vec<Arc<str>>,
    pub elements: Vec<SubCircuitElement>,
}

/// Device family of a `.model` directive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelType {
    Diode,
    Npn,
    Pnp,
    Nmos,
    Pmos,
    Nfet,
    Pfet,
    Sw,
    Csw,
}

impl ModelType {
    /// Parse the SPICE model type keyword (case-insensitive).
    pub fn from_spice(token: &str) -> Option<Self> {
        match token.to_ascii_uppercase().as_str() {
            "D" => Some(Self::Diode),
            "NPN" => Some(Self::Npn),
            "PNP" => Some(Self::Pnp),
            "NMOS" => Some(Self::Nmos),
            "PMOS" => Some(Self::Pmos),
            "NJF" => Some(Self::Nfet),
            "PJF" => Some(Self::Pfet),
            "SW" => Some(Self::Sw),
            "CSW" => Some(Self::Csw),
            _ => None,
        }
    }
}

mod model_params;
pub use model_params::*;

/// Accumulated state while walking a SPICE netlist.
#[derive(Default)]
struct SpiceState {
    commands: Vec<SimulationCommand>,
    options: Vec<SimulationOption>,
    /// The element store the parser builds as it goes (slice 4: the parse
    /// no longer accumulates a `Vec<Element>`).
    store: Elements,
    variables: Vec<Variable>,
    var_map: HashMap<Arc<str>, usize>,
    subcircuits: Vec<SubCircuit>,
    /// X instance lines, instantiated after the whole deck is read so a
    /// subcircuit may be defined after its first use.
    pending_x: Vec<String>,
    models: HashMap<String, ModelParams>,
    steps: Vec<crate::sim::commands::StepSpec>,
    initial_conditions: Vec<crate::frontends::InitialCondition>,
}

/// Element type prefixes supported inside `.subckt` blocks.
const SUBCKT_ELEMENT_TYPES: [&str; 13] = [
    "R", "C", "L", "D", "Q", "M", "V", "I", "E", "F", "G", "H", "K",
];

impl SpiceState {
    fn into_simulation(self) -> Simulation {
        Simulation::new(
            self.commands,
            self.options,
            self.store,
            self.variables,
            self.subcircuits,
            self.models,
        )
        .with_steps(self.steps)
        .with_initial_conditions(self.initial_conditions)
    }
}

#[derive(Debug)]
pub struct SpiceFrontend {
    pth: String,
}

fn parse_step_list_value(text: &str) -> Result<f64, FrontendError> {
    parse_spice_value(text)
        .ok_or_else(|| FrontendError::ParseError("Invalid .step list value".into()))
}

fn parse_required_step_value(
    vals: &[String],
    idx: usize,
    what: &str,
) -> Result<f64, FrontendError> {
    let text = vals
        .get(idx)
        .ok_or_else(|| FrontendError::ParseError(format!("Missing .step {what}")))?;
    parse_spice_value(text)
        .ok_or_else(|| FrontendError::ParseError(format!("Invalid .step {what}")))
}

fn sweep_values_inclusive(start: f64, stop: f64, step: f64) -> Result<Vec<f64>, FrontendError> {
    if step == 0.0 {
        return Err(FrontendError::ParseError(
            "Invalid .step increment: step must not be zero".into(),
        ));
    }
    let span = stop - start;
    if span == 0.0 {
        return Ok(vec![start]);
    }
    let same_dir = (span > 0.0 && step > 0.0) || (span < 0.0 && step < 0.0);
    if !same_dir {
        return Err(FrontendError::ParseError(
            ".step range produced no values (check start/stop/step direction)".into(),
        ));
    }
    let count = (span / step).floor() as usize;
    let out = (0..=count)
        .map(|i| (i as f64).mul_add(step, start))
        .collect();
    Ok(out)
}

impl SpiceFrontend {
    /// Create a Simulation directly from SPICE code string for benchmarking
    /// This avoids the overhead of creating temporary files
    #[cfg(any(test, feature = "bench-internals"))]
    pub fn parse_spice_code(spice_code: &str) -> Result<Simulation, FrontendError> {
        Self::parse_spice_code_at(spice_code, "")
    }

    /// Parse SPICE code, resolving relative `.include` paths against `pth`.
    pub(crate) fn parse_spice_code_at(
        spice_code: &str,
        pth: &str,
    ) -> Result<Simulation, FrontendError> {
        let deck = Self::join_continuations(spice_code)?;
        let (deck, initial_conditions) = Self::extract_ic_directives(&deck)?;
        let parse_result = SpiceParser::parse(Rule::SPICE, &deck)?
            .next()
            .ok_or_else(|| FrontendError::ParseError("unexpected file end".into()))?;

        let frontend = Self {
            pth: pth.to_string(),
        };
        let mut state = SpiceState {
            initial_conditions,
            ..SpiceState::default()
        };
        parse_result
            .into_inner()
            .filter(|pair| pair.as_rule() == Rule::DIRECTIVE)
            .try_for_each(|pair| frontend.process_directive(pair, &mut state))?;

        frontend.instantiate_pending_x(&mut state)?;

        // Ensure all element names are unique
        validate_unique_elements(&state.store)?;

        Ok(state.into_simulation())
    }
}

impl Frontend for SpiceFrontend {
    /// Transform SPICE netlist file into Simulation
    ///
    /// # Transformation Pipeline
    ///
    /// ```text
    /// File → String → Tokens → Elements + Commands + Options + Models → Simulation
    /// ```
    fn simulation(&self) -> Result<Simulation, FrontendError> {
        // Stage 1: Read file
        let mut circuit_string = String::new();
        File::open(&self.pth)?.read_to_string(&mut circuit_string)?;

        // Stage 2-5: Parse, process, validate and assemble
        trace!("Parse Schematic!");
        Self::parse_spice_code_at(&circuit_string, &self.pth)
    }
}

type SpiceIcList = Vec<crate::frontends::InitialCondition>;

impl SpiceFrontend {
    pub const fn new(pth: String) -> Self {
        Self { pth }
    }
}

include!("directives.rs");

impl SpiceFrontend {}

include!("model_parse.rs");

impl SpiceFrontend {}

include!("elements.rs");

impl From<pest::error::Error<Rule>> for FrontendError {
    fn from(value: pest::error::Error<Rule>) -> Self {
        Self::ParseError(format!("{value}"))
    }
}

/// Parse one `.ac` frequency value from its string form.
fn parse_ac_value(value_str: &str, label: &str) -> Result<Numeric, FrontendError> {
    parse_spice_value(value_str)
        .ok_or_else(|| FrontendError::ParseError(format!("Invalid {label} value: {value_str}")))
}

/// Join one physical line into the statement list: `+` lines continue the
/// previous statement, comment continuations are dropped, everything else
/// starts a new line.
fn join_continuation_line(
    line: &str,
    joined: &mut Vec<String>,
    last_was_comment: &mut bool,
) -> Result<(), FrontendError> {
    let trimmed = line.trim_start();
    if let Some(rest) = trimmed.strip_prefix('+') {
        if *last_was_comment {
            trace!("continuation of a comment ignored: '{line}'");
            return Ok(());
        }
        if joined.is_empty() {
            return Err(FrontendError::ParseError(format!(
                "Continuation line without a previous statement: '{line}'"
            )));
        }
        let text = rest.trim();
        if !text.is_empty() {
            let previous = joined.last_mut().expect("checked non-empty");
            previous.push(' ');
            previous.push_str(text);
        }
        return Ok(());
    }
    if !trimmed.is_empty() {
        *last_was_comment = trimmed.starts_with('*');
    }
    joined.push(line.to_string());
    Ok(())
}

/// Parse an AC mode keyword pair (`lin` / `dec` / `oct`).
fn ac_mode(pair: pest::iterators::Pair<'_, Rule>) -> Result<ACMode, FrontendError> {
    pair.as_str()
        .try_into()
        .map_err(|_| FrontendError::ParseError("Invalid AC mode".into()))
}

/// Extract the node name from one `.out` target.
///
/// Supports the bare node form (`2`) and the voltage-function form
/// (`V(2)`).
fn out_target_node(target: &str) -> &str {
    target
        .strip_prefix(['V', 'v'])
        .and_then(|rest| rest.strip_prefix('('))
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or(target)
}

pub trait ProcessSpiceElement {
    fn process(
        element: Pair<Rule>,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
    ) -> Result<Element, FrontendError>;
}

/// Fetch the next token as a string, or report a parse error with `message`.
fn next_str<'a>(
    inner: &mut pest::iterators::Pairs<'a, Rule>,
    message: &str,
) -> Result<&'a str, FrontendError> {
    inner
        .next()
        .map(|pair| pair.as_str())
        .ok_or_else(|| FrontendError::ParseError(message.to_string()))
}

impl ProcessSpiceElement for CoupledInductorsBundle {
    fn process(
        element: Pair<Rule>,
        _: &mut Vec<Variable>,
        _: &mut HashMap<Arc<str>, usize>,
    ) -> Result<Element, FrontendError> {
        let mut inner = element.into_inner();

        let name = next_str(&mut inner, "Missing name in coupled inductor definition")?;
        let inductor1_name = next_str(
            &mut inner,
            "Missing first inductor name in coupled inductor definition",
        )?;
        let inductor2_name = next_str(
            &mut inner,
            "Missing second inductor name in coupled inductor definition",
        )?;
        let coupling_factor = next_str(
            &mut inner,
            "Missing coupling factor in coupled inductor definition",
        )?
        .parse::<Numeric>()?;

        // Create the coupled inductors bundle
        let coupled_inductors = Self::new(
            Arc::from(name),
            Arc::from(inductor1_name),
            Arc::from(inductor2_name),
            coupling_factor,
        );

        Ok(Element::CoupledInductors(coupled_inductors))
    }
}

#[cfg(test)]
mod tests;
