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
//! ```no_run
//! // Create SPICE frontend and parse netlist
//! // Requires a valid SPICE netlist file path
//! // let frontend = SpiceFrontend::new("circuit.cir".to_string());
//! // let simulation = frontend.simulation()?;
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
    Bjt0Bundle, CCCSBundle, CCVSBundle, CapacitorBundle, CoupledInductorsBundle, DiodeBundle,
    Element, GainBundle, ISourceBundle, InductorBundle, Mos0Bundle, ResistorBundle, Unit,
    VCCSBundle, VCVSBundle, Variable, get_variable,
};
use super::{Frontend, FrontendError, Simulation, validate_unique_elements};
use crate::models::VSourceBundle;
use crate::models::vsource_sine::VSourceSinBundle;
use crate::models::vsource_step::VSourceStepBundle;
use crate::sim::commands::{ACMode, SimulationCommand};
use crate::sim::options::SimulationOption;
use crate::spot::Numeric;

#[derive(Parser, Debug)]
#[grammar = "frontends/pest/spice.pest"]
pub struct SpiceParser;

/// Result of processing SPICE directives
/// Contains all components extracted from the netlist
pub struct SpiceComponents {
    pub elements: Vec<Element>,
    pub variables: Vec<Variable>,
    pub commands: Vec<SimulationCommand>,
    pub options: Vec<SimulationOption>,
}

/// An element within a subcircuit.
#[derive(Debug, Clone)]
pub struct SubCircuitElement {
    pub elem_type: String,
    pub name: String,
    pub node_pos: usize,
    pub node_neg: usize,
    pub value: String,
    pub params: Vec<String>,
}

/// A subcircuit definition.
#[derive(Debug, Clone)]
pub struct SubCircuit {
    pub name: String,
    pub nodes: Vec<usize>,
    pub elements: Vec<SubCircuitElement>,
}

/// Model parameters from .model directive
#[derive(Debug, Clone, PartialEq)]
pub struct ModelParams {
    pub is: Numeric,
    pub n: Numeric,
    pub extra: HashMap<String, Numeric>,
}

/// Accumulated state while walking a SPICE netlist.
#[derive(Default)]
struct SpiceState {
    commands: Vec<SimulationCommand>,
    options: Vec<SimulationOption>,
    elements: Vec<Element>,
    variables: Vec<Variable>,
    var_map: HashMap<Arc<str>, usize>,
    subcircuits: Vec<SubCircuit>,
}

impl SpiceState {
    fn into_simulation(self) -> Simulation {
        Simulation {
            commands: self.commands,
            options: self.options,
            elements: self.elements,
            variables: self.variables,
            subcircuits: self.subcircuits,
        }
    }

    fn into_components(self) -> SpiceComponents {
        SpiceComponents {
            elements: self.elements,
            variables: self.variables,
            commands: self.commands,
            options: self.options,
        }
    }
}

#[derive(Debug)]
pub struct SpiceFrontend {
    pth: String,
}

impl SpiceFrontend {
    /// Create a Simulation directly from SPICE code string for benchmarking
    /// This avoids the overhead of creating temporary files
    pub fn parse_spice_code(spice_code: &str) -> Result<Simulation, FrontendError> {
        let parse_result = SpiceParser::parse(Rule::SPICE, spice_code)?
            .next()
            .ok_or_else(|| FrontendError::ParseError("unexpected file end".into()))?;

        let dummy_frontend = Self { pth: String::new() };
        let mut state = SpiceState::default();
        parse_result
            .into_inner()
            .filter(|pair| pair.as_rule() == Rule::DIRECTIVE)
            .try_for_each(|pair| dummy_frontend.process_directive(pair, &mut state))?;

        // Ensure all element names are unique
        validate_unique_elements(&state.elements)?;

        Ok(state.into_simulation())
    }
}

impl Frontend for SpiceFrontend {
    /// Transform SPICE netlist file into Simulation
    ///
    /// # Transformation Pipeline
    ///
    /// ```text
    /// File → String → Tokens → Elements + Commands + Options → Simulation
    /// ```
    fn simulation(&self) -> Result<Simulation, FrontendError> {
        // Stage 1: Read file
        let mut circuit_string = String::new();
        File::open(&self.pth)?.read_to_string(&mut circuit_string)?;

        // Stage 2: Parse tokens
        trace!("Parse Schematic!");
        let tokens = self.parse_tokens(&circuit_string)?;

        // Stage 3: Process directives (tokens → elements + commands + options)
        let SpiceComponents {
            elements,
            variables,
            commands,
            options,
        } = self.process_directives(tokens)?;

        // Stage 4: Validate
        trace!("Check Schematic!");
        validate_unique_elements(&elements)?;

        // Stage 5: Assemble simulation
        Ok(Simulation {
            commands,
            options,
            elements,
            variables,
            subcircuits: vec![],
        })
    }
}

impl SpiceFrontend {
    /// Parse SPICE string into tokens
    fn parse_tokens<'a>(&self, circuit_string: &'a str) -> Result<Pair<'a, Rule>, FrontendError> {
        SpiceParser::parse(Rule::SPICE, circuit_string)?
            .next()
            .ok_or_else(|| FrontendError::ParseError("unexpected file end".into()))
    }

    /// Process all directives and extract components
    fn process_directives(&self, tokens: Pair<Rule>) -> Result<SpiceComponents, FrontendError> {
        let mut state = SpiceState::default();
        tokens
            .into_inner()
            .filter(|pair| pair.as_rule() == Rule::DIRECTIVE)
            .try_for_each(|pair| self.process_directive(pair, &mut state))?;
        Ok(state.into_components())
    }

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
            Rule::CMD_TRAN => self.process_tran(command, &mut state.commands)?,
            Rule::CMD_INCLUDE => self.process_include(command, state)?,
            Rule::CMD_OUT => self.process_out(command, &mut state.options)?,
            Rule::CMD_OPTIONS => self.process_options(command, &mut state.options)?,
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
        let parse_result = SpiceParser::parse(Rule::SPICE, &circuit_string)
            .map_err(|e| {
                FrontendError::PestError(format!("Parse error in included file '{path_str}': {e}"))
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

        let vstart = crate::models::spice_utils::parse_spice_value(
            inner
                .next()
                .ok_or_else(|| FrontendError::ParseError("Missing vstart in .dc command".into()))?
                .as_str(),
        )
        .ok_or_else(|| FrontendError::ParseError("Invalid vstart value".into()))?;

        let vend = crate::models::spice_utils::parse_spice_value(
            inner
                .next()
                .ok_or_else(|| FrontendError::ParseError("Missing vend in .dc command".into()))?
                .as_str(),
        )
        .ok_or_else(|| FrontendError::ParseError("Invalid vend value".into()))?;

        let vstep = crate::models::spice_utils::parse_spice_value(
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

        let fstart = crate::models::spice_utils::parse_spice_value(
            values
                .next()
                .ok_or_else(|| FrontendError::ParseError("Missing fstart in .ac command".into()))?
                .as_str(),
        )
        .ok_or_else(|| FrontendError::ParseError("Invalid fstart value".into()))?;

        let fend = crate::models::spice_utils::parse_spice_value(
            values
                .next()
                .ok_or_else(|| FrontendError::ParseError("Missing fend in .ac command".into()))?
                .as_str(),
        )
        .ok_or_else(|| FrontendError::ParseError("Invalid fend value".into()))?;

        let step = values
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing step in .ac command".into()))?
            .as_str()
            .parse::<usize>()
            .map_err(|_| {
                FrontendError::ParseError("Invalid step value - must be an integer".into())
            })?;

        let mode = match values.next() {
            Some(mode) => mode
                .as_str()
                .try_into()
                .map_err(|_| FrontendError::ParseError("Invalid AC mode".into()))?,
            None => ACMode::default(),
        };

        commands.push(SimulationCommand::Ac(fstart, fend, step, mode));
        Ok(())
    }

    fn process_tran(
        &self,
        command: Pair<Rule>,
        commands: &mut Vec<SimulationCommand>,
    ) -> Result<(), FrontendError> {
        let mut inner = command.into_inner();

        let tstep = crate::models::spice_utils::parse_spice_value(
            inner
                .next()
                .ok_or_else(|| FrontendError::ParseError("Missing tstep in .tran command".into()))?
                .as_str(),
        )
        .ok_or_else(|| FrontendError::ParseError("Invalid tstep value".into()))?;

        let tstop = crate::models::spice_utils::parse_spice_value(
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
            .map(|inner| Arc::from(inner.as_str()))
            .collect();

        if nodes.is_empty() {
            return Err(FrontendError::ParseError(
                "Empty .out directive - no nodes specified".into(),
            ));
        }

        options.push(SimulationOption::Out(nodes));
        Ok(())
    }

    fn process_options(
        &self,
        command: Pair<Rule>,
        options: &mut Vec<SimulationOption>,
    ) -> Result<(), FrontendError> {
        // Parse .options gmin=<value> rshunt=<value>
        let params = command.into_inner();

        params
            .into_iter()
            .try_for_each(|param| -> Result<(), FrontendError> {
                Self::process_option(param.as_str(), options)?;
                Ok(())
            })?;

        Ok(())
    }

    /// Parse a single `.options` entry and push it when recognized.
    fn process_option(
        param_str: &str,
        options: &mut Vec<SimulationOption>,
    ) -> Result<(), FrontendError> {
        let gmin = Self::parse_option_value(param_str, "gmin", "GMIN", SimulationOption::GMin)?;
        let rshunt =
            Self::parse_option_value(param_str, "rshunt", "RSHUNT", SimulationOption::RShunt)?;
        if let Some(option) = gmin.or(rshunt) {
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
        let value = crate::models::spice_utils::parse_spice_value(value_str).ok_or_else(|| {
            FrontendError::ParseError(format!("Invalid {label} value: {value_str}"))
        })?;
        Ok(Some(wrap(value)))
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
        let all_parts: Vec<_> = subckt_def.into_inner().collect();

        // First part is subcircuit name
        let subckt_name = all_parts
            .first()
            .ok_or_else(|| FrontendError::ParseError("Missing subcircuit name".into()))?
            .as_str()
            .to_string();

        let mut nodes: Vec<usize> = Vec::new();
        let mut elements: Vec<SubCircuitElement> = Vec::new();

        // Parse nodes (numeric values after name)
        let mut idx = 1;
        while idx < all_parts.len() {
            let part_str = all_parts[idx].as_str();
            if part_str == ".ends" {
                break;
            }

            if let Ok(n) = part_str.parse::<usize>() {
                nodes.push(n);
                idx += 1;
            } else {
                break; // Start of elements
            }
        }

        // Parse elements - each element consists of: name, node_pos, node_neg, [value], [params...]
        while idx < all_parts.len() {
            let part_str = all_parts[idx].as_str();
            if part_str == ".ends" || part_str == ".subckt" {
                break;
            }

            // Check if this looks like an element name (starts with letter followed by alphanumeric)
            if !part_str.chars().next().is_some_and(|c| c.is_alphabetic()) || part_str.len() < 2 {
                idx += 1;
                continue;
            }

            // First part of element is the name (e.g., "R1", "C1")
            let elem_name = part_str;
            let elem_type: String = elem_name
                .chars()
                .take_while(|c| c.is_alphabetic())
                .collect();

            // Next parts are nodes and value
            idx += 1;
            let node_pos = if idx < all_parts.len() {
                all_parts[idx].as_str().parse().unwrap_or(0)
            } else {
                0
            };
            idx += 1;

            let node_neg = if idx < all_parts.len() {
                all_parts[idx].as_str().parse().unwrap_or(0)
            } else {
                0
            };
            idx += 1;

            let value = if idx < all_parts.len() {
                let val_str = all_parts[idx].as_str();
                if val_str == ".ends" || val_str == ".subckt" {
                    break; // End of subcircuit
                }
                // Check if this looks like a value (starts with digit or has SI suffix)
                let is_value = val_str
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_numeric() || c == '.');
                if is_value {
                    idx += 1;
                    val_str.to_string()
                } else {
                    String::new()
                }
            } else {
                String::new()
            };

            // Only add if it's a valid element type (R, C, L, D, Q, M, V, I, E, F, G, H, K)
            if [
                "R", "C", "L", "D", "Q", "M", "V", "I", "E", "F", "G", "H", "K",
            ]
            .contains(&elem_type.as_str())
            {
                elements.push(SubCircuitElement {
                    elem_type,
                    name: elem_name.to_string(),
                    node_pos,
                    node_neg,
                    value,
                    params: Vec::new(),
                });
            }
        }

        state.subcircuits.push(SubCircuit {
            name: subckt_name,
            nodes,
            elements,
        });
        Ok(())
    }

    /// Parse SPICE value with suffix (k=1e3, M=1e6, m=1e-3, u=1e-6, n=1e-9, p=1e-12)
    fn parse_spice_value(val_str: &str) -> Numeric {
        if val_str.is_empty() {
            return 1.0;
        }

        let val_str = val_str.trim();
        let multiplier = match val_str.chars().last() {
            Some('k') | Some('K') => 1e3,
            Some('M') => 1e6,
            Some('m') => 1e-3,
            Some('u') | Some('µ') => 1e-6,
            Some('n') => 1e-9,
            Some('p') => 1e-12,
            _ => 1.0,
        };

        let num_str = if multiplier != 1.0 {
            &val_str[..val_str.len() - 1]
        } else {
            val_str
        };

        num_str.parse::<f64>().unwrap_or(1.0) * multiplier
    }

    /// Create a branch current variable (always creates, never returns None)
    fn create_branch_variable(
        &self,
        name: &str,
        unit: Unit,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
    ) -> Variable {
        let name_arc = Arc::from(name);

        if let Some(&index) = var_map.get(&name_arc) {
            return variables[index].clone();
        }

        let new_variable = Variable::new(name_arc.clone(), unit, variables.len());
        var_map.insert(name_arc, variables.len());
        variables.push(new_variable.clone());

        new_variable
    }

    fn process_x_instance(
        &self,
        instance: Pair<Rule>,
        state: &mut SpiceState,
    ) -> Result<(), FrontendError> {
        // Parse from the string representation - may contain multiple X instances on separate lines
        let inst_str = instance.as_str();

        // Split by newlines to handle multiple X instances that the grammar matched as one
        for line in inst_str.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }

            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.is_empty() || !parts[0].to_lowercase().starts_with('x') {
                continue;
            }

            // First part is instance name (e.g., "X1"), rest are nodes and subcircuit name
            let inst_name = parts[0];
            let mut conn_nodes: Vec<&str> = parts[1..].to_vec();
            let subckt_name = conn_nodes.pop().ok_or_else(|| {
                FrontendError::ParseError(format!("Missing subcircuit name in '{}'", line))
            })?;

            let subckt = state
                .subcircuits
                .iter()
                .find(|s| s.name == subckt_name)
                .ok_or_else(|| {
                    FrontendError::ParseError(format!("Subcircuit '{}' not found", subckt_name))
                })?;

            let mut node_map: HashMap<usize, &str> = HashMap::new();
            for (i, pin) in subckt.nodes.iter().enumerate() {
                if let Some(&node) = conn_nodes.get(i) {
                    node_map.insert(*pin, node);
                }
            }

            let offset = state.variables.len() + state.elements.len() * 100;
            let map_node = |idx: usize| -> String {
                node_map
                    .get(&idx)
                    .copied()
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| format!("{}_{}", offset + idx, inst_name))
            };

            for elem in &subckt.elements {
                let n_pos = map_node(elem.node_pos);
                let n_neg = map_node(elem.node_neg);
                let uname = format!("X{}_{}", inst_name, elem.name);
                let uname_arc = Arc::from(uname.as_str());

                let n_pos_var = if n_pos == "0" {
                    None
                } else {
                    Some(get_variable(
                        &n_pos,
                        Unit::Volt,
                        &mut state.variables,
                        &mut state.var_map,
                    ))
                }
                .flatten();
                let n_neg_var = if n_neg == "0" {
                    None
                } else {
                    Some(get_variable(
                        &n_neg,
                        Unit::Volt,
                        &mut state.variables,
                        &mut state.var_map,
                    ))
                }
                .flatten();
                // Parse SPICE value with suffix (k, M, m, u, n, p, etc.)
                let val: Numeric = Self::parse_spice_value(&elem.value);

                let new_elem = match elem.elem_type.as_str() {
                    "R" => {
                        Element::Resistor(ResistorBundle::new(uname_arc, n_pos_var, n_neg_var, val))
                    }
                    "C" => Element::Capacitor(CapacitorBundle::new(
                        uname_arc, n_pos_var, n_neg_var, val,
                    )),
                    "L" => {
                        Element::Inductor(InductorBundle::new(uname_arc, n_pos_var, n_neg_var, val))
                    }
                    "V" => {
                        // Voltage source - must create branch current variable
                        let branch_var = self.create_branch_variable(
                            &uname,
                            Unit::Ampere,
                            &mut state.variables,
                            &mut state.var_map,
                        );
                        Element::VSource(VSourceBundle::new(
                            uname_arc, branch_var, n_pos_var, n_neg_var, val, None,
                        ))
                    }
                    "I" => {
                        Element::ISource(ISourceBundle::new(uname_arc, n_pos_var, n_neg_var, val))
                    }
                    "D" => Element::Diode(DiodeBundle::new(
                        uname_arc, n_pos_var, n_neg_var,
                        None, // Model name handled separately
                        None,
                    )),
                    "Q" => {
                        // BJT: collector (node_pos), base (node_neg), emitter (params[0])
                        let emitter_var = elem
                            .params
                            .first()
                            .and_then(|n| {
                                let n_trimmed = n.trim();
                                if n_trimmed == "0" {
                                    None
                                } else {
                                    Some(get_variable(
                                        n_trimmed,
                                        Unit::Volt,
                                        &mut state.variables,
                                        &mut state.var_map,
                                    ))
                                }
                            })
                            .flatten();
                        Element::Bjt0(Bjt0Bundle::new(
                            uname_arc,
                            n_pos_var,
                            n_neg_var,
                            emitter_var,
                            None,
                        ))
                    }
                    "M" => {
                        // MOSFET: drain (node_pos), gate (node_neg), source (params[0])
                        let source_var = elem
                            .params
                            .first()
                            .and_then(|n| {
                                let n_trimmed = n.trim();
                                if n_trimmed == "0" {
                                    None
                                } else {
                                    Some(get_variable(
                                        n_trimmed,
                                        Unit::Volt,
                                        &mut state.variables,
                                        &mut state.var_map,
                                    ))
                                }
                            })
                            .flatten();
                        Element::Mos0(Mos0Bundle::new(
                            uname_arc, n_pos_var, n_neg_var, source_var, None,
                        ))
                    }
                    "E" | "G" | "F" | "H" => {
                        // Controlled sources - use resistor placeholder for now
                        // TODO: Implement proper controlled source instantiation
                        Element::Resistor(ResistorBundle::new(uname_arc, n_pos_var, n_neg_var, val))
                    }
                    _ => {
                        // Unknown element types - use resistor placeholder
                        Element::Resistor(ResistorBundle::new(uname_arc, n_pos_var, n_neg_var, val))
                    }
                };
                state.elements.push(new_elem);
            }
        }
        Ok(())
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
            Rule::ELE_VSOURCE => {
                VSourceBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_ISOURCE => {
                ISourceBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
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
                Bjt0Bundle::process(element, &mut state.variables, &mut state.var_map)?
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
                // element is already the ELE_XINSTANCE pair with full content
                self.process_x_instance(element, state)?;
                return Ok(());
            }
            _ => return Ok(()),
        };
        state.elements.push(created_element);
        Ok(())
    }
}

impl From<pest::error::Error<Rule>> for FrontendError {
    fn from(value: pest::error::Error<Rule>) -> Self {
        Self::PestError(format!("{value}"))
    }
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
        _variables: &mut Vec<Variable>,
        _var_map: &mut HashMap<Arc<str>, usize>,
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
