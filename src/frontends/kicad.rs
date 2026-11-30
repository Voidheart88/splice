use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::sync::Arc;

use log::trace;
use pest::Parser;
use pest::iterators::Pair;
use pest_derive::Parser;

use super::{Frontend, FrontendError, Simulation};
use crate::frontends::{CapacitorBundle, Element, InductorBundle, ResistorBundle};
use crate::models::isource::ISourceBundle;
use crate::models::vsource::VSourceBundle;
use crate::sim::commands::SimulationCommand;
use crate::models::{Unit, Variable};
use crate::spot::Numeric;

#[derive(Parser, Debug)]
#[grammar = "frontends/pest/kicad.pest"]
pub struct KicadParser;

/// Represents a KiCad component instance
#[derive(Debug, Clone)]
struct KicadComponent {
    reference: String,
    value: String,
    pins: HashMap<String, String>, // pin_number -> net_name
}

/// Represents a KiCad net
#[derive(Debug, Clone)]
struct KicadNet {
    name: String,
    nodes: Vec<(String, String)>, // (reference, pin_number)
}

/// Parsed KiCad schematic data
#[derive(Debug, Default)]
struct KicadSchematic {
    components: Vec<KicadComponent>,
    nets: Vec<KicadNet>,
    spice_directives: Vec<String>,
    simulation_commands: Vec<SimulationCommand>,
}

pub struct KicadFrontend {
    pth: String,
}

impl KicadFrontend {
    pub fn new() -> Self {
        Self {
            pth: String::new(),
        }
    }

    pub fn try_new_from_path(path: String) -> Result<Self, FrontendError> {
        if !path.ends_with(".kicad_sch") {
            return Err(FrontendError::ParseError(
                format!("Expected .kicad_sch file, got: {}", path)
            ));
        }

        if !std::path::Path::new(&path).exists() {
            return Err(FrontendError::FileReadError(format!("File not found: {}", path)));
        }

        Ok(Self { pth: path })
    }

    fn parse_schematic(&self) -> Result<KicadSchematic, FrontendError> {
        let mut content = String::new();
        File::open(&self.pth)?.read_to_string(&mut content)?;

        let mut schematic = KicadSchematic::default();
        let parse_result = KicadParser::parse(Rule::KICAD_SCH, &content)
            .map_err(|e| FrontendError::PestError(e.to_string()))?
            .next()
            .ok_or_else(|| FrontendError::ParseError("Empty or invalid KiCad schematic".into()))?;

        for section in parse_result.into_inner() {
            // sch_item wraps the actual content, so we need to go one level deeper
            let inner = if section.as_rule() == Rule::sch_item {
                section.into_inner().next()
            } else {
                Some(section.clone())
            };
            
            if let Some(item) = inner {
                match item.as_rule() {
                    Rule::symbol => self.parse_symbol(item, &mut schematic)?,
                    Rule::net => self.parse_net(item, &mut schematic)?,
                    Rule::spice_directive => self.parse_spice_directive(item, &mut schematic)?,
                    Rule::version | Rule::generator | Rule::uuid | Rule::lib_symbols => {
                        // Skip metadata
                    }
                    _ => {}
                }
            }
        }

        Ok(schematic)
    }

    fn parse_symbol(&self, symbol: Pair<Rule>, schematic: &mut KicadSchematic) -> Result<(), FrontendError> {
        let mut reference = String::new();
        let mut value = String::new();
        let mut pins = HashMap::new();

        for child in symbol.into_inner() {
            match child.as_rule() {
                Rule::property => {
                    let props: Vec<_> = child.into_inner().collect();
                    if props.len() >= 2 {
                        let key = props[0].as_str().trim_matches('"');
                        let val = props[1].as_str().trim_matches('"');
                        match key {
                            "Reference" => reference = val.to_string(),
                            "Value" => value = val.to_string(),
                            _ => {}
                        }
                    }
                }
                Rule::pin => {
                    let pin_parts: Vec<_> = child.into_inner().collect();
                    if pin_parts.len() >= 1 {
                        let pin_number = pin_parts[0].as_str().trim_matches('"').to_string();
                        for pin_child in pin_parts.into_iter().skip(1) {
                            if pin_child.as_rule() == Rule::net {
                                let net_name = pin_child.into_inner()
                                    .next()
                                    .map(|n| n.as_str().trim_matches('"').to_string())
                                    .unwrap_or_else(|| format!("N-{}", pin_number));
                                pins.insert(pin_number.clone(), net_name);
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        if !reference.is_empty() {
            schematic.components.push(KicadComponent { reference, value, pins });
        }

        Ok(())
    }

    fn parse_net(&self, net: Pair<Rule>, schematic: &mut KicadSchematic) -> Result<(), FrontendError> {
        let mut net_name = String::new();
        let mut nodes = Vec::new();

        for child in net.into_inner() {
            match child.as_rule() {
                Rule::name => {
                    net_name = child.into_inner()
                        .next()
                        .map(|n| n.as_str().trim_matches('"').to_string())
                        .unwrap_or_default();
                }
                Rule::node => {
                    let mut node_ref = String::new();
                    let mut node_pin = String::new();
                    for node_child in child.into_inner() {
                        match node_child.as_rule() {
                            Rule::comp_ref => {
                                node_ref = node_child.into_inner()
                                    .next()
                                    .map(|r| r.as_str().trim_matches('"').to_string())
                                    .unwrap_or_default();
                            }
                            Rule::pin => {
                                node_pin = node_child.into_inner()
                                    .next()
                                    .map(|p| p.as_str().trim_matches('"').to_string())
                                    .unwrap_or_default();
                            }
                            _ => {}
                        }
                    }
                    if !node_ref.is_empty() {
                        nodes.push((node_ref, node_pin));
                    }
                }
                _ => {}
            }
        }

        if !net_name.is_empty() {
            schematic.nets.push(KicadNet { name: net_name, nodes });
        }

        Ok(())
    }

    fn parse_spice_directive(&self, directive: Pair<Rule>, schematic: &mut KicadSchematic) -> Result<(), FrontendError> {
        // Extract the directive string from the property value
        let directive_parts: Vec<_> = directive.into_inner().collect();
        if directive_parts.len() >= 2 {
            let directive_str = directive_parts[1].as_str().trim_matches('"');
            schematic.spice_directives.push(directive_str.to_string());
            
            // Try to parse as simulation command
            if let Ok(cmd) = Self::parse_spice_command(directive_str) {
                schematic.simulation_commands.push(cmd);
            }
        }
        Ok(())
    }

    fn parse_spice_command(directive: &str) -> Result<SimulationCommand, FrontendError> {
        let parts: Vec<&str> = directive.split_whitespace().collect();
        if parts.is_empty() {
            return Err(FrontendError::ParseError("Empty SPICE directive".into()));
        }
        
        match parts[0].to_lowercase().as_str() {
            ".op" => Ok(SimulationCommand::Op),
            ".tran" => {
                // Parse .tran parameters: .tran <tstep> <tstop>
                if parts.len() >= 3 {
                    let tstep = parts[1].parse::<Numeric>().unwrap_or(1e-6);
                    let tstop = parts[2].parse::<Numeric>().unwrap_or(1e-3);
                    Ok(SimulationCommand::Tran(tstep, tstop))
                } else {
                    Err(FrontendError::ParseError(".tran requires at least 2 parameters".into()))
                }
            }
            ".dc" => {
                // Parse .dc parameters: .dc <src> <start> <stop> <step>
                if parts.len() >= 5 {
                    let src: Arc<str> = parts[1].into();
                    let start = parts[2].parse::<Numeric>().unwrap_or(0.0);
                    let stop = parts[3].parse::<Numeric>().unwrap_or(10.0);
                    let step = parts[4].parse::<Numeric>().unwrap_or(1.0);
                    Ok(SimulationCommand::Dc(src, start, stop, step, None))
                } else {
                    Err(FrontendError::ParseError(".dc requires 4 parameters".into()))
                }
            }
            ".ac" => {
                // Parse .ac parameters: .ac <mode> <npoints> <fstart> <fstop>
                if parts.len() >= 5 {
                    let mode_str = parts[1].to_lowercase();
                    let mode = match mode_str.as_str() {
                        "dec" => crate::sim::commands::ACMode::Dec,
                        "oct" => crate::sim::commands::ACMode::Oct,
                        _ => crate::sim::commands::ACMode::Lin, // default to lin
                    };
                    let npoints = parts[2].parse::<usize>().unwrap_or(10);
                    let fstart = parts[3].parse::<Numeric>().unwrap_or(1.0);
                    let fstop = parts[4].parse::<Numeric>().unwrap_or(1e6);
                    Ok(SimulationCommand::Ac(fstart, fstop, npoints, mode))
                } else {
                    Err(FrontendError::ParseError(".ac requires 4 parameters".into()))
                }
            }
            _ => Err(FrontendError::ParseError(format!("Unknown SPICE command: {}", parts[0]))),
        }
    }

    fn build_net_map(schematic: &KicadSchematic) -> HashMap<String, String> {
        let mut net_map = HashMap::new();
        for net in &schematic.nets {
            for (ref_name, pin_num) in &net.nodes {
                let key = format!("{}.{}", ref_name, pin_num);
                net_map.insert(key, net.name.clone());
            }
        }
        for comp in &schematic.components {
            for (pin_num, net_name) in &comp.pins {
                if !net_map.contains_key(&format!("{}.{}", comp.reference, pin_num)) {
                    net_map.insert(format!("{}.{}", comp.reference, pin_num), net_name.clone());
                }
            }
        }
        net_map
    }

    pub fn parse_value(value: &str) -> Result<f64, FrontendError> {
        let value = value.trim();
        if let Ok(val) = value.parse::<f64>() {
            return Ok(val);
        }

        let suffixes = [("meg", 1e6), ("k", 1e3), ("m", 1e-3), ("u", 1e-6), ("µ", 1e-6), 
                        ("n", 1e-9), ("p", 1e-12), ("f", 1e-15), ("g", 1e9), ("t", 1e12)];
        
        for (suffix, multiplier) in &suffixes {
            if value.ends_with(suffix) {
                let num_str = &value[..value.len() - suffix.len()];
                if let Ok(num) = num_str.parse::<f64>() {
                    return Ok(num * multiplier);
                }
            }
        }

        value.parse::<f64>().map_err(|_| {
            FrontendError::ParseError(format!("Invalid value: {}", value))
        })
    }

    fn get_node_name(ref_name: &str, pin: &str, net_map: &HashMap<String, String>) -> String {
        let key = format!("{}.{}", ref_name, pin);
        net_map.get(&key).cloned().unwrap_or_else(|| format!("N_{}_{}", ref_name, pin))
    }

    /// Helper to get or create variables for two nodes
    fn get_or_create_nodes(
        node_plus_name: &str,
        node_minus_name: &str,
        var_map: &mut HashMap<Arc<str>, usize>,
        variables: &mut Vec<Variable>,
        node_idx: &mut usize,
    ) -> (Variable, Variable) {
        // Get or create node_plus variable
        let node_plus_arc: Arc<str> = node_plus_name.into();
        let node_plus_idx = if let Some(&idx) = var_map.get(&node_plus_arc) {
            idx
        } else {
            let idx = *node_idx;
            let var = Variable::new(node_plus_arc.clone(), Unit::Volt, idx);
            var_map.insert(node_plus_arc, idx);
            variables.push(var);
            *node_idx += 1;
            idx
        };

        // Get or create node_minus variable
        let node_minus_arc: Arc<str> = node_minus_name.into();
        let node_minus_idx = if let Some(&idx) = var_map.get(&node_minus_arc) {
            idx
        } else {
            let idx = *node_idx;
            let var = Variable::new(node_minus_arc.clone(), Unit::Volt, idx);
            var_map.insert(node_minus_arc, idx);
            variables.push(var);
            *node_idx += 1;
            idx
        };

        (variables[node_plus_idx].clone(), variables[node_minus_idx].clone())
    }
}

impl Frontend for KicadFrontend {
    fn simulation(&self) -> Result<Simulation, FrontendError> {
        trace!("Parsing KiCad schematic: {}", self.pth);

        let schematic = self.parse_schematic()?;
        let net_map = Self::build_net_map(&schematic);

        let mut elements = Vec::new();
        let mut variables: Vec<Variable> = Vec::new();
        let mut var_map: HashMap<Arc<str>, usize> = HashMap::new();
        let mut node_idx = 0;

        // Process components
        for comp in &schematic.components {
            let prefix = comp.reference.chars().next().unwrap_or('X');
            
            match prefix {
                'R' => {
                    let node_plus_name = Self::get_node_name(&comp.reference, "1", &net_map);
                    let node_minus_name = Self::get_node_name(&comp.reference, "2", &net_map);
                    let resistance = Self::parse_value(&comp.value)?;

                    let (node_plus, node_minus) = Self::get_or_create_nodes(
                        &node_plus_name,
                        &node_minus_name,
                        &mut var_map,
                        &mut variables,
                        &mut node_idx,
                    );

                    elements.push(Element::Resistor(ResistorBundle::new(
                        comp.reference.clone().into(),
                        Some(node_plus),
                        Some(node_minus),
                        resistance,
                    )));
                }
                'C' => {
                    let node_plus_name = Self::get_node_name(&comp.reference, "1", &net_map);
                    let node_minus_name = Self::get_node_name(&comp.reference, "2", &net_map);
                    let capacitance = Self::parse_value(&comp.value)?;

                    let (node_plus, node_minus) = Self::get_or_create_nodes(
                        &node_plus_name,
                        &node_minus_name,
                        &mut var_map,
                        &mut variables,
                        &mut node_idx,
                    );

                    elements.push(Element::Capacitor(CapacitorBundle::new(
                        comp.reference.clone().into(),
                        Some(node_plus),
                        Some(node_minus),
                        capacitance,
                    )));
                }
                'L' => {
                    let node_plus_name = Self::get_node_name(&comp.reference, "1", &net_map);
                    let node_minus_name = Self::get_node_name(&comp.reference, "2", &net_map);
                    let inductance = Self::parse_value(&comp.value)?;

                    let (node_plus, node_minus) = Self::get_or_create_nodes(
                        &node_plus_name,
                        &node_minus_name,
                        &mut var_map,
                        &mut variables,
                        &mut node_idx,
                    );

                    elements.push(Element::Inductor(InductorBundle::new(
                        comp.reference.clone().into(),
                        Some(node_plus),
                        Some(node_minus),
                        inductance,
                    )));
                }
                'V' => {
                    let node_plus_name = Self::get_node_name(&comp.reference, "1", &net_map);
                    let node_minus_name = Self::get_node_name(&comp.reference, "2", &net_map);
                    let voltage = Self::parse_value(&comp.value)?;

                    let (node_plus, node_minus) = Self::get_or_create_nodes(
                        &node_plus_name,
                        &node_minus_name,
                        &mut var_map,
                        &mut variables,
                        &mut node_idx,
                    );

                    // Create branch variable for MNA (voltage sources need current variable)
                    let branch_name = format!("{}#branch", comp.reference);
                    let branch_arc: Arc<str> = branch_name.into();
                    let branch_var = if let Some(&idx) = var_map.get(&branch_arc) {
                        variables[idx].clone()
                    } else {
                        let idx = node_idx;
                        let var = Variable::new(branch_arc.clone(), Unit::Ampere, idx);
                        var_map.insert(branch_arc, idx);
                        variables.push(var.clone());
                        node_idx += 1;
                        var
                    };

                    elements.push(Element::VSource(VSourceBundle::new(
                        comp.reference.clone().into(),
                        branch_var,
                        Some(node_plus),
                        Some(node_minus),
                        voltage,
                        None, // ac_value (not typically in KiCad)
                    )));
                }
                'I' => {
                    let node_plus_name = Self::get_node_name(&comp.reference, "1", &net_map);
                    let node_minus_name = Self::get_node_name(&comp.reference, "2", &net_map);
                    let current = Self::parse_value(&comp.value)?;

                    let (node_plus, node_minus) = Self::get_or_create_nodes(
                        &node_plus_name,
                        &node_minus_name,
                        &mut var_map,
                        &mut variables,
                        &mut node_idx,
                    );

                    elements.push(Element::ISource(ISourceBundle::new(
                        comp.reference.clone().into(),
                        Some(node_plus),
                        Some(node_minus),
                        current,
                    )));
                }
                _ => {
                    trace!("Skipping unsupported component: {}", comp.reference);
                }
            }
        }

        // Validate unique element names
        let mut names = HashSet::new();
        for ele in &elements {
            let name = ele.name();
            if !names.insert(name.clone()) {
                return Err(FrontendError::ElementDouble(name.to_string()));
            }
        }

        trace!(
            "KiCad schematic parsed: {} elements, {} nodes",
            elements.len(),
            variables.len()
        );

        // Use parsed simulation commands or default to .op
        let commands = if !schematic.simulation_commands.is_empty() {
            schematic.simulation_commands.clone()
        } else {
            vec![SimulationCommand::Op]
        };

        Ok(Simulation {
            commands,
            options: Vec::new(),
            elements,
            variables,
        })
    }
}


