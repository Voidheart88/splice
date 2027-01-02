use super::types::*;
use super::*;
use crate::sim::commands::{ACMode, AcSweep};

#[derive(Parser, Debug)]
#[grammar = "frontends/pest/kicad.pest"]
pub struct KicadParser;

impl KicadFrontend {
    pub(super) fn parse_schematic(&self) -> Result<KicadSchematic, FrontendError> {
        let mut content = String::new();
        File::open(&self.pth)?.read_to_string(&mut content)?;

        let parse_result = KicadParser::parse(Rule::KICAD_SCH, &content)
            .map_err(|e| FrontendError::ParseError(e.to_string()))?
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
        let simulation_commands: Vec<_> = parsed_directives
            .into_iter()
            .filter_map(|(_, cmd)| cmd)
            .collect();

        Ok(KicadSchematic {
            components: components?,
            nets: nets?,
            simulation_commands,
            global_labels: global_labels?,
            hierarchical_labels: hierarchical_labels?,
            hierarchical_sheets: sheets?,
            power_flags: power_flags?,
            no_connects: no_connects?.into_iter().flatten().collect(),
        })
    }
    pub(super) fn extract_properties(&self, children: &[Pair<Rule>]) -> Vec<(String, String)> {
        Self::extract_key_values(children, Rule::property)
    }

    pub(super) fn extract_key_values(children: &[Pair<Rule>], rule: Rule) -> Vec<(String, String)> {
        children
            .iter()
            .filter(|child| child.as_rule() == rule)
            .filter_map(Self::key_value)
            .collect()
    }

    pub(super) fn key_value(child: &Pair<Rule>) -> Option<(String, String)> {
        let inner: Vec<_> = child.clone().into_inner().collect();
        if inner.len() < 2 {
            return None;
        }
        Some((
            inner[0].as_str().trim_matches('"').to_string(),
            inner[1].as_str().trim_matches('"').to_string(),
        ))
    }

    /// Find the first child matching `rule`, then the first inner string of that
    /// child, trimmed of surrounding quotes.
    pub(super) fn find_inner_str(children: &[Pair<Rule>], rule: Rule) -> Option<String> {
        children
            .iter()
            .find(|c| c.as_rule() == rule)
            .and_then(|c| c.clone().into_inner().next())
            .map(|n| n.as_str().trim_matches('"').to_string())
    }

    pub(super) fn extract_pin(&self, child: &Pair<Rule>) -> Option<(String, String)> {
        let pin_parts: Vec<_> = child.clone().into_inner().collect();
        if pin_parts.is_empty() {
            return None;
        }
        let pin_number = pin_parts[0].as_str().trim_matches('"').to_string();
        Self::find_inner_str(&pin_parts, Rule::net_pin).map(|net_name| (pin_number, net_name))
    }

    pub(super) fn extract_pins(&self, children: &[Pair<Rule>]) -> HashMap<String, String> {
        children
            .iter()
            .filter(|child| child.as_rule() == Rule::pin)
            .filter_map(|child| self.extract_pin(child))
            .collect()
    }

    pub(super) fn parse_symbol(&self, symbol: Pair<Rule>) -> Result<KicadComponent, FrontendError> {
        let children: Vec<_> = symbol.into_inner().collect();

        let props = self.extract_properties(&children);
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

        let pins = self.extract_pins(&children);

        Ok(KicadComponent {
            reference,
            value,
            pins,
        })
    }

    pub(super) fn parse_net(&self, net: Pair<Rule>) -> Result<KicadNet, FrontendError> {
        let children: Vec<_> = net.into_inner().collect();

        // Extract net name
        let net_name = Self::find_inner_str(&children, Rule::name).unwrap_or_default();

        // Extract nodes
        let nodes: Vec<(String, String)> = children
            .iter()
            .filter(|child| child.as_rule() == Rule::node)
            .filter_map(Self::parse_net_node)
            .collect();

        Ok(KicadNet {
            name: net_name,
            nodes,
        })
    }

    pub(super) fn parse_net_node(child: &Pair<Rule>) -> Option<(String, String)> {
        let node_children: Vec<_> = child.clone().into_inner().collect();
        let node_ref = Self::find_inner_str(&node_children, Rule::comp_ref).unwrap_or_default();
        if node_ref.is_empty() {
            return None;
        }
        let node_pin = Self::find_inner_str(&node_children, Rule::pin).unwrap_or_default();
        Some((node_ref, node_pin))
    }

    pub(super) fn parse_global_label(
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

    pub(super) fn parse_hierarchical_label(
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

    pub(super) fn parse_sheet(
        &self,
        sheet: Pair<Rule>,
    ) -> Result<KicadHierarchicalSheet, FrontendError> {
        let children: Vec<_> = sheet.into_inner().collect();

        // Extract properties
        let props = Self::extract_key_values(&children, Rule::sheet_property);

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
            .filter_map(Self::parse_sheet_pin)
            .collect();

        Ok(KicadHierarchicalSheet { name, file, pins })
    }

    pub(super) fn parse_sheet_pin(child: Pair<Rule>) -> Option<KicadSheetPin> {
        let pin_parts: Vec<_> = child.into_inner().collect();
        if pin_parts.len() < 2 {
            return None;
        }
        Some(KicadSheetPin {
            name: pin_parts[0].as_str().trim_matches('"').to_string(),
            electrical_type: pin_parts[1].as_str().to_string(),
        })
    }

    pub(super) fn parse_spice_directive(
        &self,
        directive: Pair<Rule>,
    ) -> Result<(String, Option<SimulationCommand>), FrontendError> {
        // Extract the directive string from the property value: the only
        // inner pair is the STRING that follows "SPICE_DIRECTIVE".
        let directive_str = directive
            .into_inner()
            .find(|p| p.as_rule() == Rule::STRING)
            .map(|p| p.as_str().trim_matches('"').to_string())
            .unwrap_or_default();

        let command = Self::parse_spice_command(&directive_str).ok();

        Ok((directive_str, command))
    }

    /// Parse a power flag (power/net tie connection)
    pub(super) fn parse_power_flag(
        &self,
        power_flag: Pair<Rule>,
    ) -> Result<KicadPowerFlag, FrontendError> {
        let children: Vec<_> = power_flag.into_inner().collect();

        // Extract position from 'at' rule
        let position = children
            .iter()
            .find(|child| child.as_rule() == Rule::at)
            .and_then(Self::parse_coords);

        // Extract label from global_label_ref or label rule
        let label = children
            .iter()
            .filter(|child| matches!(child.as_rule(), Rule::global_label_ref | Rule::label))
            .find_map(Self::find_string_child);

        Ok(KicadPowerFlag { position, label })
    }

    pub(super) fn find_string_child(child: &Pair<Rule>) -> Option<String> {
        child
            .clone()
            .into_inner()
            .find(|inner| inner.as_rule() == Rule::STRING)
            .map(|inner| inner.as_str().trim_matches('"').to_string())
    }

    pub(super) fn parse_coords(at: &Pair<Rule>) -> Option<(Numeric, Numeric)> {
        let coords: Vec<_> = at.clone().into_inner().collect();
        if coords.len() < 2 {
            return None;
        }
        let x = coords[0].as_str().parse::<Numeric>().unwrap_or(0.0);
        let y = coords[1].as_str().parse::<Numeric>().unwrap_or(0.0);
        Some((x, y))
    }

    /// Parse a no-connect marker (intentionally unconnected pin)
    pub(super) fn parse_no_connect(
        &self,
        no_connect: Pair<Rule>,
    ) -> Result<Option<KicadNoConnect>, FrontendError> {
        let children: Vec<_> = no_connect.into_inner().collect();

        // Extract component_ref and pin from no_connect_pin rule
        let no_connect_data = children
            .iter()
            .filter(|child| child.as_rule() == Rule::no_connect_pin)
            .find_map(Self::parse_no_connect_pin);

        Ok(no_connect_data.map(|(component_ref, pin)| KicadNoConnect { component_ref, pin }))
    }

    pub(super) fn parse_no_connect_pin(child: &Pair<Rule>) -> Option<(String, String)> {
        // The grammar produces two plain STRING children, in order:
        // (pin (ref "REF") (pin "NUM")).
        let mut strings = child
            .clone()
            .into_inner()
            .filter(|inner| inner.as_rule() == Rule::STRING);
        let component_ref = strings.next()?;
        let pin = strings.next()?;
        Some((
            component_ref.as_str().trim_matches('"').to_string(),
            pin.as_str().trim_matches('"').to_string(),
        ))
    }

    pub(super) fn parse_spice_command(directive: &str) -> Result<SimulationCommand, FrontendError> {
        let parts: Vec<&str> = directive.split_whitespace().collect();
        if parts.is_empty() {
            return Err(FrontendError::ParseError("Empty SPICE directive".into()));
        }

        match parts[0].to_lowercase().as_str() {
            ".op" => Ok(SimulationCommand::Op),
            ".tran" => Self::parse_tran_command(&parts),
            ".dc" => Self::parse_dc_command(&parts),
            ".ac" => Self::parse_ac_command(&parts),
            _ => Err(FrontendError::ParseError(format!(
                "Unknown SPICE command: {}",
                parts[0]
            ))),
        }
    }

    pub(super) fn parse_tran_command(parts: &[&str]) -> Result<SimulationCommand, FrontendError> {
        // Parse .tran parameters: .tran <tstep> <tstop>
        if parts.len() < 3 {
            return Err(FrontendError::ParseError(
                ".tran requires at least 2 parameters".into(),
            ));
        }
        let tstep = parts[1].parse::<Numeric>().unwrap_or(1e-6);
        let tstop = parts[2].parse::<Numeric>().unwrap_or(1e-3);
        Ok(SimulationCommand::Tran(tstep, tstop, false))
    }

    pub(super) fn parse_dc_command(parts: &[&str]) -> Result<SimulationCommand, FrontendError> {
        // Parse .dc parameters: .dc <src> <start> <stop> <step>
        if parts.len() < 5 {
            return Err(FrontendError::ParseError(
                ".dc requires 4 parameters".into(),
            ));
        }
        let src: Arc<str> = parts[1].into();
        let start = parts[2].parse::<Numeric>().unwrap_or(0.0);
        let stop = parts[3].parse::<Numeric>().unwrap_or(10.0);
        let step = parts[4].parse::<Numeric>().unwrap_or(1.0);
        Ok(SimulationCommand::Dc(src, start, stop, step, None))
    }

    pub(super) fn parse_ac_command(parts: &[&str]) -> Result<SimulationCommand, FrontendError> {
        // Parse .ac parameters: .ac <mode> <npoints> <fstart> <fstop>
        if parts.len() < 5 {
            return Err(FrontendError::ParseError(
                ".ac requires 4 parameters".into(),
            ));
        }
        let mode = match parts[1].to_lowercase().as_str() {
            "dec" => ACMode::Dec,
            "oct" => ACMode::Oct,
            _ => ACMode::Lin, // default to lin
        };
        let npoints = parts[2].parse::<usize>().unwrap_or(10);
        let fstart = parts[3].parse::<Numeric>().unwrap_or(1.0);
        let fstop = parts[4].parse::<Numeric>().unwrap_or(1e6);
        Ok(SimulationCommand::Ac(AcSweep::new(
            fstart, fstop, npoints, mode,
        )))
    }
    pub(super) fn build_net_map(schematic: &KicadSchematic) -> HashMap<String, String> {
        // Log hierarchical sheet information for debugging
        // Full hierarchical support would recursively load child schematics here
        schematic
            .hierarchical_sheets
            .iter()
            .for_each(Self::log_sheet);
        schematic
            .hierarchical_labels
            .iter()
            .for_each(Self::log_hierarchical_label);

        // Combine all entries, with nets taking precedence, then components, then power flags
        let net_entries = schematic
            .nets
            .iter()
            .flat_map(|net| Self::net_entries(schematic, net));
        let component_entries = schematic
            .components
            .iter()
            .flat_map(Self::component_entries);
        let power_flags = schematic
            .power_flags
            .iter()
            .filter_map(Self::power_flag_entry);
        net_entries
            .chain(component_entries)
            .chain(power_flags)
            .collect()
    }

    pub(super) fn log_sheet(sheet: &KicadHierarchicalSheet) {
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
    }

    pub(super) fn log_hierarchical_label(hier_label: &KicadHierarchicalLabel) {
        trace!(
            "Hierarchical label '{}' with shape '{}'",
            hier_label.name, hier_label.shape
        );
    }

    pub(super) fn net_entries(schematic: &KicadSchematic, net: &KicadNet) -> Vec<(String, String)> {
        if let Some(gl) = schematic
            .global_labels
            .iter()
            .find(|gl| gl.name == net.name)
        {
            trace!("Global net '{}' with shape '{}'", net.name, gl.shape);
        }
        net.nodes
            .iter()
            .map(|(ref_name, pin_num)| (format!("{ref_name}.{pin_num}"), net.name.clone()))
            .collect()
    }

    pub(super) fn component_entries(comp: &KicadComponent) -> Vec<(String, String)> {
        comp.pins
            .iter()
            .map(|(pin_num, net_name)| {
                (format!("{}.{}", comp.reference, pin_num), net_name.clone())
            })
            .collect()
    }

    pub(super) fn power_flag_entry(power_flag: &KicadPowerFlag) -> Option<(String, String)> {
        let label = power_flag.label.as_ref()?;
        // Power flags create implicit connections to global nets.
        // The position is used for UI rendering, but the label defines the net.
        if let Some(pos) = power_flag.position {
            trace!(
                "Power flag at ({}, {}) connected to global net: {}",
                pos.0, pos.1, label
            );
        } else {
            trace!("Power flag connected to global net: {}", label);
        }
        Some((format!("PWR_{label}"), label.clone()))
    }
}
