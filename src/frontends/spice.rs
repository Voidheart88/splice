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

use log::trace;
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

/// Model parameters from a `.model` directive.
///
/// The parameters stay an untyped name→value bag at the parser boundary:
/// each device bundle's `resolve_model` picks the entries it understands
/// and ignores the rest. [`ModelType`] says which device family the
/// directive describes.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelParams {
    /// The device family named by the directive (`D`, `NPN`, `NMOS`, ...).
    pub model_type: ModelType,
    /// Every `name=value` parameter, keyed by its lowercase SPICE name
    /// (e.g. `"is"`, `"bf"`, `"cjo"`).
    pub params: HashMap<String, Numeric>,
}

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
        let parse_result = SpiceParser::parse(Rule::SPICE, &deck)?
            .next()
            .ok_or_else(|| FrontendError::ParseError("unexpected file end".into()))?;

        let frontend = Self {
            pth: pth.to_string(),
        };
        let mut state = SpiceState::default();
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

impl SpiceFrontend {
    pub const fn new(pth: String) -> Self {
        Self { pth }
    }

    fn process_directive(
        &self,
        directive: Pair<Rule>,
        state: &mut SpiceState,
    ) -> Result<(), FrontendError> {
        directive
            .into_inner()
            .try_for_each(|inner| match inner.as_rule() {
                Rule::ELEMENT => self.process_element(inner, state),
                Rule::COMMAND => self.process_command(inner, state),
                Rule::DIRECTIVE_NODE_UNITS => self.process_node_units(inner, state),
                Rule::SUBCKT_DEF => self.process_subckt_def(inner, state),
                _ => Ok(()),
            })
    }

    fn process_command(
        &self,
        command: Pair<Rule>,
        state: &mut SpiceState,
    ) -> Result<(), FrontendError> {
        let command = command
            .into_inner()
            .nth(0)
            .ok_or_else(|| FrontendError::ParseError("Missing command in directive".into()))?;

        match command.as_rule() {
            Rule::CMD_OP => self.process_op(&mut state.commands),
            Rule::CMD_DC => self.process_dc(command, &mut state.commands)?,
            Rule::CMD_AC => self.process_ac(command, &mut state.commands)?,
            Rule::CMD_NOISE => self.process_noise(command, &mut state.commands)?,
            Rule::CMD_TRAN => self.process_tran(command, &mut state.commands)?,
            Rule::CMD_INCLUDE => self.process_include(command, state)?,
            Rule::CMD_OUT => self.process_out(command, &mut state.options)?,
            Rule::CMD_OPTIONS => self.process_options(command, &mut state.options)?,
            Rule::CMD_TEMP => self.process_temp(command, &mut state.options)?,
            Rule::CMD_STEP => Self::process_step(command, &mut state.steps)?,
            Rule::CMD_MODEL => self.process_model(command, &mut state.models)?,
            _ => {}
        }
        Ok(())
    }

    fn process_include(
        &self,
        command: Pair<Rule>,
        state: &mut SpiceState,
    ) -> Result<(), FrontendError> {
        let current_path = Path::new(&self.pth)
            .parent()
            .ok_or_else(|| FrontendError::IoError("Invalid file path".into()))?;

        let path = command.as_str().split(" ").nth(1).ok_or_else(|| {
            FrontendError::ParseError(format!(
                "Missing path in .include directive: '{}'",
                command.as_str()
            ))
        })?;

        let full_path = current_path.join(path);
        let mut circuit_string = String::new();

        let mut file = File::open(&full_path).map_err(|e| {
            FrontendError::IoError(format!(
                "Failed to open included file '{}': {}",
                full_path.display(),
                e
            ))
        })?;

        file.read_to_string(&mut circuit_string).map_err(|e| {
            FrontendError::IoError(format!(
                "Failed to read included file '{}': {}",
                full_path.display(),
                e
            ))
        })?;

        trace!("Parse Schematic!");
        let path_str = full_path.display();
        let empty_error = || {
            FrontendError::ParseError(format!("Empty parse result for included file '{path_str}'"))
        };
        let joined = Self::join_continuations(&circuit_string)?;
        let parse_result = SpiceParser::parse(Rule::SPICE, &joined)
            .map_err(|e| {
                FrontendError::ParseError(format!("Parse error in included file '{path_str}': {e}"))
            })?
            .next()
            .ok_or_else(empty_error)?;

        parse_result
            .into_inner()
            .filter(|pair| pair.as_rule() == Rule::DIRECTIVE)
            .try_for_each(|pair| self.process_directive(pair, state))?;
        Ok(())
    }

    fn process_op(&self, commands: &mut Vec<SimulationCommand>) {
        commands.push(SimulationCommand::Op)
    }

    fn parse_second_dc_source(
        src: Pair<Rule>,
    ) -> Result<(Arc<str>, Numeric, Numeric, Numeric), FrontendError> {
        let mut src2 = src.into_inner();

        let source2 = src2
            .next()
            .ok_or_else(|| {
                FrontendError::ParseError("Missing second source in .dc command".into())
            })?
            .as_str();

        let vstart2 = src2
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing vstart2 in .dc command".into()))?
            .as_str()
            .parse::<Numeric>()
            .map_err(|_| FrontendError::ParseError("Invalid vstart2 value".into()))?;

        let vend2 = src2
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing vend2 in .dc command".into()))?
            .as_str()
            .parse::<Numeric>()
            .map_err(|_| FrontendError::ParseError("Invalid vend2 value".into()))?;

        let vstep2 = src2
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing vstep2 in .dc command".into()))?
            .as_str()
            .parse::<Numeric>()
            .map_err(|_| FrontendError::ParseError("Invalid vstep2 value".into()))?;

        Ok((Arc::from(source2), vstart2, vend2, vstep2))
    }

    fn process_dc(
        &self,
        command: Pair<Rule>,
        commands: &mut Vec<SimulationCommand>,
    ) -> Result<(), FrontendError> {
        let mut inner = command.into_inner();

        let source = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing source in .dc command".into()))?
            .as_str();

        let vstart = parse_spice_value(
            inner
                .next()
                .ok_or_else(|| FrontendError::ParseError("Missing vstart in .dc command".into()))?
                .as_str(),
        )
        .ok_or_else(|| FrontendError::ParseError("Invalid vstart value".into()))?;

        let vend = parse_spice_value(
            inner
                .next()
                .ok_or_else(|| FrontendError::ParseError("Missing vend in .dc command".into()))?
                .as_str(),
        )
        .ok_or_else(|| FrontendError::ParseError("Invalid vend value".into()))?;

        let vstep = parse_spice_value(
            inner
                .next()
                .ok_or_else(|| FrontendError::ParseError("Missing vstep in .dc command".into()))?
                .as_str(),
        )
        .ok_or_else(|| FrontendError::ParseError("Invalid vstep value".into()))?;

        let second_source = inner.next().map(Self::parse_second_dc_source).transpose()?;

        commands.push(SimulationCommand::Dc(
            Arc::from(source),
            vstart,
            vend,
            vstep,
            second_source,
        ));
        Ok(())
    }

    fn process_ac(
        &self,
        command: Pair<Rule>,
        commands: &mut Vec<SimulationCommand>,
    ) -> Result<(), FrontendError> {
        let mut values = command.into_inner();

        // Two accepted orders: standard ngspice `.ac <lin|dec|oct> <points>
        // <fstart> <fend>` and the legacy `.ac <fstart> <fend> <steps>
        // [option]`. The first token decides: a mode keyword means the
        // standard order, a number the legacy order.
        let first = values
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing .ac arguments".into()))?;
        let first_str = first.as_str();
        let standard = ACMode::try_from(first_str).is_ok();

        let (fstart, fend, step, mode) = if standard {
            let mode = ACMode::try_from(first_str)
                .map_err(|_| FrontendError::ParseError("Invalid AC mode".into()))?;
            Self::ac_std_values(&mut values, mode)?
        } else {
            let fstart = parse_ac_value(first_str, "fstart")?;
            Self::ac_legacy_values(&mut values, fstart)?
        };

        commands.push(SimulationCommand::Ac(AcSweep::new(
            fstart, fend, step, mode,
        )));
        Ok(())
    }

    /// Parse `<points> <fstart> <fend>` after a leading AC mode keyword.
    fn ac_std_values(
        values: &mut pest::iterators::Pairs<'_, Rule>,
        mode: ACMode,
    ) -> Result<(Numeric, Numeric, usize, ACMode), FrontendError> {
        let step = Self::ac_steps(values)?;
        let fstart = Self::ac_value(values)?;
        let fend = Self::ac_value(values)?;
        Ok((fstart, fend, step, mode))
    }

    /// Parse `<fend> <steps> [option]` after a leading fstart value.
    fn ac_legacy_values(
        values: &mut pest::iterators::Pairs<'_, Rule>,
        fstart: Numeric,
    ) -> Result<(Numeric, Numeric, usize, ACMode), FrontendError> {
        let fend = Self::ac_value(values)?;
        let step = Self::ac_steps(values)?;
        let mode = values.next().map(ac_mode).transpose()?.unwrap_or_default();
        Ok((fstart, fend, step, mode))
    }

    /// Parse one `.ac` frequency value from the pair stream.
    fn ac_value(values: &mut pest::iterators::Pairs<'_, Rule>) -> Result<Numeric, FrontendError> {
        let pair = values
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing frequency in .ac command".into()))?;
        parse_ac_value(pair.as_str(), "frequency")
    }

    /// Parse the `.ac` point count from the pair stream.
    fn ac_steps(values: &mut pest::iterators::Pairs<'_, Rule>) -> Result<usize, FrontendError> {
        values
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing step in .ac command".into()))?
            .as_str()
            .parse::<usize>()
            .map_err(|_| {
                FrontendError::ParseError("Invalid step value - must be an integer".into())
            })
    }

    fn process_noise(
        &self,
        command: Pair<Rule>,
        commands: &mut Vec<SimulationCommand>,
    ) -> Result<(), FrontendError> {
        let mut inner = command.into_inner();
        let out = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing .noise output".into()))?;
        let (output_node, output_ref) = Self::parse_noise_output(out)?;
        let src = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing .noise source".into()))?
            .as_str()
            .trim()
            .to_string();
        let mode = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing .noise sweep mode".into()))?;
        let mode = ACMode::try_from(mode.as_str())
            .map_err(|_| FrontendError::ParseError("Invalid .noise sweep mode".into()))?;
        let points = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing .noise point count".into()))?
            .as_str()
            .parse::<usize>()
            .map_err(|_| {
                FrontendError::ParseError("Invalid .noise point count - must be an integer".into())
            })?;
        let fstart = parse_ac_value(
            inner
                .next()
                .ok_or_else(|| FrontendError::ParseError("Missing .noise fstart".into()))?
                .as_str(),
            "fstart",
        )?;
        let fend = parse_ac_value(
            inner
                .next()
                .ok_or_else(|| FrontendError::ParseError("Missing .noise fstop".into()))?
                .as_str(),
            "fstop",
        )?;
        // Optional ptspersum is accepted for ngspice compatibility and ignored.
        let _ = inner.next();

        commands.push(SimulationCommand::Noise(NoiseSpec::new(
            Arc::from(output_node),
            output_ref.map(Arc::from),
            Arc::from(src),
            AcSweep::new(fstart, fend, points, mode),
        )));
        Ok(())
    }

    fn parse_noise_output(pair: Pair<Rule>) -> Result<(String, Option<String>), FrontendError> {
        let mut nodes = pair
            .into_inner()
            .filter(|p| p.as_rule() == Rule::CMD_NOISE_NODE)
            .map(|p| p.as_str().trim().to_string());
        let out = nodes
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing .noise output node".into()))?;
        let reference = nodes.next();
        Ok((out, reference))
    }

    fn process_tran(
        &self,
        command: Pair<Rule>,
        commands: &mut Vec<SimulationCommand>,
    ) -> Result<(), FrontendError> {
        let mut inner = command.into_inner();

        let tstep = parse_spice_value(
            inner
                .next()
                .ok_or_else(|| FrontendError::ParseError("Missing tstep in .tran command".into()))?
                .as_str(),
        )
        .ok_or_else(|| FrontendError::ParseError("Invalid tstep value".into()))?;

        let tstop = parse_spice_value(
            inner
                .next()
                .ok_or_else(|| FrontendError::ParseError("Missing tstop in .tran command".into()))?
                .as_str(),
        )
        .ok_or_else(|| FrontendError::ParseError("Invalid tstop value".into()))?;

        commands.push(SimulationCommand::Tran(tstep, tstop));
        Ok(())
    }

    fn process_out(
        &self,
        option: Pair<Rule>,
        options: &mut Vec<SimulationOption>,
    ) -> Result<(), FrontendError> {
        let nodes: Vec<Arc<str>> = option
            .into_inner()
            .map(|inner| Arc::from(out_target_node(inner.as_str())))
            .collect();

        if nodes.is_empty() {
            return Err(FrontendError::ParseError(
                "Empty .out directive - no nodes specified".into(),
            ));
        }

        options.push(SimulationOption::Out(nodes));
        Ok(())
    }

    fn process_temp(
        &self,
        command: Pair<Rule>,
        options: &mut Vec<SimulationOption>,
    ) -> Result<(), FrontendError> {
        let value = command
            .into_inner()
            .find(|pair| pair.as_rule() == Rule::VALUE)
            .ok_or_else(|| FrontendError::ParseError("Invalid .temp command format".to_string()))?
            .as_str()
            .parse::<Numeric>()
            .map_err(|e| FrontendError::ParseError(format!("Invalid .temp value: {e}")))?;
        options.push(SimulationOption::Temp(value));
        Ok(())
    }

    fn process_step(
        command: pest::iterators::Pair<'_, Rule>,
        steps: &mut Vec<crate::sim::commands::StepSpec>,
    ) -> Result<(), FrontendError> {
        let mut inner = command.into_inner();
        let name = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing .step target".into()))?
            .as_str()
            .trim()
            .to_string();
        let kind = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing .step range/list".into()))?;
        let values = match kind.as_rule() {
            Rule::CMD_STEP_LIST => kind
                .into_inner()
                .map(|v| parse_step_list_value(v.as_str()))
                .collect::<Result<Vec<_>, _>>()?,
            Rule::CMD_STEP_RANGE => {
                let vals: Vec<String> = kind.into_inner().map(|v| v.as_str().to_string()).collect();
                let start = parse_required_step_value(&vals, 0, "start")?;
                let stop = parse_required_step_value(&vals, 1, "stop")?;
                let step = parse_required_step_value(&vals, 2, "step")?;
                sweep_values_inclusive(start, stop, step)?
            }
            _ => return Err(FrontendError::ParseError("Invalid .step syntax".into())),
        };
        if values.is_empty() {
            return Err(FrontendError::ParseError(".step produced no values".into()));
        }
        let target = if name.eq_ignore_ascii_case("temp") {
            crate::sim::commands::StepTarget::Temp
        } else {
            crate::sim::commands::StepTarget::Source(Arc::from(name))
        };
        steps.push(crate::sim::commands::StepSpec::new(target, values));
        Ok(())
    }

    fn process_options(
        &self,
        command: Pair<Rule>,
        options: &mut Vec<SimulationOption>,
    ) -> Result<(), FrontendError> {
        // Parse .options gmin=<value> rshunt=<value> temp=<value>
        // CMD_OPTIONS wraps its assignments in the CMD_OPTIONS_PARAMS
        // container - one `key=value` string per CMD_OPTIONS_PARAM child.
        // Processing the container's whole text would apply only the first
        // key (process_option takes the first prefix match), silently
        // dropping the rest.
        Self::option_assignments(command)
            .into_iter()
            .try_for_each(|param| Self::process_option(param.as_str(), options))?;
        Ok(())
    }

    /// Flattens the parsed `.options` command into its individual
    /// `key=value` assignment pairs.
    fn option_assignments<'a>(command: Pair<'a, Rule>) -> Vec<Pair<'a, Rule>> {
        command
            .into_inner()
            .flat_map(|pair| match pair.as_rule() {
                Rule::CMD_OPTIONS_PARAMS => pair.into_inner().collect::<Vec<_>>(),
                Rule::CMD_OPTIONS_PARAM => vec![pair],
                _ => Vec::new(),
            })
            .collect()
    }

    /// Parse a single `.options` entry and push it when recognized.
    fn process_option(
        param_str: &str,
        options: &mut Vec<SimulationOption>,
    ) -> Result<(), FrontendError> {
        let gmin = Self::parse_option_value(param_str, "gmin", "GMIN", SimulationOption::GMin)?;
        let rshunt =
            Self::parse_option_value(param_str, "rshunt", "RSHUNT", SimulationOption::RShunt)?;
        let temp = Self::parse_option_value(param_str, "temp", "TEMP", SimulationOption::Temp)?;
        let autotune = param_str
            .trim()
            .strip_prefix("autotune")
            .map(|rest| SimulationOption::autotune_from_flag(rest.strip_prefix('=')));
        if let Some(option) = gmin.or(rshunt).or(temp).or(autotune) {
            options.push(option);
        }
        Ok(())
    }

    /// Parse a `<prefix>=<value>` option, returning `None` if it does not match.
    fn parse_option_value(
        param_str: &str,
        prefix: &str,
        label: &str,
        wrap: impl Fn(Numeric) -> SimulationOption,
    ) -> Result<Option<SimulationOption>, FrontendError> {
        if !param_str.starts_with(prefix) {
            return Ok(None);
        }
        let Some(eq_pos) = param_str.find('=') else {
            return Ok(None);
        };
        let value_str = param_str[eq_pos + 1..].trim();
        let value = parse_spice_value(value_str).ok_or_else(|| {
            FrontendError::ParseError(format!("Invalid {label} value: {value_str}"))
        })?;
        Ok(Some(wrap(value)))
    }

    /// Parse `.model <name> D (IS=<val> N=<val> BV=<val> IBV=<val> RS=<val> CJO=<val> VJ=<val> M=<val> TT=<val>)` directive.
    fn process_model(
        &self,
        command: Pair<Rule>,
        models: &mut HashMap<String, ModelParams>,
    ) -> Result<(), FrontendError> {
        let mut inner = command.into_inner();

        // Get model name
        let model_name = inner
            .next()
            .ok_or_else(|| {
                FrontendError::ParseError("Missing model name in .model directive".into())
            })?
            .as_str()
            .to_string();

        // Get model type (D, NPN, PNP, NMOS, PMOS, NJF, PJF, SW, CSW)
        let model_type_str = inner
            .next()
            .ok_or_else(|| {
                FrontendError::ParseError("Missing model type in .model directive".into())
            })?
            .as_str()
            .to_string();
        let model_type = ModelType::from_spice(&model_type_str).ok_or_else(|| {
            FrontendError::ParseError(format!("Unknown model type: {model_type_str}"))
        })?;

        // Parse parameters from remaining tokens
        let mut params = HashMap::new();

        inner.for_each(|param| {
            self.parse_spice_model_param(param, &mut params);
        });

        models.insert(model_name, ModelParams { model_type, params });
        Ok(())
    }

    fn process_node_units(
        &self,
        command: Pair<Rule>,
        state: &mut SpiceState,
    ) -> Result<(), FrontendError> {
        // Get the full text of the directive and parse it manually
        let directive_text = command.as_str();

        // Remove the ".node_units" keyword
        let assignments_text = directive_text
            .strip_prefix(".node_units")
            .or_else(|| directive_text.strip_prefix(".NODE_UNITS"))
            .or_else(|| directive_text.strip_prefix(".Node_Units"))
            .ok_or_else(|| FrontendError::ParseError("Invalid .node_units directive".into()))?
            .trim();

        if assignments_text.is_empty() {
            return Err(FrontendError::ParseError(
                "No assignments in .node_units directive".into(),
            ));
        }

        // Split by whitespace to get individual assignments (node=unit)
        assignments_text
            .split_whitespace()
            .try_for_each(|assignment| Self::apply_node_unit(state, assignment))?;

        Ok(())
    }

    /// Parse a single SPICE model parameter into the parameter bag.
    fn parse_spice_model_param(&self, param: Pair<Rule>, params: &mut HashMap<String, Numeric>) {
        let param_str = param.as_str();

        if let Some(eq_pos) = param_str.find('=') {
            let param_name = param_str[..eq_pos].trim().to_lowercase();
            // `CJ0` (digit zero) is the same parameter as `CJO`.
            let param_name = match param_name.as_str() {
                "cj0" => String::from("cjo"),
                _ => param_name,
            };
            let value_str = param_str[eq_pos + 1..].trim();
            if let Some(value) = parse_spice_value(value_str) {
                params.insert(param_name, value);
            }
        }
    }

    /// Apply a `node=unit` assignment from a `.node_units` directive.
    fn apply_node_unit(state: &mut SpiceState, assignment: &str) -> Result<(), FrontendError> {
        let parts: Vec<&str> = assignment.split('=').collect();
        if parts.len() != 2 {
            return Err(FrontendError::ParseError(format!(
                "Invalid assignment format '{assignment}'. Expected 'node=unit'"
            )));
        }

        let node_name = parts[0].trim();
        let unit = Self::parse_unit(parts[1].trim())?;

        // Check if node exists
        let node_arc = Arc::from(node_name);
        let node_idx = state.var_map.get(&node_arc).copied().ok_or_else(|| {
            FrontendError::ParseError(format!(
                "Node '{node_name}' in .node_units does not exist in the circuit"
            ))
        })?;

        // Update the variable's unit
        let old_var = &state.variables[node_idx];
        let new_var = old_var.with_unit(unit);
        state.variables[node_idx] = new_var;
        Ok(())
    }

    /// Map a `.node_units` unit suffix to a [`Unit`].
    fn parse_unit(unit_str: &str) -> Result<Unit, FrontendError> {
        match unit_str {
            "V" => Ok(Unit::Volt),
            "A" => Ok(Unit::Ampere),
            _ => Err(FrontendError::ParseError(format!(
                "Unknown unit '{unit_str}' in .node_units. Supported units: V, A"
            ))),
        }
    }

    fn process_subckt_def(
        &self,
        subckt_def: Pair<Rule>,
        state: &mut SpiceState,
    ) -> Result<(), FrontendError> {
        // Parse from the matched text so each element line stays intact
        // ("R1 1 2 1k") instead of relying on the grammar's token stream.
        let text = subckt_def.as_str();
        let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());

        let header = lines
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing subcircuit header".into()))?;
        let mut header_tokens = header.split_whitespace();
        header_tokens.next(); // skip the ".subckt" keyword
        let subckt_name = header_tokens
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing subcircuit name".into()))?
            .to_string();
        let nodes: Vec<Arc<str>> = header_tokens.map(Arc::from).collect();

        let elements: Vec<SubCircuitElement> = lines
            .filter(|line| {
                !line.starts_with('*') && !line.to_ascii_lowercase().starts_with(".ends")
            })
            .filter_map(Self::parse_subckt_element_line)
            .collect();

        state.subcircuits.push(SubCircuit {
            name: subckt_name,
            nodes,
            elements,
        });
        Ok(())
    }

    /// Parse one element line inside a `.subckt` block, e.g. `R1 1 2 1k` or `Q1 1 2 3 MOD`.
    fn parse_subckt_element_line(line: &str) -> Option<SubCircuitElement> {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let (name, rest) = tokens.split_first()?;
        let elem_type: Arc<str> = Arc::from(
            name.chars()
                .take_while(|c| c.is_alphabetic())
                .collect::<String>()
                .to_ascii_uppercase(),
        );
        if !SUBCKT_ELEMENT_TYPES.contains(&elem_type.as_ref()) {
            return None;
        }
        let [node_pos, node_neg, tail @ ..] = rest else {
            return None;
        };
        let (value, params) = tail.split_first().map_or(("", &[][..]), |(v, p)| (*v, p));
        Some(SubCircuitElement {
            elem_type,
            name: Arc::from(*name),
            node_pos: Arc::from(*node_pos),
            node_neg: Arc::from(*node_neg),
            value: Arc::from(value),
            params: params.iter().map(|p| Arc::from(*p)).collect(),
        })
    }

    /// Parse a SPICE value with SI suffix.
    ///
    /// Delegates to [`crate::models::spice_utils::parse_spice_value`]; an
    /// unparseable value falls back to 1.0 (historical behavior).
    fn parse_spice_value(val_str: &str) -> Numeric {
        if val_str.is_empty() {
            return 1.0;
        }
        parse_spice_value(val_str.trim()).unwrap_or(1.0)
    }

    /// Joins `+` continuation lines into their previous statement before
    /// the pest parse (classic SPICE multi-line element and `.model` cards,
    /// e.g. the vendor model libraries).
    ///
    /// ngspice semantics: the text after the `+` (leading whitespace
    /// stripped) is appended to the previous non-blank statement with a
    /// single space; a continuation of a comment line is ignored, and a
    /// continuation without a previous statement is a parse error.
    fn join_continuations(deck: &str) -> Result<String, FrontendError> {
        let mut joined: Vec<String> = Vec::new();
        let mut last_was_comment = false;
        deck.lines().try_for_each(|line| {
            join_continuation_line(line, &mut joined, &mut last_was_comment)
        })?;
        Ok(joined.join("\n"))
    }

    /// Create (or fetch) the branch current variable of a voltage source.
    fn create_branch_variable(&self, name: &str, state: &mut SpiceState) -> Variable {
        let name_arc = Arc::from(name);

        if let Some(&index) = state.var_map.get(&name_arc) {
            return state.variables[index].clone();
        }

        let new_variable = Variable::new(name_arc.clone(), Unit::Ampere, state.variables.len());
        state.var_map.insert(name_arc, state.variables.len());
        state.variables.push(new_variable.clone());

        new_variable
    }

    /// Instantiate the deferred X instances once the whole deck is read.
    ///
    /// Subcircuits may therefore be defined after their first use (or in an
    /// included file).
    fn instantiate_pending_x(&self, state: &mut SpiceState) -> Result<(), FrontendError> {
        let pending = std::mem::take(&mut state.pending_x);
        pending
            .iter()
            .try_for_each(|line| self.instantiate_x_line(line, state))
    }

    /// Instantiate one `X<name> <nodes...> <subckt_name>` line.
    fn instantiate_x_line(&self, line: &str, state: &mut SpiceState) -> Result<(), FrontendError> {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let Some((inst_name, rest)) = tokens.split_first() else {
            return Ok(());
        };
        if !inst_name.to_ascii_lowercase().starts_with('x') {
            return Ok(());
        }
        let Some((subckt_name, conn_nodes)) = rest.split_last() else {
            return Err(FrontendError::ParseError(format!(
                "Missing subcircuit name in '{line}'"
            )));
        };

        let (pins, elements) = state
            .subcircuits
            .iter()
            .find(|s| s.name == *subckt_name)
            .map(|s| (s.nodes.clone(), s.elements.clone()))
            .ok_or_else(|| {
                FrontendError::ParseError(format!("Subcircuit '{subckt_name}' not found"))
            })?;

        let map_node =
            |node: &str| -> String { Self::map_subckt_node(&pins, conn_nodes, node, inst_name) };

        let instantiated = elements
            .iter()
            .map(|elem| self.build_subckt_element(elem, inst_name, &map_node, state))
            .collect::<Result<Vec<_>, _>>()?;
        instantiated
            .into_iter()
            .for_each(|element| state.store.push_element(&element));
        Ok(())
    }

    /// Build a single `Element` from a stored subcircuit element.
    fn build_subckt_element(
        &self,
        elem: &SubCircuitElement,
        inst_name: &str,
        map_node: &impl Fn(&str) -> String,
        state: &mut SpiceState,
    ) -> Result<Element, FrontendError> {
        let uname = format!("X{}_{}", inst_name, elem.name);
        let uname_arc: Arc<str> = Arc::from(uname.as_str());
        let n_pos_var = Self::node_var(state, &map_node(&elem.node_pos));
        let n_neg_var = Self::node_var(state, &map_node(&elem.node_neg));
        // Parse SPICE value with suffix (k, M, m, u, n, p, etc.)
        let val: Numeric = Self::parse_spice_value(&elem.value);

        let element = match elem.elem_type.as_ref() {
            "R" => Element::Resistor(ResistorBundle::new(uname_arc, n_pos_var, n_neg_var, val)),
            "C" => Element::Capacitor(CapacitorBundle::new(uname_arc, n_pos_var, n_neg_var, val)),
            "L" => Element::Inductor(InductorBundle::new(uname_arc, n_pos_var, n_neg_var, val)),
            "V" => {
                let branch_var = self.create_branch_variable(&uname, state);
                Self::vsource_element(uname_arc, branch_var, n_pos_var, n_neg_var, val)
            }
            "I" => Element::ISource(ISourceBundle::new(uname_arc, n_pos_var, n_neg_var, val)),
            "D" => Self::diode_element(uname_arc, n_pos_var, n_neg_var),
            "Q" => {
                let emitter_var = Self::node_var(state, &map_node(&elem.value));
                Self::bjt1_element(uname_arc, n_pos_var, n_neg_var, emitter_var)
            }
            "M" => {
                let source_var = Self::node_var(state, &map_node(&elem.value));
                Self::mos0_element(uname_arc, n_pos_var, n_neg_var, source_var)
            }
            // Controlled sources need control nodes/branches; approximate as resistors.
            _ => Element::Resistor(ResistorBundle::new(uname_arc, n_pos_var, n_neg_var, val)),
        };
        Ok(element)
    }

    /// Fetch (or create) the MNA variable for a node name; `None` for ground.
    fn node_var(state: &mut SpiceState, node: &str) -> Option<Variable> {
        get_variable(node, Unit::Volt, &mut state.variables, &mut state.var_map)
    }

    const fn vsource_element(
        uname: Arc<str>,
        branch: Variable,
        n_pos: Option<Variable>,
        n_neg: Option<Variable>,
        val: Numeric,
    ) -> Element {
        Element::VSource(VSourceBundle::new(uname, branch, n_pos, n_neg, val, None))
    }

    fn diode_element(uname: Arc<str>, n_pos: Option<Variable>, n_neg: Option<Variable>) -> Element {
        Element::Diode(DiodeBundle::new(uname, n_pos, n_neg, None, None))
    }

    fn bjt1_element(
        uname: Arc<str>,
        n_pos: Option<Variable>,
        n_neg: Option<Variable>,
        emitter: Option<Variable>,
    ) -> Element {
        Element::Bjt1(Bjt1Bundle::new(uname, n_pos, n_neg, emitter, None, None))
    }

    fn mos0_element(
        uname: Arc<str>,
        n_pos: Option<Variable>,
        n_neg: Option<Variable>,
        source: Option<Variable>,
    ) -> Element {
        Element::Mos0(Mos0Bundle::new(uname, n_pos, n_neg, source, None, None))
    }

    /// Map a node of a subcircuit body onto the instantiated circuit.
    ///
    /// External pins resolve to the connected nodes, ground stays ground and
    /// any other node becomes instance-local (`X1_internal`).
    fn map_subckt_node(
        pins: &[Arc<str>],
        conn_nodes: &[&str],
        node: &str,
        inst_name: &str,
    ) -> String {
        if node == "0" {
            return "0".to_string();
        }
        pins.iter()
            .position(|pin| pin.as_ref() == node)
            .and_then(|pos| conn_nodes.get(pos))
            .map_or_else(|| format!("{inst_name}_{node}"), |conn| (*conn).to_string())
    }

    fn parse_tempsource_element(
        element: pest::iterators::Pair<Rule>,
        state: &mut SpiceState,
    ) -> Result<Element, FrontendError> {
        let ele = element.as_str();
        let offset = element.as_span().start();
        let mut inner = element.into_inner();
        let name_pair = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("missing temp source name".into()))?;
        let name_end = name_pair.as_span().end() - offset;
        let name = ele[0..name_end].to_string();
        let n0 = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("missing temp source node+".into()))?
            .as_str()
            .to_string();
        let n1 = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("missing temp source node-".into()))?
            .as_str()
            .to_string();
        let v = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("missing temp source value".into()))?
            .as_str()
            .to_string();
        let value = crate::models::spice_utils::parse_spice_value(&v)
            .ok_or_else(|| FrontendError::ParseError(format!("invalid temp source value {v}")))?;
        let name_arc: Arc<str> = Arc::from(name.as_str());
        let idx = state.variables.len();
        let branch = crate::models::variable_utils::VariableBuilder::with_index(idx).create_branch(
            &name,
            crate::models::Unit::Ampere,
            &mut state.var_map,
            &mut state.variables,
        );
        let node0 = crate::frontends::get_variable_checked(
            &n0,
            crate::models::Unit::Kelvin,
            &mut state.variables,
            &mut state.var_map,
        )?;
        let node1 = crate::frontends::get_variable_checked(
            &n1,
            crate::models::Unit::Kelvin,
            &mut state.variables,
            &mut state.var_map,
        )?;
        Ok(Element::TempSource(crate::models::TempSourceBundle::new(
            name_arc, branch, node0, node1, value,
        )))
    }
    fn process_element(
        &self,
        element: Pair<Rule>,
        state: &mut SpiceState,
    ) -> Result<(), FrontendError> {
        let element = element
            .into_inner()
            .nth(0)
            .ok_or_else(|| FrontendError::ParseError("Missing element in directive".into()))?;

        let created_element = match element.as_rule() {
            Rule::ELE_VSOURCE_SIN => {
                VSourceSinBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_VSOURCE_STEP => {
                VSourceStepBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_VSOURCE_PULSE => {
                VSourcePulseBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_VSOURCE => {
                VSourceBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_ISOURCE => {
                ISourceBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_ISOURCE_STEP => {
                ISourceStepBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_ISOURCE_PULSE => {
                ISourcePulseBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_ISOURCE_SIN => {
                ISourceSinBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_TEMPSOURCE => Self::parse_tempsource_element(element, state)?,
            Rule::ELE_RESISTOR => {
                ResistorBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_CAPACITOR => {
                CapacitorBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_INDUCTOR => {
                InductorBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_COUPLED_INDUCTORS => {
                CoupledInductorsBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_DIODE => {
                DiodeBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_MOSFET => {
                Mos0Bundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_BJT => {
                Bjt1Bundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_JFET => {
                Jfet0Bundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_SWITCH => {
                SwBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_CSWITCH => {
                CswBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_GAIN => {
                GainBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_VCVS => {
                VCVSBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_VCCS => {
                VCCSBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_CCCS => {
                CCCSBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_CCVS => {
                CCVSBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_XINSTANCE => {
                // Deferred: the subcircuit may be defined after the instance.
                state.pending_x.push(element.as_str().to_string());
                return Ok(());
            }
            _ => return Ok(()),
        };
        state.store.push_element(&created_element);
        Ok(())
    }
}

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
