//! Splice Public API
//!
//! This module provides the minimal interface for running circuit simulations.
//! All other functionality is internal implementation detail.
//!
//! # Basic Usage
//!
//! ```no_run
//! use splice::api::{Schematic, SimOptions, simulate};
//! use splice::Element;
//!
//! // Create schematic
//! let mut schematic = Schematic::new();
//! schematic.add_element(Element::resistor("R1", "in", "out", 1000.0))?;
//! schematic.add_element(Element::capacitor("C1", "out", "gnd", 1e-6))?;
//!
//! // Configure simulation
//! let mut options = SimOptions::new();
//! options.op();  // Operating point analysis
//!
//! // Run simulation
//! let results = simulate(&schematic, &options)?;
//!
//! // Get results
//! println!("V(out) = {} V", results.voltage("out").unwrap_or(0.0));
//! # Ok::<(), splice::api::SimError>(())
//! ```

use crate::frontends;
use crate::sim;
use crate::sim::simulation_result::SimulationResults;
use crate::solver;
use num::Complex;
use std::sync::Arc;

// ============================================================================
// Schematic - Circuit Definition
// ============================================================================

/// A circuit schematic defining components and connectivity
///
/// # Example
///
/// ```no_run
/// use splice::api::Schematic;
/// use splice::Element;
///
/// let mut schematic = Schematic::new();
/// schematic.add_element(Element::resistor("R1", "in", "out", 1000.0))?;
/// schematic.add_element(Element::capacitor("C1", "out", "gnd", 1e-6))?;
/// # Ok::<(), splice::api::SchematicError>(())
/// ```
pub struct Schematic {
    /// Internal representation - not part of public API
    pub(crate) simulation: frontends::Simulation,
}

/// Schematic creation/modification errors
#[derive(Debug, Clone)]
pub enum SchematicError {
    DuplicateElement(String),
    InvalidNode(String),
    InvalidValue(String),
}

impl std::fmt::Display for SchematicError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateElement(name) => {
                write!(f, "Duplicate element: {}", name)
            }
            Self::InvalidNode(name) => write!(f, "Invalid node: {}", name),
            Self::InvalidValue(msg) => write!(f, "Invalid value: {}", msg),
        }
    }
}

impl std::error::Error for SchematicError {}

impl Schematic {
    /// Create a new empty schematic
    pub const fn new() -> Self {
        Self {
            simulation: frontends::Simulation {
                elements: Vec::new(),
                variables: Vec::new(),
                commands: Vec::new(),
                options: Vec::new(),
            },
        }
    }

    /// Add a circuit element to the schematic
    ///
    /// # Arguments
    ///
    /// * `element` - The element to add (resistor, capacitor, etc.)
    ///
    /// # Returns
    ///
    /// * `Ok(())` on success
    /// * `Err(SchematicError)` if element is invalid
    pub fn add_element(&mut self, element: Element) -> Result<(), SchematicError> {
        // Validate element name uniqueness
        let element_name = element.name();

        // Check for duplicate
        if self
            .simulation
            .elements
            .iter()
            .any(|e| e.name() == element_name)
        {
            return Err(SchematicError::DuplicateElement(element_name.to_string()));
        }

        self.simulation.elements.push(element);
        Ok(())
    }

    /// Add multiple elements at once
    pub fn add_elements(
        &mut self,
        elements: impl IntoIterator<Item = Element>,
    ) -> Result<(), SchematicError> {
        for element in elements {
            self.add_element(element)?;
        }
        Ok(())
    }
}

impl Default for Schematic {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// SimOptions - Simulation Configuration
// ============================================================================

/// Simulation configuration options
///
/// # Example
///
/// ```no_run
/// use splice::api::SimOptions;
///
/// let mut options = SimOptions::new();
/// options
///     .op()                    // Operating point
///     .tran(1e-6, 1e-3)       // Transient: 1µs step, 1ms stop
///     .output_node("out");     // Save "out" node voltage
/// ```
pub struct SimOptions {
    /// Internal simulation commands
    pub(crate) commands: Vec<sim::commands::SimulationCommand>,
    /// Internal simulation options
    pub(crate) options: Vec<sim::options::SimulationOption>,
    /// Output nodes to save
    pub(crate) output_nodes: Vec<Arc<str>>,
}

impl SimOptions {
    /// Create new default simulation options
    pub const fn new() -> Self {
        Self {
            commands: Vec::new(),
            options: Vec::new(),
            output_nodes: Vec::new(),
        }
    }

    /// Enable operating point analysis
    pub fn op(&mut self) -> &mut Self {
        self.commands.push(sim::commands::SimulationCommand::Op);
        self
    }

    /// Enable transient analysis
    ///
    /// # Arguments
    ///
    /// * `tstep` - Time step
    /// * `tstop` - Stop time
    pub fn tran(&mut self, tstep: Numeric, tstop: Numeric) -> &mut Self {
        self.commands
            .push(sim::commands::SimulationCommand::Tran(tstep, tstop));
        self
    }

    /// Enable AC analysis
    ///
    /// # Arguments
    ///
    /// * `fstart` - Start frequency
    /// * `fstop` - Stop frequency
    /// * `steps` - Number of frequency points
    pub fn ac(&mut self, fstart: Numeric, fstop: Numeric, steps: usize) -> &mut Self {
        self.commands.push(sim::commands::SimulationCommand::Ac(
            fstart,
            fstop,
            steps,
            sim::commands::ACMode::Dec,
        ));
        self
    }

    /// Enable DC sweep analysis
    ///
    /// # Arguments
    ///
    /// * `source` - Name of source to sweep (e.g., "V1")
    /// * `start` - Start value
    /// * `stop` - Stop value
    /// * `step` - Step size
    pub fn dc(&mut self, source: &str, start: Numeric, stop: Numeric, step: Numeric) -> &mut Self {
        self.commands.push(sim::commands::SimulationCommand::Dc(
            Arc::from(source),
            start,
            stop,
            step,
            None,
        ));
        self
    }

    /// Specify output node to save
    pub fn output_node(&mut self, node: &str) -> &mut Self {
        self.output_nodes.push(Arc::from(node));
        self
    }

    /// Specify multiple output nodes
    pub fn output_nodes(&mut self, nodes: &[&str]) -> &mut Self {
        self.output_nodes
            .extend(nodes.iter().map(|s| Arc::from(*s)));
        self
    }

    /// Set integration method
    pub fn integration_method(&mut self, method: IntegrationMethod) -> &mut Self {
        self.options
            .push(sim::options::SimulationOption::IntegrationMethod(
                match method {
                    IntegrationMethod::Gear => {
                        sim::options::IntegrationMethodEnum::GearBdf { order: 2 }
                    }
                    IntegrationMethod::Trapezoidal => {
                        sim::options::IntegrationMethodEnum::Trapezoidal
                    }
                    IntegrationMethod::ForwardEuler => {
                        sim::options::IntegrationMethodEnum::ForwardEuler
                    }
                    IntegrationMethod::BackwardEuler => {
                        sim::options::IntegrationMethodEnum::BackwardEuler
                    }
                },
            ));
        self
    }

    /// Set relative tolerance
    // Cannot be const: takes &mut self for builder pattern chaining
    pub fn reltol(&mut self, _tol: Numeric) -> &mut Self {
        // Note: reltol is handled internally by the solver
        // This is a placeholder for API compatibility
        self
    }

    /// Set absolute tolerance
    // Cannot be const: takes &mut self for builder pattern chaining
    pub fn abstol(&mut self, _tol: Numeric) -> &mut Self {
        // Note: abstol is handled internally by the solver
        // This is a placeholder for API compatibility
        self
    }

    /// Set maximum iterations
    // Cannot be const: takes &mut self for builder pattern chaining
    pub fn maxiter(&mut self, _iter: usize) -> &mut Self {
        // Note: maxiter is handled internally by the Newton-Raphson solver
        // This is a placeholder for API compatibility
        self
    }
}

impl Default for SimOptions {
    fn default() -> Self {
        Self::new()
    }
}

/// Integration method for transient analysis
#[derive(Debug, Clone, Copy)]
pub enum IntegrationMethod {
    Gear,
    Trapezoidal,
    ForwardEuler,
    BackwardEuler,
}

// ============================================================================
// SimResults - Simulation Results
// ============================================================================

/// Simulation results with user-friendly accessors
///
/// # Example
///
/// ```no_run
/// # use splice::api::{Schematic, SimOptions, simulate};
/// # let results = simulate(&Schematic::new(), &SimOptions::new()).unwrap();
/// // Get operating point voltage
/// let v_out = results.voltage("out");
///
/// // Get transient waveform
/// if let Some(waveform) = results.transient("out") {
///     for (time, voltage) in waveform {
///         println!("t={:.6}, V={:.6}", time, voltage);
///     }
/// }
/// ```
pub struct SimResults {
    /// Internal results - not part of public API
    pub(crate) results: SimulationResults,
}

impl SimResults {
    /// Get operating point voltage for a node
    pub fn voltage(&self, node: &str) -> Option<Numeric> {
        match &self.results.results.first()? {
            sim::simulation_result::Sim::Op(op_results) => {
                op_results.iter().find_map(|(var, value)| {
                    if var.name().as_ref() == node {
                        Some(*value)
                    } else {
                        None
                    }
                })
            }
            _ => None,
        }
    }

    /// Get operating point current through an element
    pub fn current(&self, element: &str) -> Option<Numeric> {
        match &self.results.results.first()? {
            sim::simulation_result::Sim::Op(op_results) => {
                op_results.iter().find_map(|(var, value)| {
                    let var_name = var.name();
                    if var_name.as_ref().starts_with(&format!("I({})", element))
                        || var_name.as_ref().starts_with(&format!("i({})", element))
                    {
                        Some(*value)
                    } else {
                        None
                    }
                })
            }
            _ => None,
        }
    }

    /// Get transient analysis waveform for a node
    ///
    /// Returns iterator of (time, voltage) pairs
    pub fn transient(&self, node: &str) -> Option<impl Iterator<Item = (Numeric, Numeric)> + '_> {
        match &self.results.results.first()? {
            sim::simulation_result::Sim::Tran(tran_data) => {
                let node_name = node.to_string();
                Some(tran_data.iter().flat_map(move |(time, values)| {
                    values.iter().find_map(|(var, value)| {
                        if var.name().as_ref() == node_name {
                            Some((*time, *value))
                        } else {
                            None
                        }
                    })
                }))
            }
            _ => None,
        }
    }

    /// Get AC analysis data for a node
    ///
    /// Returns iterator of (frequency, complex_voltage) pairs
    pub fn ac(&self, node: &str) -> Option<impl Iterator<Item = (Numeric, Complex<Numeric>)> + '_> {
        match &self.results.results.first()? {
            sim::simulation_result::Sim::Ac(ac_data) => {
                let node_name = node.to_string();
                Some(ac_data.iter().flat_map(move |(freq, values)| {
                    values.iter().find_map(|(var, value)| {
                        if var.name().as_ref() == node_name {
                            Some((*freq, *value))
                        } else {
                            None
                        }
                    })
                }))
            }
            _ => None,
        }
    }

    /// Get DC sweep data for a node
    ///
    /// Returns iterator of voltage values
    pub fn dc(&self, node: &str) -> Option<impl Iterator<Item = Numeric> + '_> {
        match &self.results.results.first()? {
            sim::simulation_result::Sim::Dc(dc_data) => {
                let node_name = node.to_string();
                Some(dc_data.iter().flat_map(move |values| {
                    values.iter().find_map(|(var, value)| {
                        if var.name().as_ref() == node_name {
                            Some(*value)
                        } else {
                            None
                        }
                    })
                }))
            }
            _ => None,
        }
    }
}

// ============================================================================
// SimError - Simulation Errors
// ============================================================================

/// Simulation error type
#[derive(Debug)]
pub enum SimError {
    /// Circuit schematic error
    Schematic(SchematicError),
    /// Convergence failure
    Convergence {
        max_iterations: usize,
        tolerance: Numeric,
    },
    /// Invalid configuration
    InvalidConfiguration(String),
    /// Internal solver error
    Solver(String),
}

impl std::fmt::Display for SimError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Schematic(e) => write!(f, "Schematic error: {}", e),
            Self::Convergence {
                max_iterations,
                tolerance,
            } => write!(
                f,
                "Convergence failed after {} iterations (tolerance: {})",
                max_iterations, tolerance
            ),
            Self::InvalidConfiguration(msg) => {
                write!(f, "Invalid configuration: {}", msg)
            }
            Self::Solver(msg) => write!(f, "Solver error: {}", msg),
        }
    }
}

impl std::error::Error for SimError {}

impl From<SchematicError> for SimError {
    fn from(err: SchematicError) -> Self {
        Self::Schematic(err)
    }
}

// ============================================================================
// Re-exports
// ============================================================================

// Re-export commonly used types for convenience
pub use crate::models::Element;
pub use crate::spot::Numeric;

// ============================================================================
// simulate() - Main Entry Point
// ============================================================================

/// Run a circuit simulation
///
/// # Arguments
///
/// * `schematic` - The circuit to simulate
/// * `options` - Simulation configuration
///
/// # Returns
///
/// * `Ok(SimResults)` on success
/// * `Err(SimError)` on failure
///
/// # Example
///
/// ```no_run
/// use splice::api::{Schematic, SimOptions, simulate};
/// use splice::Element;
///
/// let mut schematic = Schematic::new();
/// schematic.add_element(Element::resistor("R1", "in", "out", 1000.0))?;
///
/// let mut options = SimOptions::new();
/// options.op();
///
/// let results = simulate(&schematic, &options)?;
/// println!("V(out) = {} V", results.voltage("out").unwrap_or(0.0));
/// # Ok::<(), splice::api::SimError>(())
/// ```
pub fn simulate(schematic: &Schematic, options: &SimOptions) -> Result<SimResults, SimError> {
    // Clone the simulation to avoid borrowing issues
    let mut simulation = schematic.simulation.clone();

    // Add output options
    if !options.output_nodes.is_empty() {
        simulation.options.push(sim::options::SimulationOption::Out(
            options.output_nodes.clone(),
        ));
    }

    // Add simulation commands
    simulation.commands = options.commands.clone();

    // Add simulation options
    simulation.options.extend(options.options.clone());

    // Select solver automatically (internal logic)
    // For now, use FaerSolver as default
    use solver::FaerSolver;

    // Create simulator
    let mut simulator: sim::Simulator<FaerSolver> = sim::Simulator::from(simulation);

    // Run simulation
    match simulator.run() {
        Ok(results) => Ok(SimResults { results }),
        Err(e) => {
            // Convert internal error to public SimError
            let error_str = format!("{:?}", e);
            if error_str.contains("converge") || error_str.contains("iteration") {
                Err(SimError::Convergence {
                    max_iterations: crate::spot::MAXITER,
                    tolerance: crate::spot::VECTOL,
                })
            } else {
                Err(SimError::Solver(error_str))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_schematic_new() {
        let schematic = Schematic::new();
        assert_eq!(schematic.simulation.elements.len(), 0);
    }

    #[test]
    fn test_schematic_add_element() {
        let mut schematic = Schematic::new();
        // Use Element::Resistor with proper ResistorBundle structure
        let resistor = Element::Resistor(crate::models::resistor::ResistorBundle::new(
            Arc::from("R1"),
            None,   // node0
            None,   // node1
            1000.0, // value
        ));
        let result = schematic.add_element(resistor);
        assert!(result.is_ok());
        assert_eq!(schematic.simulation.elements.len(), 1);
    }

    #[test]
    fn test_schematic_duplicate_element() {
        let mut schematic = Schematic::new();
        let resistor1 = Element::Resistor(crate::models::resistor::ResistorBundle::new(
            Arc::from("R1"),
            None,
            None,
            1000.0,
        ));
        let resistor2 = Element::Resistor(crate::models::resistor::ResistorBundle::new(
            Arc::from("R1"),
            None,
            None,
            500.0,
        ));

        schematic.add_element(resistor1).unwrap();
        let result = schematic.add_element(resistor2);
        assert!(matches!(result, Err(SchematicError::DuplicateElement(name)) if name == "R1"));
    }

    #[test]
    fn test_sim_options_new() {
        let options = SimOptions::new();
        assert_eq!(options.commands.len(), 0);
        assert_eq!(options.options.len(), 0);
        assert_eq!(options.output_nodes.len(), 0);
    }

    #[test]
    fn test_sim_options_op() {
        let mut options = SimOptions::new();
        options.op();
        assert_eq!(options.commands.len(), 1);
        assert!(matches!(
            options.commands[0],
            sim::commands::SimulationCommand::Op
        ));
    }

    #[test]
    fn test_sim_options_tran() {
        let mut options = SimOptions::new();
        options.tran(1e-6, 1e-3);
        assert_eq!(options.commands.len(), 1);
        assert!(matches!(
            options.commands[0],
            sim::commands::SimulationCommand::Tran(_, _)
        ));
    }

    #[test]
    fn test_sim_options_ac() {
        let mut options = SimOptions::new();
        options.ac(1.0, 1e6, 100);
        assert_eq!(options.commands.len(), 1);
        assert!(matches!(
            options.commands[0],
            sim::commands::SimulationCommand::Ac(_, _, _, _)
        ));
    }

    #[test]
    fn test_sim_options_dc() {
        let mut options = SimOptions::new();
        options.dc("V1", 0.0, 5.0, 0.1);
        assert_eq!(options.commands.len(), 1);
        assert!(matches!(
            options.commands[0],
            sim::commands::SimulationCommand::Dc(_, _, _, _, _)
        ));
    }

    #[test]
    fn test_sim_options_output_node() {
        let mut options = SimOptions::new();
        options.output_node("out");
        assert_eq!(options.output_nodes.len(), 1);
        assert_eq!(options.output_nodes[0].as_ref(), "out");
    }

    #[test]
    fn test_sim_options_output_nodes() {
        let mut options = SimOptions::new();
        options.output_nodes(&["in", "out", "gnd"]);
        assert_eq!(options.output_nodes.len(), 3);
    }

    #[test]
    fn test_sim_options_fluent_interface() {
        let mut options = SimOptions::new();
        let _ = options.op().tran(1e-6, 1e-3).output_node("out");
        assert_eq!(options.commands.len(), 2);
        assert_eq!(options.output_nodes.len(), 1);
    }

    #[test]
    fn test_schematic_error_display() {
        let err = SchematicError::DuplicateElement("R1".to_string());
        assert_eq!(format!("{}", err), "Duplicate element: R1");

        let err = SchematicError::InvalidNode("invalid".to_string());
        assert_eq!(format!("{}", err), "Invalid node: invalid");

        let err = SchematicError::InvalidValue("bad value".to_string());
        assert_eq!(format!("{}", err), "Invalid value: bad value");
    }

    #[test]
    fn test_sim_error_from_schematic_error() {
        let schematic_err = SchematicError::DuplicateElement("R1".to_string());
        let sim_err: SimError = schematic_err.into();
        assert!(matches!(sim_err, SimError::Schematic(_)));
    }

    #[test]
    fn test_sim_error_display() {
        let err = SimError::Convergence {
            max_iterations: 100,
            tolerance: 1e-3,
        };
        assert!(format!("{}", err).contains("Convergence failed"));
        assert!(format!("{}", err).contains("100"));
        assert!(format!("{}", err).contains("0.001"));

        let err = SimError::InvalidConfiguration("test".to_string());
        assert_eq!(format!("{}", err), "Invalid configuration: test");

        let err = SimError::Solver("test error".to_string());
        assert_eq!(format!("{}", err), "Solver error: test error");
    }
}
