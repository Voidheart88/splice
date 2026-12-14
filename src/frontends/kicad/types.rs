use super::*;

#[derive(Debug, Clone)]
pub(super) struct KicadComponent {
    pub(super) reference: String,
    pub(super) value: String,
    pub(super) pins: HashMap<String, String>, // pin_number -> net_name
}

/// Represents a `KiCad` net
#[derive(Debug, Clone)]
pub(super) struct KicadNet {
    pub(super) name: String,
    pub(super) nodes: Vec<(String, String)>, // (reference, pin_number)
}

/// Represents a global label - connects nets across all sheets
#[derive(Debug, Clone)]
pub(super) struct KicadGlobalLabel {
    pub(super) name: String,
    pub(super) shape: String, // input, output, bidirectional, tri_state, passive
}

/// Represents a hierarchical label - connects parent to child sheet
#[derive(Debug, Clone)]
pub(super) struct KicadHierarchicalLabel {
    pub(super) name: String,
    pub(super) shape: String,
}

/// Represents a sheet pin in a hierarchical sheet
#[derive(Debug, Clone)]
pub(super) struct KicadSheetPin {
    pub(super) name: String,
    pub(super) electrical_type: String,
}

/// Represents a hierarchical sheet - references a child schematic
#[derive(Debug, Clone)]
pub(super) struct KicadHierarchicalSheet {
    pub(super) name: String,
    pub(super) file: String,
    pub(super) pins: Vec<KicadSheetPin>,
}

/// Represents a power flag (power/net tie connection)
#[derive(Debug, Clone)]
pub(super) struct KicadPowerFlag {
    pub(super) position: Option<(Numeric, Numeric)>,
    pub(super) label: Option<String>,
}

/// Represents a no-connect marker (intentionally unconnected pin)
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct KicadNoConnect {
    pub(super) component_ref: String,
    pub(super) pin: String,
}

/// Parsed `KiCad` schematic data
#[derive(Debug, Default)]
pub(super) struct KicadSchematic {
    pub(super) components: Vec<KicadComponent>,
    pub(super) nets: Vec<KicadNet>,
    /// Kept for future SPICE directive support
    #[allow(dead_code)]
    pub(super) spice_directives: Vec<String>,
    pub(super) simulation_commands: Vec<SimulationCommand>,
    pub(super) global_labels: Vec<KicadGlobalLabel>,
    pub(super) hierarchical_labels: Vec<KicadHierarchicalLabel>,
    pub(super) hierarchical_sheets: Vec<KicadHierarchicalSheet>,
    pub(super) power_flags: Vec<KicadPowerFlag>,
    pub(super) no_connects: HashSet<KicadNoConnect>,
}
