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
//! schematic.add_element(Element::capacitor("C1", "out", "0", 1e-6))?;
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
use crate::models::Variable;
use crate::models::variable_utils::VariableBuilder;
use crate::sim;
use crate::sim::PreparedSimulation;
use crate::sim::simulation_result::{SimulationResults, VariableTable};
use crate::solver;
use num::Complex;
use std::collections::HashMap;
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
/// schematic.add_element(Element::capacitor("C1", "out", "0", 1e-6))?;
/// # Ok::<(), splice::api::SchematicError>(())
/// ```
pub struct Schematic {
    /// Internal representation - not part of public API
    pub(crate) simulation: frontends::Simulation,
}

/// Schematic creation/modification errors
#[derive(Debug, Clone, thiserror::Error)]
pub enum SchematicError {
    #[error("Duplicate element: {0}")]
    DuplicateElement(String),
    #[error("Invalid node: {0}")]
    InvalidNode(String),
    #[error("Invalid value: {0}")]
    InvalidValue(String),
}

impl Schematic {
    /// Create a new empty schematic
    pub fn new() -> Self {
        Self {
            simulation: frontends::Simulation {
                subcircuits: vec![],
                elements: Vec::new(),
                variables: Vec::new(),
                commands: Vec::new(),
                options: Vec::new(),
                models: HashMap::new(),
            },
        }
    }

    /// Add a circuit element to the schematic
    ///
    /// Node names on elements created via [`Element::resistor`],
    /// [`Element::capacitor`], [`Element::inductor`] and [`Element::vsource`]
    /// are resolved to MNA variable indices here.
    ///
    /// # Arguments
    ///
    /// * `element` - The element to add (resistor, capacitor, etc.)
    ///
    /// # Returns
    ///
    /// * `Ok(())` on success
    /// * `Err(SchematicError)` if element is invalid
    pub fn add_element(&mut self, mut element: Element) -> Result<(), SchematicError> {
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

        // Assign variable indices. Elements built with the convenience
        // constructors only carry node names, not final indices, so every
        // node/branch variable is looked up (or created) in the schematic's
        // variable table.
        let mut var_map: HashMap<Arc<str>, usize> = self
            .simulation
            .variables
            .iter()
            .enumerate()
            .map(|(idx, var)| (var.name(), idx))
            .collect();
        let mut builder = VariableBuilder::with_index(self.simulation.variables.len());
        element.resolve_variables(&mut |var| {
            let (name, unit) = (var.name(), var.unit());
            builder
                .get_or_create(&name, unit, &mut var_map, &mut self.simulation.variables)
                .unwrap_or_else(|| var.clone())
        });

        self.simulation.elements.push(element);
        Ok(())
    }

    /// Add multiple elements at once
    pub fn add_elements(
        &mut self,
        elements: impl IntoIterator<Item = Element>,
    ) -> Result<(), SchematicError> {
        elements
            .into_iter()
            .try_for_each(|element| self.add_element(element))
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

    /// Enable a nested DC sweep over two sources
    ///
    /// The first source is swept in the outer loop, the second source in the
    /// inner loop (SPICE `.dc V1 ... V2 ...` order).
    ///
    /// # Arguments
    ///
    /// * `first` - `(source, start, stop, step)` of the outer sweep
    /// * `second` - `(source, start, stop, step)` of the inner sweep
    pub fn dc_nested(
        &mut self,
        first: (&str, Numeric, Numeric, Numeric),
        second: (&str, Numeric, Numeric, Numeric),
    ) -> &mut Self {
        self.commands.push(sim::commands::SimulationCommand::Dc(
            Arc::from(first.0),
            first.1,
            first.2,
            first.3,
            Some((Arc::from(second.0), second.1, second.2, second.3)),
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
                method.into(),
            ));
        self
    }

    /// Derive simulation settings from the circuit structure.
    pub fn autotune(&mut self) -> &mut Self {
        self.options
            .push(sim::options::SimulationOption::AutoTune(true));
        self
    }

    /// Set relative tolerance for Newton convergence
    ///
    /// Convergence requires `|Δx| <= reltol * |x| + abstol`.
    pub fn reltol(&mut self, tol: Numeric) -> &mut Self {
        self.options
            .push(sim::options::SimulationOption::RelTol(tol));
        self
    }

    /// Set absolute tolerance for Newton convergence
    ///
    /// Convergence requires `|Δx| <= reltol * |x| + abstol`.
    pub fn abstol(&mut self, tol: Numeric) -> &mut Self {
        self.options
            .push(sim::options::SimulationOption::AbsTol(tol));
        self
    }

    /// Set the circuit temperature in degrees Celsius
    pub fn temp(&mut self, celsius: Numeric) -> &mut Self {
        self.options
            .push(sim::options::SimulationOption::Temp(celsius));
        self
    }

    /// Set maximum number of Newton iterations
    pub fn maxiter(&mut self, iter: usize) -> &mut Self {
        self.options
            .push(sim::options::SimulationOption::MaxIter(iter));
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
    BackwardEuler,
}

impl From<IntegrationMethod> for sim::options::IntegrationMethodEnum {
    fn from(method: IntegrationMethod) -> Self {
        match method {
            IntegrationMethod::Gear => Self::GearBdf { order: 2 },
            IntegrationMethod::Trapezoidal => Self::Trapezoidal,
            IntegrationMethod::BackwardEuler => Self::BackwardEuler,
        }
    }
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
/// # let results = simulate(&Schematic::new(), &SimOptions::new()).expect("simulate");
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
        self.results.op().and_then(|op_results| {
            self.find_op_value(op_results, |var| var.name().as_ref() == node)
        })
    }

    /// Get operating point current through an element
    pub fn current(&self, element: &str) -> Option<Numeric> {
        self.results.op().and_then(|op_results| {
            self.find_op_value(op_results, |var| Self::is_current_var(var, element))
        })
    }

    /// Check whether a variable name refers to the current through `element`.
    fn is_current_var(var: &Variable, element: &str) -> bool {
        let prefix_i = format!("I({})", element);
        let prefix_i_lower = format!("i({})", element);
        let name = var.name();
        name.starts_with(&prefix_i) || name.starts_with(&prefix_i_lower)
    }

    /// Find an op result value matching a predicate on the variable name
    fn find_op_value<F>(&self, op_results: &[(usize, Numeric)], predicate: F) -> Option<Numeric>
    where
        F: Fn(&Variable) -> bool,
    {
        Self::find_var_value(&self.results.variables, op_results, predicate)
    }

    /// Get transient analysis waveform for a node
    ///
    /// Returns iterator of (time, voltage) pairs
    pub fn transient(&self, node: &str) -> Option<impl Iterator<Item = (Numeric, Numeric)> + '_> {
        let tran_data = self.results.tran()?;
        let node_name = node.to_string();
        let variables = &self.results.variables;
        Some(tran_data.iter().flat_map(move |(time, values)| {
            Self::find_var_value(variables, values, |var| var.name().as_ref() == node_name)
                .map(|value| (*time, value))
        }))
    }

    /// Get AC analysis data for a node
    ///
    /// Returns iterator of (frequency, complex_voltage) pairs
    pub fn ac(&self, node: &str) -> Option<impl Iterator<Item = (Numeric, Complex<Numeric>)> + '_> {
        let ac_data = self.results.ac()?;
        let node_name = node.to_string();
        let variables = &self.results.variables;
        Some(ac_data.iter().flat_map(move |(freq, values)| {
            Self::find_var_value(variables, values, |var| var.name().as_ref() == node_name)
                .map(|value| (*freq, value))
        }))
    }

    /// Get DC sweep data for a node
    ///
    /// Returns iterator of voltage values
    pub fn dc(&self, node: &str) -> Option<impl Iterator<Item = Numeric> + '_> {
        let dc_data = self.results.dc()?;
        let node_name = node.to_string();
        let variables = &self.results.variables;
        Some(dc_data.steps.iter().flat_map(move |values| {
            Self::find_var_value(variables, values, |var| var.name().as_ref() == node_name)
        }))
    }

    /// Find a variable value matching a predicate on the resolved variable.
    fn find_var_value<F, T>(
        variables: &VariableTable,
        values: &[(usize, T)],
        predicate: F,
    ) -> Option<T>
    where
        F: Fn(&Variable) -> bool,
        T: Copy,
    {
        values.iter().find_map(|(idx, value)| {
            let var = variables.get(*idx)?;
            predicate(var).then_some(*value)
        })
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

impl From<sim::SimulatorError> for SimError {
    fn from(error: sim::SimulatorError) -> Self {
        use sim::SimulatorError as E;
        match error {
            E::NonConvergentMaxIter { max_iter, tol } => Self::Convergence {
                max_iterations: max_iter,
                tolerance: tol,
            },
            E::SolverFailure(solver_error) => Self::Solver(format!("{solver_error}")),
            E::VoltageSourceNotFound(name) => {
                Self::InvalidConfiguration(format!("Voltage source {name} not found"))
            }
            E::CircuitError(message) => Self::InvalidConfiguration(message),
            E::Preparation(error) => Self::InvalidConfiguration(error.to_string()),
        }
    }
}

impl From<frontends::FrontendError> for SimError {
    fn from(error: frontends::FrontendError) -> Self {
        Self::InvalidConfiguration(error.to_string())
    }
}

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

    // Select solver automatically using the solver selector
    let vars = simulation.variables.len();
    let selector = solver::SolverSelector::new(solver::SolverSelectionStrategy::Automatic);
    let solver_type = selector.recommend_solver(vars);

    // Log solver selection for debugging
    if std::env::var("SPLICE_DEBUG_SOLVER").is_ok() {
        eprintln!("Solver selection: {} vars -> {}", vars, solver_type);
    }

    // Prepare the simulation (cross-element setup + autotune), then create
    // the simulator with the selected solver.
    let prepared = PreparedSimulation::try_from(simulation)?;
    let mut simulator: sim::Simulator<solver::FaerSparseSolver> =
        sim::Simulator::try_from(prepared).map_err(SimError::from)?;

    // Run simulation and convert stage errors into the public error type
    simulator
        .run()
        .map(|results| SimResults { results })
        .map_err(SimError::from)
}
