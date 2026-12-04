//! `KiCad` Frontend - Parse `KiCad` schematics into Simulation
//!
//! # Transformation Pipeline
//!
//! ```text
//! File → Schematic → Components → Elements + Variables → Simulation
//! ```
//!
//! # Example
//!
//! ```no_run
//! // Create KiCad frontend and parse schematic
//! // let frontend = KicadFrontend::new();
//! // Requires a valid KiCad schematic file path via try_new_from_path()
//! // let simulation = frontend.simulation()?;
//! ```

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::sync::Arc;

use log::trace;
use pest::Parser;
use pest::iterators::Pair;
use pest_derive::Parser;

use super::{Frontend, FrontendError, Simulation, validate_unique_elements};
use crate::frontends::{CapacitorBundle, Element, InductorBundle, ResistorBundle};
use crate::models::bjt::{Bjt0Bundle, Bjt0Options};
use crate::models::controlled_sources::{
    CCCSBundle, CCCSOptions, CCVSBundle, CCVSOptions, VCCSBundle, VCCSOptions, VCVSBundle,
    VCVSOptions,
};
use crate::models::isource::ISourceBundle;
use crate::models::mosfet::Mos0Bundle;
use crate::models::variable_utils::VariableBuilder;
use crate::models::vsource::VSourceBundle;
use crate::models::{Unit, Variable};
use crate::sim::commands::SimulationCommand;
use crate::spot::Numeric;

#[derive(Parser, Debug)]
#[grammar = "frontends/pest/kicad.pest"]
pub struct KicadParser;

/// Represents a `KiCad` component instance
#[derive(Debug, Clone)]
struct KicadComponent {
    reference: String,
    value: String,
    pins: HashMap<String, String>, // pin_number -> net_name
}

/// Represents a `KiCad` net
#[derive(Debug, Clone)]
struct KicadNet {
    name: String,
    nodes: Vec<(String, String)>, // (reference, pin_number)
}

/// Represents a global label - connects nets across all sheets
#[derive(Debug, Clone)]
struct KicadGlobalLabel {
    name: String,
    shape: String, // input, output, bidirectional, tri_state, passive
}

/// Represents a hierarchical label - connects parent to child sheet
#[derive(Debug, Clone)]
struct KicadHierarchicalLabel {
    name: String,
    shape: String,
}

/// Represents a sheet pin in a hierarchical sheet
#[derive(Debug, Clone)]
struct KicadSheetPin {
    name: String,
    electrical_type: String,
}

/// Represents a hierarchical sheet - references a child schematic
#[derive(Debug, Clone)]
struct KicadHierarchicalSheet {
    name: String,
    file: String,
    pins: Vec<KicadSheetPin>,
}

/// Represents a power flag (power/net tie connection)
#[derive(Debug, Clone)]
struct KicadPowerFlag {
    position: Option<(Numeric, Numeric)>,
    label: Option<String>,
}

/// Represents a no-connect marker (intentionally unconnected pin)
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct KicadNoConnect {
    component_ref: String,
    pin: String,
}

/// Parsed `KiCad` schematic data
#[derive(Debug, Default)]
struct KicadSchematic {
    components: Vec<KicadComponent>,
    nets: Vec<KicadNet>,
    spice_directives: Vec<String>,
    simulation_commands: Vec<SimulationCommand>,
    global_labels: Vec<KicadGlobalLabel>,
    hierarchical_labels: Vec<KicadHierarchicalLabel>,
    hierarchical_sheets: Vec<KicadHierarchicalSheet>,
    power_flags: Vec<KicadPowerFlag>,
    no_connects: HashSet<KicadNoConnect>,
}

#[derive(Default)]
pub struct KicadFrontend {
    pth: String,
}

impl KicadFrontend {
    pub const fn new() -> Self {
        Self { pth: String::new() }
    }

    pub fn try_new_from_path(path: String) -> Result<Self, FrontendError> {
        if !path.ends_with(".kicad_sch") {
            return Err(FrontendError::ParseError(format!(
                "Expected .kicad_sch file, got: {path}"
            )));
        }

        if !std::path::Path::new(&path).exists() {
            return Err(FrontendError::FileReadError(format!(
                "File not found: {path}"
            )));
        }

        Ok(Self { pth: path })
    }

    fn parse_schematic(&self) -> Result<KicadSchematic, FrontendError> {
        let mut content = String::new();
        File::open(&self.pth)?.read_to_string(&mut content)?;

        let parse_result = KicadParser::parse(Rule::KICAD_SCH, &content)
            .map_err(|e| FrontendError::PestError(e.to_string()))?
            .next()
            .ok_or_else(|| FrontendError::ParseError("Empty or invalid KiCad schematic".into()))?;

        // Helper to extract inner item from sch_item wrapper
        fn extract_item(section: Pair<Rule>) -> Option<Pair<Rule>> {
            if section.as_rule() == Rule::sch_item {
                section.into_inner().next()
            } else {
                Some(section)
            }
        }

        // Partition sections by rule type
        let (symbols, others): (Vec<_>, Vec<_>) = parse_result
            .into_inner()
            .filter_map(extract_item)
            .partition(|item| item.as_rule() == Rule::symbol);

        let (nets, others): (Vec<_>, Vec<_>) = others
            .into_iter()
            .partition(|item| item.as_rule() == Rule::net);

        let (spice_directives, others): (Vec<_>, Vec<_>) = others
            .into_iter()
            .partition(|item| item.as_rule() == Rule::spice_directive);

        let (global_labels, others): (Vec<_>, Vec<_>) = others
            .into_iter()
            .partition(|item| item.as_rule() == Rule::global_label);

        let (hierarchical_labels, others): (Vec<_>, Vec<_>) = others
            .into_iter()
            .partition(|item| item.as_rule() == Rule::hierarchical_label);

        let (sheets, others): (Vec<_>, Vec<_>) = others
            .into_iter()
            .partition(|item| item.as_rule() == Rule::sheet);

        let (power_flags, others): (Vec<_>, Vec<_>) = others
            .into_iter()
            .partition(|item| item.as_rule() == Rule::power_flag);

        let (no_connects, _): (Vec<_>, Vec<_>) = others
            .into_iter()
            .partition(|item| item.as_rule() == Rule::no_connect);

        // Parse each section type
        let components: Result<Vec<_>, _> = symbols
            .into_iter()
            .map(|item| self.parse_symbol(item))
            .collect();

        let nets: Result<Vec<_>, _> = nets.into_iter().map(|item| self.parse_net(item)).collect();

        let parsed_directives: Result<Vec<_>, _> = spice_directives
            .into_iter()
            .map(|item| self.parse_spice_directive(item))
            .collect();

        let global_labels: Result<Vec<_>, _> = global_labels
            .into_iter()
            .map(|item| self.parse_global_label(item))
            .collect();

        let hierarchical_labels: Result<Vec<_>, _> = hierarchical_labels
            .into_iter()
            .map(|item| self.parse_hierarchical_label(item))
            .collect();

        let sheets: Result<Vec<_>, _> = sheets
            .into_iter()
            .map(|item| self.parse_sheet(item))
            .collect();

        let power_flags: Result<Vec<_>, _> = power_flags
            .into_iter()
            .map(|item| self.parse_power_flag(item))
            .collect();

        let no_connects: Result<Vec<_>, _> = no_connects
            .into_iter()
            .map(|item| self.parse_no_connect(item))
            .collect();

        let parsed_directives = parsed_directives?;
        let spice_directives: Vec<_> = parsed_directives.iter().map(|(s, _)| s.clone()).collect();
        let simulation_commands: Vec<_> = parsed_directives
            .into_iter()
            .filter_map(|(_, cmd)| cmd)
            .collect();

        Ok(KicadSchematic {
            components: components?,
            nets: nets?,
            spice_directives,
            simulation_commands,
            global_labels: global_labels?,
            hierarchical_labels: hierarchical_labels?,
            hierarchical_sheets: sheets?,
            power_flags: power_flags?,
            no_connects: no_connects?.into_iter().flatten().collect(),
        })
    }

    fn parse_symbol(&self, symbol: Pair<Rule>) -> Result<KicadComponent, FrontendError> {
        let children: Vec<_> = symbol.into_inner().collect();

        // Collect all properties
        let props: Vec<_> = children
            .iter()
            .filter(|child| child.as_rule() == Rule::property)
            .filter_map(|child| {
                let inner: Vec<_> = child.clone().into_inner().collect();
                if inner.len() >= 2 {
                    let key = inner[0].as_str().trim_matches('"').to_string();
                    let val = inner[1].as_str().trim_matches('"').to_string();
                    Some((key, val))
                } else {
                    None
                }
            })
            .collect();

        let reference = props
            .iter()
            .find(|(k, _)| k == "Reference")
            .map(|(_, v)| v.clone())
            .unwrap_or_default();

        let value = props
            .iter()
            .find(|(k, _)| k == "Value")
            .map(|(_, v)| v.clone())
            .unwrap_or_default();

        // Extract pins
        let pins: HashMap<String, String> = children
            .into_iter()
            .filter(|child| child.as_rule() == Rule::pin)
            .filter_map(|child| {
                let pin_parts: Vec<_> = child.into_inner().collect();
                if pin_parts.is_empty() {
                    return None;
                }
                let pin_number = pin_parts[0].as_str().trim_matches('"').to_string();
                pin_parts
                    .into_iter()
                    .skip(1)
                    .filter(|pin_child| pin_child.as_rule() == Rule::net)
                    .find_map(|pin_child| {
                        pin_child
                            .into_inner()
                            .next()
                            .map(|n| n.as_str().trim_matches('"').to_string())
                    })
                    .map(|net_name| (pin_number, net_name))
            })
            .collect();

        Ok(KicadComponent {
            reference,
            value,
            pins,
        })
    }

    fn parse_net(&self, net: Pair<Rule>) -> Result<KicadNet, FrontendError> {
        let children: Vec<_> = net.into_inner().collect();

        // Extract net name
        let net_name = children
            .iter()
            .find(|child| child.as_rule() == Rule::name)
            .and_then(|child| child.clone().into_inner().next())
            .map(|n| n.as_str().trim_matches('"').to_string())
            .unwrap_or_default();

        // Extract nodes
        let nodes: Vec<(String, String)> = children
            .iter()
            .filter(|child| child.as_rule() == Rule::node)
            .filter_map(|child| {
                let node_children: Vec<_> = child.clone().into_inner().collect();
                let node_ref = node_children
                    .iter()
                    .find(|c| c.as_rule() == Rule::comp_ref)
                    .and_then(|c| c.clone().into_inner().next())
                    .map(|r| r.as_str().trim_matches('"').to_string())
                    .unwrap_or_default();

                let node_pin = node_children
                    .iter()
                    .find(|c| c.as_rule() == Rule::pin)
                    .and_then(|c| c.clone().into_inner().next())
                    .map(|p| p.as_str().trim_matches('"').to_string())
                    .unwrap_or_default();

                if node_ref.is_empty() {
                    None
                } else {
                    Some((node_ref, node_pin))
                }
            })
            .collect();

        Ok(KicadNet {
            name: net_name,
            nodes,
        })
    }

    fn parse_global_label(
        &self,
        global_label: Pair<Rule>,
    ) -> Result<KicadGlobalLabel, FrontendError> {
        let children: Vec<_> = global_label.into_inner().collect();

        let name = children
            .iter()
            .find(|child| child.as_rule() == Rule::STRING)
            .map(|child| child.as_str().trim_matches('"').to_string())
            .unwrap_or_default();

        let shape = children
            .iter()
            .find(|child| child.as_rule() == Rule::shape)
            .and_then(|child| child.clone().into_inner().next())
            .map(|inner| inner.as_str().to_string())
            .unwrap_or_else(|| "passive".to_string());

        Ok(KicadGlobalLabel { name, shape })
    }

    fn parse_hierarchical_label(
        &self,
        hier_label: Pair<Rule>,
    ) -> Result<KicadHierarchicalLabel, FrontendError> {
        let children: Vec<_> = hier_label.into_inner().collect();

        let name = children
            .iter()
            .find(|child| child.as_rule() == Rule::STRING)
            .map(|child| child.as_str().trim_matches('"').to_string())
            .unwrap_or_default();

        let shape = children
            .iter()
            .find(|child| child.as_rule() == Rule::shape)
            .and_then(|child| child.clone().into_inner().next())
            .map(|inner| inner.as_str().to_string())
            .unwrap_or_else(|| "passive".to_string());

        Ok(KicadHierarchicalLabel { name, shape })
    }

    fn parse_sheet(&self, sheet: Pair<Rule>) -> Result<KicadHierarchicalSheet, FrontendError> {
        let children: Vec<_> = sheet.into_inner().collect();

        // Extract properties
        let props: Vec<_> = children
            .iter()
            .filter(|child| child.as_rule() == Rule::sheet_property)
            .filter_map(|child| {
                let inner: Vec<_> = child.clone().into_inner().collect();
                if inner.len() >= 2 {
                    let key = inner[0].as_str().trim_matches('"').to_string();
                    let val = inner[1].as_str().trim_matches('"').to_string();
                    Some((key, val))
                } else {
                    None
                }
            })
            .collect();

        let name = props
            .iter()
            .find(|(k, _)| k == "Sheetname")
            .map(|(_, v)| v.clone())
            .unwrap_or_default();

        let file = props
            .iter()
            .find(|(k, _)| k == "Sheetfile")
            .map(|(_, v)| v.clone())
            .unwrap_or_default();

        // Extract pins
        let pins: Vec<KicadSheetPin> = children
            .into_iter()
            .filter(|child| matches!(child.as_rule(), Rule::sheet_pin | Rule::pin))
            .filter_map(|child| {
                let pin_parts: Vec<_> = child.into_inner().collect();
                if pin_parts.len() >= 2 {
                    let pin_name = pin_parts[0].as_str().trim_matches('"').to_string();
                    let elec_type = pin_parts[1].as_str().to_string();
                    Some(KicadSheetPin {
                        name: pin_name,
                        electrical_type: elec_type,
                    })
                } else {
                    None
                }
            })
            .collect();

        Ok(KicadHierarchicalSheet { name, file, pins })
    }

    fn parse_spice_directive(
        &self,
        directive: Pair<Rule>,
    ) -> Result<(String, Option<SimulationCommand>), FrontendError> {
        // Extract the directive string from the property value
        let directive_parts: Vec<_> = directive.into_inner().collect();
        let directive_str = directive_parts
            .get(1)
            .map(|p| p.as_str().trim_matches('"'))
            .unwrap_or("")
            .to_string();

        let command = Self::parse_spice_command(&directive_str).ok();

        Ok((directive_str, command))
    }

    /// Parse a power flag (power/net tie connection)
    fn parse_power_flag(&self, power_flag: Pair<Rule>) -> Result<KicadPowerFlag, FrontendError> {
        let children: Vec<_> = power_flag.into_inner().collect();

        // Extract position from 'at' rule
        let position = children
            .iter()
            .find(|child| child.as_rule() == Rule::at)
            .and_then(|child| {
                let coords: Vec<_> = child.clone().into_inner().collect();
                if coords.len() >= 2 {
                    let x = coords[0].as_str().parse::<Numeric>().unwrap_or(0.0);
                    let y = coords[1].as_str().parse::<Numeric>().unwrap_or(0.0);
                    Some((x, y))
                } else {
                    None
                }
            });

        // Extract label from global_label_ref or label rule
        let label = children
            .iter()
            .filter(|child| matches!(child.as_rule(), Rule::global_label_ref | Rule::label))
            .find_map(|child| {
                child
                    .clone()
                    .into_inner()
                    .filter(|inner| inner.as_rule() == Rule::STRING)
                    .next()
                    .map(|inner| inner.as_str().trim_matches('"').to_string())
            });

        Ok(KicadPowerFlag { position, label })
    }

    /// Parse a no-connect marker (intentionally unconnected pin)
    fn parse_no_connect(
        &self,
        no_connect: Pair<Rule>,
    ) -> Result<Option<KicadNoConnect>, FrontendError> {
        let children: Vec<_> = no_connect.into_inner().collect();

        // Extract component_ref and pin from no_connect_pin rule
        let no_connect_data = children
            .iter()
            .filter(|child| child.as_rule() == Rule::no_connect_pin)
            .find_map(|child| {
                let inner_children: Vec<_> = child.clone().into_inner().collect();
                let component_ref = inner_children
                    .iter()
                    .find(|c| c.as_rule() == Rule::comp_ref)
                    .and_then(|c| c.clone().into_inner().next())
                    .map(|r| r.as_str().trim_matches('"').to_string());

                let pin = inner_children
                    .iter()
                    .filter(|c| c.as_rule() == Rule::pin)
                    .find_map(|c| c.clone().into_inner().next())
                    .map(|p| p.as_str().trim_matches('"').to_string());

                component_ref.zip(pin)
            });

        Ok(no_connect_data.map(|(component_ref, pin)| KicadNoConnect { component_ref, pin }))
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
                    Err(FrontendError::ParseError(
                        ".tran requires at least 2 parameters".into(),
                    ))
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
                    Err(FrontendError::ParseError(
                        ".dc requires 4 parameters".into(),
                    ))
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
                    Err(FrontendError::ParseError(
                        ".ac requires 4 parameters".into(),
                    ))
                }
            }
            _ => Err(FrontendError::ParseError(format!(
                "Unknown SPICE command: {}",
                parts[0]
            ))),
        }
    }

    fn build_net_map(schematic: &KicadSchematic) -> HashMap<String, String> {
        // Build entries from nets
        let net_entries: Vec<_> = schematic
            .nets
            .iter()
            .flat_map(|net| {
                net.nodes.iter().map(move |(ref_name, pin_num)| {
                    let key = format!("{ref_name}.{pin_num}");
                    // CHECK: if this net is a global label and log its shape for debugging
                    if Self::is_global_label(&net.name, &schematic.global_labels) {
                        let shape = schematic
                            .global_labels
                            .iter()
                            .find(|gl| gl.name == net.name)
                            .map(|gl| gl.shape.as_str())
                            .unwrap_or("passive");
                        trace!("Global net '{}' with shape '{}'", net.name, shape);
                    }
                    (key, net.name.clone())
                })
            })
            .collect();

        // Build entries from components (only if not already in net_entries)
        let comp_entries: Vec<_> = schematic
            .components
            .iter()
            .flat_map(|comp| {
                comp.pins.iter().map(|(pin_num, net_name)| {
                    let key = format!("{}.{}", comp.reference, pin_num);
                    (key, net_name.clone())
                })
            })
            .collect();

        // Build entries from power flags
        let power_entries: Vec<_> = schematic
            .power_flags
            .iter()
            .filter_map(|power_flag| {
                power_flag.label.as_ref().map(|label| {
                    // Power flags create implicit connections to global nets
                    // The position is used for UI rendering, but the label defines the net
                    if let Some(pos) = power_flag.position {
                        trace!(
                            "Power flag at ({}, {}) connected to global net: {}",
                            pos.0, pos.1, label
                        );
                    } else {
                        trace!("Power flag connected to global net: {}", label);
                    }
                    (format!("PWR_{label}"), label.clone())
                })
            })
            .collect();

        // Log hierarchical sheet information for debugging
        // Full hierarchical support would recursively load child schematics here
        schematic.hierarchical_sheets.iter().for_each(|sheet| {
            trace!(
                "Hierarchical sheet '{}': file='{}', pins={}",
                sheet.name,
                sheet.file,
                sheet.pins.len()
            );
            sheet.pins.iter().for_each(|pin| {
                trace!(
                    "  Sheet pin '{}' with electrical type '{}'",
                    pin.name, pin.electrical_type
                );
            });
        });

        // Log hierarchical labels for debugging
        schematic.hierarchical_labels.iter().for_each(|hier_label| {
            trace!(
                "Hierarchical label '{}' with shape '{}'",
                hier_label.name, hier_label.shape
            );
        });

        // Combine all entries, with nets taking precedence, then components, then power flags
        net_entries
            .into_iter()
            .chain(comp_entries)
            .chain(power_entries)
            .collect()
    }

    /// CHECK: if a net name corresponds to a global label
    fn is_global_label(net_name: &str, global_labels: &[KicadGlobalLabel]) -> bool {
        global_labels.iter().any(|gl| gl.name == net_name)
    }

    pub fn parse_value(value: &str) -> Result<Numeric, FrontendError> {
        let value = value.trim();
        if let Ok(val) = value.parse::<Numeric>() {
            return Ok(val);
        }

        const SUFFIXES: &[(&str, Numeric)] = &[
            ("meg", 1e6),
            ("k", 1e3),
            ("m", 1e-3),
            ("u", 1e-6),
            ("µ", 1e-6),
            ("n", 1e-9),
            ("p", 1e-12),
            ("f", 1e-15),
            ("g", 1e9),
            ("t", 1e12),
        ];

        let parsed = SUFFIXES.iter().find_map(|&(suffix, multiplier)| {
            value
                .strip_suffix(suffix)
                .and_then(|num_str| num_str.parse::<Numeric>().ok())
                .map(|num| num * multiplier)
        });

        parsed
            .or_else(|| value.parse::<Numeric>().ok())
            .ok_or_else(|| FrontendError::ParseError(format!("Invalid value: {value}")))
    }

    /// Parse BJT model parameters from value string
    /// Supports: "Q2N2222" (model name) or "beta=100,is=1e-14,n=1" (parameters)
    fn parse_bjt_model(value: &str) -> Bjt0Options {
        if !value.contains('=') {
            return Bjt0Options::default();
        }

        let params: Vec<_> = value
            .split(',')
            .filter_map(|part| {
                let parts: Vec<_> = part.split('=').collect();
                if parts.len() == 2 {
                    let key = parts[0].trim().to_lowercase();
                    let val = parts[1].trim().parse::<Numeric>().ok()?;
                    Some((key, val))
                } else {
                    None
                }
            })
            .collect();

        let is_val = params
            .iter()
            .find(|(k, _)| k == "is")
            .map(|(_, v)| *v)
            .unwrap_or(1e-14);

        let n_val = params
            .iter()
            .find(|(k, _)| k == "n")
            .map(|(_, v)| *v)
            .unwrap_or(1.0);

        let beta_val = params
            .iter()
            .find(|(k, _)| matches!(k.as_str(), "beta" | "bf"))
            .map(|(_, v)| *v)
            .unwrap_or(100.0);

        Bjt0Options {
            is: is_val,
            n: n_val,
            beta: beta_val,
        }
    }

    /// Parse MOSFET model parameters from value string
    /// Supports: "IRF540" (model name) or "kp=118e-6,vt0=0.43" (parameters)
    fn parse_mosfet_model(value: &str) -> crate::models::mosfet::Mos0Options {
        if !value.contains('=') {
            return crate::models::mosfet::Mos0Options::default();
        }

        let params: Vec<_> = value
            .split(',')
            .filter_map(|part| {
                let parts: Vec<_> = part.split('=').collect();
                if parts.len() == 2 {
                    let key = parts[0].trim().to_lowercase();
                    let val = parts[1].trim().parse::<Numeric>().ok()?;
                    Some((key, val))
                } else {
                    None
                }
            })
            .collect();

        let kp_val = params
            .iter()
            .find(|(k, _)| k == "kp")
            .map(|(_, v)| *v)
            .unwrap_or(118e-6);

        let vt0_val = params
            .iter()
            .find(|(k, _)| matches!(k.as_str(), "vt0" | "vto" | "vt"))
            .map(|(_, v)| *v)
            .unwrap_or(0.43);

        crate::models::mosfet::Mos0Options::new(kp_val, vt0_val)
    }

    fn get_node_name(ref_name: &str, pin: &str, net_map: &HashMap<String, String>) -> String {
        let key = format!("{ref_name}.{pin}");
        net_map
            .get(&key)
            .cloned()
            .unwrap_or_else(|| format!("N_{ref_name}_{pin}"))
    }

    /// CHECK: if a component pin is marked as no-connect
    fn is_no_connect(
        component_ref: &str,
        pin: &str,
        no_connects: &HashSet<KicadNoConnect>,
    ) -> bool {
        no_connects.contains(&KicadNoConnect {
            component_ref: component_ref.to_string(),
            pin: pin.to_string(),
        })
    }

    /// Process a single component, updating state mutably
    /// This is called from the functional fold in `simulation()`
    fn process_component(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        no_connects: &HashSet<KicadNoConnect>,
        elements: &mut Vec<Element>,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        let prefix = comp.reference.chars().next().unwrap_or('X');

        match prefix {
            'R' => Self::process_resistor(
                comp,
                net_map,
                no_connects,
                elements,
                variables,
                var_map,
                node_idx,
            ),
            'C' => Self::process_capacitor(
                comp,
                net_map,
                no_connects,
                elements,
                variables,
                var_map,
                node_idx,
            ),
            'L' => Self::process_inductor(
                comp,
                net_map,
                no_connects,
                elements,
                variables,
                var_map,
                node_idx,
            ),
            'V' => Self::process_vsource(comp, net_map, elements, variables, var_map, node_idx),
            'I' => Self::process_isource(comp, net_map, elements, variables, var_map, node_idx),
            'Q' => Self::process_bjt(comp, net_map, elements, variables, var_map, node_idx),
            'M' => Self::process_mosfet(comp, net_map, elements, variables, var_map, node_idx),
            'E' => Self::process_vcvs(comp, net_map, elements, variables, var_map, node_idx),
            'G' => Self::process_vccs(comp, net_map, elements, variables, var_map, node_idx),
            'F' => Self::process_cccs(comp, net_map, elements, variables, var_map, node_idx),
            'H' => Self::process_ccvs(comp, net_map, elements, variables, var_map, node_idx),
            '#' => {
                trace!(
                    "Recognized power symbol: {} (value: {})",
                    comp.reference, comp.value
                );
                Ok(())
            }
            _ => {
                trace!("Skipping unsupported component: {}", comp.reference);
                Ok(())
            }
        }
    }

    fn process_resistor(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        no_connects: &HashSet<KicadNoConnect>,
        elements: &mut Vec<Element>,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        if Self::is_no_connect(&comp.reference, "1", no_connects)
            && Self::is_no_connect(&comp.reference, "2", no_connects)
        {
            trace!(
                "Skipping resistor {} with all pins no-connect",
                comp.reference
            );
            return Ok(());
        }

        let node_plus_name = Self::get_node_name(&comp.reference, "1", net_map);
        let node_minus_name = Self::get_node_name(&comp.reference, "2", net_map);
        let resistance = Self::parse_value(&comp.value)?;

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (node_plus, node_minus) = builder.get_or_create_pair(
            &node_plus_name,
            &node_minus_name,
            Unit::Volt,
            var_map,
            variables,
        );
        *node_idx = builder.next_index();

        elements.push(Element::Resistor(ResistorBundle::new(
            comp.reference.clone().into(),
            node_plus,
            node_minus,
            resistance,
        )));
        Ok(())
    }

    fn process_capacitor(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        no_connects: &HashSet<KicadNoConnect>,
        elements: &mut Vec<Element>,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        if Self::is_no_connect(&comp.reference, "1", no_connects)
            && Self::is_no_connect(&comp.reference, "2", no_connects)
        {
            trace!(
                "Skipping capacitor {} with all pins no-connect",
                comp.reference
            );
            return Ok(());
        }

        let node_plus_name = Self::get_node_name(&comp.reference, "1", net_map);
        let node_minus_name = Self::get_node_name(&comp.reference, "2", net_map);
        let capacitance = Self::parse_value(&comp.value)?;

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (node_plus, node_minus) = builder.get_or_create_pair(
            &node_plus_name,
            &node_minus_name,
            Unit::Volt,
            var_map,
            variables,
        );
        *node_idx = builder.next_index();

        elements.push(Element::Capacitor(CapacitorBundle::new(
            comp.reference.clone().into(),
            node_plus,
            node_minus,
            capacitance,
        )));
        Ok(())
    }

    fn process_inductor(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        no_connects: &HashSet<KicadNoConnect>,
        elements: &mut Vec<Element>,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        if Self::is_no_connect(&comp.reference, "1", no_connects)
            && Self::is_no_connect(&comp.reference, "2", no_connects)
        {
            trace!(
                "Skipping inductor {} with all pins no-connect",
                comp.reference
            );
            return Ok(());
        }

        let node_plus_name = Self::get_node_name(&comp.reference, "1", net_map);
        let node_minus_name = Self::get_node_name(&comp.reference, "2", net_map);
        let inductance = Self::parse_value(&comp.value)?;

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (node_plus, node_minus) = builder.get_or_create_pair(
            &node_plus_name,
            &node_minus_name,
            Unit::Volt,
            var_map,
            variables,
        );
        *node_idx = builder.next_index();

        elements.push(Element::Inductor(InductorBundle::new(
            comp.reference.clone().into(),
            node_plus,
            node_minus,
            inductance,
        )));
        Ok(())
    }

    fn process_vsource(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        elements: &mut Vec<Element>,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        let node_plus_name = Self::get_node_name(&comp.reference, "1", net_map);
        let node_minus_name = Self::get_node_name(&comp.reference, "2", net_map);
        let voltage = Self::parse_value(&comp.value)?;

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (node_plus, node_minus) = builder.get_or_create_pair(
            &node_plus_name,
            &node_minus_name,
            Unit::Volt,
            var_map,
            variables,
        );
        let branch_var = builder.create_branch(&comp.reference, Unit::Ampere, var_map, variables);
        *node_idx = builder.next_index();

        elements.push(Element::VSource(VSourceBundle::new(
            comp.reference.clone().into(),
            branch_var,
            node_plus,
            node_minus,
            voltage,
            None,
        )));
        Ok(())
    }

    fn process_isource(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        elements: &mut Vec<Element>,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        let node_plus_name = Self::get_node_name(&comp.reference, "1", net_map);
        let node_minus_name = Self::get_node_name(&comp.reference, "2", net_map);
        let current = Self::parse_value(&comp.value)?;

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (node_plus, node_minus) = builder.get_or_create_pair(
            &node_plus_name,
            &node_minus_name,
            Unit::Volt,
            var_map,
            variables,
        );
        *node_idx = builder.next_index();

        elements.push(Element::ISource(ISourceBundle::new(
            comp.reference.clone().into(),
            node_plus,
            node_minus,
            current,
        )));
        Ok(())
    }

    fn process_bjt(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        elements: &mut Vec<Element>,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        let collector_name = Self::get_node_name(&comp.reference, "1", net_map);
        let base_name = Self::get_node_name(&comp.reference, "2", net_map);
        let emitter_name = Self::get_node_name(&comp.reference, "3", net_map);

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (collector, base, emitter) = builder.get_or_create_triple(
            &collector_name,
            &base_name,
            &emitter_name,
            Unit::Volt,
            var_map,
            variables,
        );
        *node_idx = builder.next_index();

        let bjt_options = Self::parse_bjt_model(&comp.value);

        elements.push(Element::Bjt0(Bjt0Bundle::new(
            comp.reference.clone().into(),
            base,
            collector,
            emitter,
            Some(bjt_options),
        )));
        Ok(())
    }

    fn process_mosfet(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        elements: &mut Vec<Element>,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        let drain_name = Self::get_node_name(&comp.reference, "1", net_map);
        let gate_name = Self::get_node_name(&comp.reference, "2", net_map);
        let source_name = Self::get_node_name(&comp.reference, "3", net_map);

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (drain, gate, source) = builder.get_or_create_triple(
            &drain_name,
            &gate_name,
            &source_name,
            Unit::Volt,
            var_map,
            variables,
        );
        *node_idx = builder.next_index();

        let mosfet_options = Self::parse_mosfet_model(&comp.value);

        elements.push(Element::Mos0(Mos0Bundle::new(
            comp.reference.clone().into(),
            gate,
            drain,
            source,
            Some(mosfet_options),
        )));
        Ok(())
    }

    fn process_vcvs(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        elements: &mut Vec<Element>,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        let out_plus_name = Self::get_node_name(&comp.reference, "1", net_map);
        let out_minus_name = Self::get_node_name(&comp.reference, "2", net_map);
        let ctrl_plus_name = Self::get_node_name(&comp.reference, "3", net_map);
        let ctrl_minus_name = Self::get_node_name(&comp.reference, "4", net_map);

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (out_plus, out_minus, ctrl_plus, ctrl_minus) = builder.get_or_create_quad(
            [
                &out_plus_name,
                &out_minus_name,
                &ctrl_plus_name,
                &ctrl_minus_name,
            ],
            Unit::Volt,
            var_map,
            variables,
        );
        *node_idx = builder.next_index();

        let gain = Self::parse_value(&comp.value).unwrap_or(1.0);

        let branch_var = builder.create_branch(&comp.reference, Unit::Ampere, var_map, variables);
        *node_idx = builder.next_index();
        elements.push(Element::VCVS(VCVSBundle::new(
            comp.reference.clone().into(),
            branch_var,
            out_plus,
            out_minus,
            ctrl_plus,
            ctrl_minus,
            Some(VCVSOptions { gain }),
        )));
        Ok(())
    }

    fn process_vccs(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        elements: &mut Vec<Element>,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        let out_plus_name = Self::get_node_name(&comp.reference, "1", net_map);
        let out_minus_name = Self::get_node_name(&comp.reference, "2", net_map);
        let ctrl_plus_name = Self::get_node_name(&comp.reference, "3", net_map);
        let ctrl_minus_name = Self::get_node_name(&comp.reference, "4", net_map);

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (out_plus, out_minus, ctrl_plus, ctrl_minus) = builder.get_or_create_quad(
            [
                &out_plus_name,
                &out_minus_name,
                &ctrl_plus_name,
                &ctrl_minus_name,
            ],
            Unit::Volt,
            var_map,
            variables,
        );
        *node_idx = builder.next_index();

        let transconductance = Self::parse_value(&comp.value).unwrap_or(1.0);

        elements.push(Element::VCCS(VCCSBundle::new(
            comp.reference.clone().into(),
            out_plus,
            out_minus,
            ctrl_plus,
            ctrl_minus,
            Some(VCCSOptions { transconductance }),
        )));
        Ok(())
    }

    fn process_cccs(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        elements: &mut Vec<Element>,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        let out_plus_name = Self::get_node_name(&comp.reference, "1", net_map);
        let out_minus_name = Self::get_node_name(&comp.reference, "2", net_map);

        let ctrl_source_ref = comp
            .pins
            .get("3")
            .cloned()
            .unwrap_or_else(|| format!("N-ctrl-{}", comp.reference));

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (out_plus, out_minus, controlling_branch) = builder.get_or_create_controlled_source(
            &out_plus_name,
            &out_minus_name,
            &ctrl_source_ref,
            var_map,
            variables,
        );
        *node_idx = builder.next_index();

        let gain = Self::parse_value(&comp.value).unwrap_or(1.0);

        elements.push(Element::CCCS(CCCSBundle::new(
            comp.reference.clone().into(),
            out_plus,
            out_minus,
            Some(controlling_branch),
            Some(CCCSOptions { gain }),
        )));
        Ok(())
    }

    fn process_ccvs(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        elements: &mut Vec<Element>,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        let out_plus_name = Self::get_node_name(&comp.reference, "1", net_map);
        let out_minus_name = Self::get_node_name(&comp.reference, "2", net_map);

        let ctrl_source_ref = comp
            .pins
            .get("3")
            .cloned()
            .unwrap_or_else(|| format!("N-ctrl-{}", comp.reference));

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (out_plus, out_minus) = builder.get_or_create_pair(
            &out_plus_name,
            &out_minus_name,
            Unit::Volt,
            var_map,
            variables,
        );
        let _ccvs_branch = builder.create_branch(&comp.reference, Unit::Ampere, var_map, variables);
        let controlling_branch =
            builder.create_branch(&ctrl_source_ref, Unit::Ampere, var_map, variables);
        *node_idx = builder.next_index();

        let gain = Self::parse_value(&comp.value).unwrap_or(1.0);

        elements.push(Element::CCVS(CCVSBundle::new(
            comp.reference.clone().into(),
            out_plus,
            out_minus,
            Some(controlling_branch),
            Some(CCVSOptions { gain }),
        )));

        Ok(())
    }
}

impl Frontend for KicadFrontend {
    /// Transform `KiCad` schematic file into Simulation
    ///
    /// # Transformation Pipeline
    ///
    /// ```text
    /// File → Schematic → Components → Elements + Variables → Simulation
    /// ```
    fn simulation(&self) -> Result<Simulation, FrontendError> {
        trace!("Parsing KiCad schematic: {}", self.pth);

        // Stage 1: Parse schematic file
        let schematic = self.parse_schematic()?;

        // Stage 2: Build net map (net names → node names)
        let net_map = Self::build_net_map(&schematic);

        // Stage 3: Process components (components → elements + variables)
        let (elements, variables) = self.process_components(&schematic, &net_map)?;

        // Stage 4: Validate
        validate_unique_elements(&elements)?;

        // Stage 5: Extract commands (or default to .op)
        let commands = if !schematic.simulation_commands.is_empty() {
            schematic.simulation_commands
        } else {
            vec![SimulationCommand::Op]
        };

        trace!(
            "KiCad schematic parsed: {} elements, {} nodes",
            elements.len(),
            variables.len()
        );

        // Stage 6: Assemble simulation
        Ok(Simulation {
            commands,
            options: Vec::new(),
            elements,
            variables,
        })
    }
}

impl KicadFrontend {
    /// Process all components and extract elements and variables
    fn process_components(
        &self,
        schematic: &KicadSchematic,
        net_map: &HashMap<String, String>,
    ) -> Result<(Vec<Element>, Vec<Variable>), FrontendError> {
        schematic
            .components
            .iter()
            .try_fold(
                (Vec::new(), Vec::new(), HashMap::new(), 0usize),
                |(mut elements, mut variables, mut var_map, mut node_idx), comp| {
                    Self::process_component(
                        comp,
                        net_map,
                        &schematic.no_connects,
                        &mut elements,
                        &mut variables,
                        &mut var_map,
                        &mut node_idx,
                    )?;
                    Ok((elements, variables, var_map, node_idx))
                },
            )
            .map(|(elements, variables, _, _)| (elements, variables))
    }
}
