//! # Circuit Element Models Module
//!
//! This module provides circuit element models and component definitions for Splice.
//! All circuit components are represented as variants of the `Element` enum, which
//! implements the Modified Nodal Analysis (MNA) formulation for circuit simulation.
//!
//! ## Architecture Overview
//!
//! Elements contribute to the system matrix through the `stamp()` operation:
//!
//! ```text
//! Element → stamp() → System Matrix → Solver → Solution
//!    ↓          ↓           ↓           ↓         ↓
//!  Model    MNA stamps   A·x = b    Linear    Node voltages
//!  params   (Triples/    (sparse)    solve     & branch
//!           Pairs)                              currents
//! ```
//!
//! ## Element Categories
//!
//! ### Passive Elements
//! - [`ResistorBundle`] - Linear resistance
//! - [`CapacitorBundle`] - Energy storage (electric field)
//! - [`InductorBundle`] - Energy storage (magnetic field)
//! - [`CoupledInductorsBundle`] - Mutual inductance (transformers)
//!
//! ### Semiconductor Devices
//! - [`DiodeBundle`] - PN junction diode
//! - [`Mos0Bundle`] - MOSFET level 0 (simplified square-law)
//! - [`Bjt0Bundle`], [`Bjt1Bundle`] - Bipolar junction transistors
//!
//! ### Independent Sources
//! - [`VSourceBundle`] - DC voltage source
//! - [`VSourceSinBundle`], [`VSourceStepBundle`], [`VSourcePulseBundle`] - Time-varying voltage
//! - [`ISourceBundle`], [`ISourceSinBundle`], [`ISourceStepBundle`], [`ISourcePulseBundle`] - Current sources
//!
//! ### Controlled Sources
//! - [`VCVSBundle`] - Voltage-controlled voltage source
//! - [`VCCSBundle`] - Voltage-controlled current source
//! - [`CCCSBundle`] - Current-controlled current source
//! - [`CCVSBundle`] - Current-controlled voltage source
//!
//! ### Functional Elements
//! - [`GainBundle`] - Signal amplification
//! - [`IntegratorBundle`] - Continuous-time integration
//! - [`SummerBundle`] - Signal summation with gains
//!
//! ## The Element Type
//!
//! `Element` is a construction/envelope type: it wraps one device bundle
//! (name, nodes, value, options) and exposes metadata such as
//! [`Element::model_kind`], but it does not stamp itself. MNA stamping
//! lives in the [`Elements`] store (`store.rs`), whose per-device family
//! functions evaluate bundles into matrix (`Triples`) and right-hand-side
//! (`Pairs`) contributions.
//!
//! ## Creating Elements
//!
//! Use convenience methods on the `Element` enum for simple construction:
//!
//! ```rust
//! use splice::Element;
//!
//! let r = Element::resistor("R1", "in", "out", 1000.0);
//! let c = Element::capacitor("C1", "out", "0", 1e-6);
//! let v = Element::vsource("V1", "0", "in", 5.0);
//! ```
//!
//! For advanced configuration, construct bundles directly:
//!
//! ```ignore
//! use splice::models::{Element, ResistorBundle};
//! use std::sync::Arc;
//!
//! let r = Element::Resistor(ResistorBundle::new(
//!     Arc::from("R1"),
//!     None, // node0 - resolved during setup
//!     None, // node1 - resolved during setup
//!     1000.0,
//! ));
//! ```
//!
//! ## Note on `#[non_exhaustive]`
//!
//! The `Element` enum is marked `#[non_exhaustive]` to allow future additions
//! without breaking user code. When matching on `Element`, always include a
//! wildcard arm:
//!
//! ```rust
//! # use splice::Element;
//! # let element = Element::resistor("R1", "in", "out", 1000.0);
//! match element {
//!     Element::Resistor(r) => { /* handle resistor */ }
//!     Element::Capacitor(c) => { /* handle capacitor */ }
//!     _ => { /* handle other or future element types */ }
//! }
//! ```
//!
//! ## Integration with Simulation
//!
//! Elements are collected into a `Simulation` and processed by the [`Simulator`](crate::sim::Simulator):
//!
//! ```rust,no_run
//! # use splice::api::{Schematic, SimOptions, simulate};
//! # use splice::Element;
//! let mut schematic = Schematic::new();
//! schematic.add_element(Element::resistor("R1", "in", "out", 1000.0))?;
//! schematic.add_element(Element::capacitor("C1", "out", "0", 1e-6))?;
//!
//! let options = SimOptions::new();
//! let results = simulate(&schematic, &options)?;
//! # Ok::<(), splice::api::SimError>(())
//! ```
//!
//! ## See Also
//!
//! - [`crate::sim`] - Simulation engine that processes elements
//! - [`crate::api`] - Public API (schematic building and simulation entry points)

pub mod bjt;
pub mod capacitor;
pub mod controlled_sources;
pub mod coupled_inductors;
pub mod diode;
pub mod gain;
pub mod inductor;
pub mod integrator;
pub mod isource;
pub mod isource_pulse;
pub mod isource_pwl;
pub mod isource_sine;
pub mod isource_step;
pub mod jfet;
pub mod model_kind;
pub mod mosfet;
pub mod pairs;
pub mod resistor;
pub mod spice_utils;
mod store;
pub use store::{Elements, NodeRef};
pub mod summer;
pub mod switch;
pub mod temp_source;
pub mod terminal_utils;
pub mod thermal_capacitor;
pub mod thermal_resistor;
pub mod triples;
pub mod variable_utils;
pub mod vsource;
pub mod vsource_pulse;
pub mod vsource_pwl;
pub mod vsource_sine;
pub mod vsource_step;

use core::fmt::Display;
use std::collections::HashMap;
use std::sync::Arc;

use num::{Complex, One, Zero};

use crate::spot::*;
use serde::Serialize;

pub use self::bjt::Bjt0Bundle;
pub use self::bjt::Bjt1Bundle;
pub use self::capacitor::CapacitorBundle;
pub use self::controlled_sources::{CCCSBundle, CCVSBundle, VCCSBundle, VCVSBundle};
pub use self::coupled_inductors::CoupledInductorsBundle;
pub use self::coupled_inductors::serde::SerdeCoupledInductors;
pub use self::diode::DiodeBundle;
pub use self::gain::GainBundle;
pub use self::inductor::InductorBundle;
pub use self::integrator::IntegratorBundle;
pub use self::isource::ISourceBundle;
pub use self::isource_pulse::ISourcePulseBundle;
pub use self::isource_pwl::ISourcePwlBundle;
pub use self::isource_sine::ISourceSinBundle;
pub use self::isource_step::ISourceStepBundle;
pub use self::jfet::Jfet0Bundle;
pub use self::model_kind::ModelKind;
pub use self::mosfet::Mos0Bundle;
pub use self::pairs::Pairs;
pub use self::resistor::ResistorBundle;
pub use self::summer::SummerBundle;
pub use self::switch::{CswBundle, SwBundle};
pub use self::temp_source::TempSourceBundle;
pub use self::thermal_capacitor::ThermalCapacitorBundle;
pub use self::thermal_resistor::ThermalResistorBundle;
pub use self::triples::Triples;
pub use self::vsource::VSourceBundle;
pub use self::vsource_pulse::VSourcePulseBundle;
pub use self::vsource_pwl::VSourcePwlBundle;
pub use self::vsource_sine::VSourceSinBundle;
pub use self::vsource_step::VSourceStepBundle;

/// An Enum representing the Unit of the Value - Necessary for parsing and display.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Unit {
    None,
    Volt,
    Kelvin,
    Ampere,
}

impl Display for Unit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Volt => write!(f, "V"),
            Self::Ampere => write!(f, "A"),
            Self::Kelvin => write!(f, "K"),
            Self::None => write!(f, " "),
        }
    }
}

/// A structure representing the name and position of a Variable.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Variable(Arc<str>, Unit, usize);

impl Serialize for Variable {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        #[derive(Serialize)]
        struct VariableWrapper {
            name: String,
            unit: Unit,
            idx: usize,
        }
        VariableWrapper {
            name: self.0.to_string(),
            unit: self.1,
            idx: self.2,
        }
        .serialize(serializer)
    }
}

impl Variable {
    /// Creates a new `Variable` object.
    pub const fn new(name: Arc<str>, unit: Unit, index: usize) -> Self {
        Self(name, unit, index)
    }

    pub fn name(&self) -> Arc<str> {
        self.0.clone()
    }

    pub const fn unit(&self) -> Unit {
        self.1
    }

    pub const fn idx(&self) -> usize {
        self.2
    }

    /// Creates a new Variable with an updated unit
    pub fn with_unit(&self, unit: Unit) -> Self {
        Self(self.0.clone(), unit, self.2)
    }

    /// Creates a new Variable with an updated index
    pub fn with_index(&self, index: usize) -> Self {
        Self(self.0.clone(), self.1, index)
    }
}

impl From<(Arc<str>, Unit, usize)> for Variable {
    fn from(value: (Arc<str>, Unit, usize)) -> Self {
        Self(value.0, value.1, value.2)
    }
}

/// An enum representing different types of circuit elements.`n///`n/// This enum is marked as `#[non_exhaustive]` to allow future additions`n/// without breaking user code. When matching on `Element`, always include`n/// a wildcard arm:`n///`n/// ```ignore`n/// match element {`n///     Element::Resistor(r) => { /* ... */ }`n///     Element::Capacitor(c) => { /* ... */ }`n///     _ => { /* handle other or future element types */ }`n/// }`n/// ```
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub enum Element {
    Capacitor(CapacitorBundle),
    Inductor(InductorBundle),
    CoupledInductors(CoupledInductorsBundle),
    Resistor(ResistorBundle),
    Diode(DiodeBundle),
    Mos0(Mos0Bundle),
    Bjt0(Bjt0Bundle),
    Bjt1(Bjt1Bundle),
    Jfet0(Jfet0Bundle),
    Sw(SwBundle),
    Csw(CswBundle),
    VSource(VSourceBundle),
    VSourceSin(VSourceSinBundle),
    VSourceStep(VSourceStepBundle),
    VSourcePulse(VSourcePulseBundle),
    VSourcePwl(VSourcePwlBundle),
    ISource(ISourceBundle),
    ISourcePulse(ISourcePulseBundle),
    ISourcePwl(ISourcePwlBundle),
    ISourceSin(ISourceSinBundle),
    ISourceStep(ISourceStepBundle),
    Gain(GainBundle),
    Integrator(IntegratorBundle),
    Summer(SummerBundle),
    TempSource(TempSourceBundle),
    ThermalResistor(ThermalResistorBundle),
    ThermalCapacitor(ThermalCapacitorBundle),
    VCVS(VCVSBundle),
    VCCS(VCCSBundle),
    CCCS(CCCSBundle),
    CCVS(CCVSBundle),
}

impl Element {
    /// Capability kind of the element's resolved model.
    ///
    /// The kind is a property of the model data, not of the analysis: a
    /// capacitor is reactive whether or not the current run is an operating
    /// point - the OP just never asks for its reactive stamp. Each assembly
    /// loop asks only for the capabilities it needs.
    ///
    /// The match is exhaustive on purpose: a new device must state its
    /// capabilities here.
    pub const fn model_kind(&self) -> ModelKind {
        match self {
            // Constant stamps only.
            Self::Resistor(_)
            | Self::VSource(_)
            | Self::ISource(_)
            | Self::Gain(_)
            | Self::Summer(_)
            | Self::VCVS(_)
            | Self::VCCS(_)
            | Self::CCCS(_)
            | Self::CCVS(_)
            | Self::TempSource(_)
            | Self::ThermalResistor(_) => ModelKind::Linear,
            // Stamps that change with frequency or time step.
            Self::Capacitor(_)
            | Self::Inductor(_)
            | Self::CoupledInductors(_)
            | Self::Integrator(_)
            | Self::VSourceSin(_)
            | Self::VSourceStep(_)
            | Self::VSourcePulse(_)
            | Self::VSourcePwl(_)
            | Self::ISourceSin(_)
            | Self::ISourceStep(_)
            | Self::ISourcePulse(_)
            | Self::ISourcePwl(_)
            | Self::ThermalCapacitor(_) => ModelKind::LinearReactive,
            // Stamps that depend on the solution.
            Self::Sw(_) | Self::Csw(_) => ModelKind::Nonlinear,
            // Solution-dependent and frequency-dependent (junction capacitance).
            Self::Bjt0(_) | Self::Bjt1(_) | Self::Mos0(_) | Self::Jfet0(_) | Self::Diode(_) => {
                ModelKind::NonlinearReactive
            }
        }
    }
}

/// Argument limit of the junction exponential (cf. SPICE `vcrit`).
const EXP_ARG_LIMIT: Numeric = 40.0;

/// Junction exponential with linear extension beyond [`EXP_ARG_LIMIT`],
/// plus its derivative.
///
/// A flat clamp would remove the gradient exactly when a junction is driven
/// hard forward, stalling Newton; the linear extension stays continuous and
/// monotonic with a finite derivative.
pub fn limited_exp_with_derivative(arg: Numeric) -> (Numeric, Numeric) {
    if arg > EXP_ARG_LIMIT {
        let e = Numeric::exp(EXP_ARG_LIMIT);
        (e.mul_add(arg - EXP_ARG_LIMIT, e), e)
    } else {
        let e = Numeric::exp(arg);
        (e, e)
    }
}

/// Junction exponential with linear extension beyond [`EXP_ARG_LIMIT`].
pub fn limited_exp(arg: Numeric) -> Numeric {
    limited_exp_with_derivative(arg).0
}

/// SPICE-style junction voltage limiting (`pnjlim`).
///
/// A junction exponential must not be evaluated at a voltage far beyond the
/// previous iterate's: Newton would overshoot the knee and the Armijo search
/// would backtrack into a limit cycle. The limited voltage is
///
/// - unchanged while `v_new <= vcrit` or the step is small (`|Δ| <= 2·vt`),
/// - `v_old + vt·ln(1 + (v_new - v_old)/vt)` when `v_old > 0`,
/// - `vt·ln(v_new/vt)` when starting from a non-positive voltage,
///
/// with `vcrit = vt·ln(vt/(√2·is))` the junction's critical voltage.
pub fn pnjlim(v_new: Numeric, v_old: Numeric, vt: Numeric, is: Numeric) -> Numeric {
    let sqrt_two = Numeric::from(2.0).sqrt();
    let vcrit = vt * (vt / (sqrt_two * is)).ln();
    if v_new <= vcrit || (v_new - v_old).abs() <= Numeric::from(2.0) * vt {
        return v_new;
    }
    if v_old > Numeric::zero() {
        let arg = Numeric::one() + (v_new - v_old) / vt;
        if arg > Numeric::zero() {
            vt.mul_add(arg.ln(), v_old)
        } else {
            vcrit
        }
    } else {
        vt * (v_new / vt).ln()
    }
}

/// Expands an exhaustive `match` over `Element` variants for uniform dispatch.
///
/// This collapses the repetitive per-variant arms of the `Element` dispatch
/// methods into compact variant lists:
///
/// - `all [...]` - every listed variant forwards to the same `$expr`.
/// - `some [...] none [...]` - listed `some` variants forward to `$expr`,
///   listed `none` variants evaluate to `None`. Variants with a non-uniform
///   expression can be listed first as `extra Variant => expr;`.
///
/// The inner bundle of each variant is bound to `$ele`, which `$expr` can use.
///
/// # Exhaustiveness
///
/// The generated `match` has no wildcard arm, so adding a new `Element`
/// variant without updating the lists fails to compile.
macro_rules! element_dispatch {
    (
        $self:expr;
        $ele:ident => $expr:expr;
        $( extra $extra_variant:ident => $extra_expr:expr; )*
        some [ $( $some:ident ),+ $(,)? ]
        none [ $( $none:ident ),+ $(,)? ]
    ) => {
        match $self {
            $( Self::$extra_variant($ele) => $extra_expr, )*
            $( Self::$some($ele) => $expr, )+
            $( Self::$none(_) => None, )+
        }
    };
    (
        $self:expr;
        $ele:ident => $expr:expr;
        all [ $( $variant:ident ),+ $(,)? ]
    ) => {
        match $self {
            $( Self::$variant($ele) => $expr, )+
        }
    };
}

impl Element {
    /// Returns the name of the element.
    pub(crate) fn name(&self) -> Arc<str> {
        element_dispatch!(
            self;
            ele => ele.name();
            all [
                Capacitor, Inductor, CoupledInductors, Resistor, Diode, Mos0, Bjt0,
                Bjt1, Jfet0, Sw, Csw, VSource, VSourceSin, VSourceStep, VSourcePulse, VSourcePwl,
                ISource, ISourcePulse, ISourcePwl, ISourceSin, ISourceStep, Gain, Integrator,
                Summer, VCVS, VCCS, CCCS, CCVS,
                TempSource, ThermalResistor, ThermalCapacitor,
            ]
        )
    }

    /// Setup coupled inductors by setting their node indices.
    /// This should be called after all elements are parsed and before simulation.
    /// Returns a list of validation errors, if any.
    pub fn setup_coupled_inductors(elements: &mut [Self]) -> Vec<String> {
        let mut errors = Vec::new();

        // Collect inductor names, node indices, and values.
        let mut inductor_map: HashMap<Arc<str>, (Option<usize>, Option<usize>, Numeric)> =
            HashMap::new();
        elements.iter().for_each(|element| {
            if let Self::Inductor(ind) = element {
                let inductor_data = create_inductor_map_entry(ind);
                inductor_map.insert(ind.name.clone(), inductor_data);
            }
        });

        // Set up coupled inductors and record which inductors they own.
        let mut owned: Vec<Arc<str>> = Vec::new();
        elements.iter_mut().for_each(|element| {
            let Self::CoupledInductors(coupled) = element else {
                return;
            };
            let owned_pair =
                validate_and_setup_coupled_inductor(coupled, &inductor_map, &mut errors);
            if let Some((l1, l2)) = owned_pair {
                owned.push(l1);
                owned.push(l2);
            }
        });

        // Mark owned inductors so they are not stamped independently.
        elements.iter_mut().for_each(|element| {
            let Self::Inductor(ind) = element else {
                return;
            };
            ind.coupled = owned.iter().any(|name| name == &ind.name);
        });

        errors
    }

    /// Create a resistor element
    ///
    /// Node indices are assigned when the element is added to a
    /// [`crate::api::Schematic`].
    ///
    /// # Arguments
    ///
    /// * `name` - Element name (e.g., "R1")
    /// * `node0` - First node name (e.g., "in")
    /// * `node1` - Second node name (e.g., "out")
    /// * `value` - Resistance in ohms
    ///
    /// # Example
    ///
    /// ```
    /// use splice::Element;
    /// let r = Element::resistor("R1", "in", "out", 1000.0);
    /// ```
    pub fn resistor(name: &str, node0: &str, node1: &str, value: Numeric) -> Self {
        Self::Resistor(ResistorBundle::new(
            Arc::from(name),
            api_node(node0),
            api_node(node1),
            value,
        ))
    }

    /// Create a capacitor element
    ///
    /// Node indices are assigned when the element is added to a
    /// [`crate::api::Schematic`].
    ///
    /// # Arguments
    ///
    /// * `name` - Element name (e.g., "C1")
    /// * `node0` - First node name (e.g., "out")
    /// * `node1` - Second node name (e.g., "0" for ground)
    /// * `value` - Capacitance in farads
    ///
    /// # Example
    ///
    /// ```
    /// use splice::Element;
    /// let c = Element::capacitor("C1", "out", "0", 1e-6);
    /// ```
    pub fn capacitor(name: &str, node0: &str, node1: &str, value: Numeric) -> Self {
        Self::Capacitor(CapacitorBundle::new(
            Arc::from(name),
            api_node(node0),
            api_node(node1),
            value,
        ))
    }

    /// Create an inductor element
    ///
    /// Node indices are assigned when the element is added to a
    /// [`crate::api::Schematic`].
    ///
    /// # Arguments
    ///
    /// * `name` - Element name (e.g., "L1")
    /// * `node0` - First node name
    /// * `node1` - Second node name
    /// * `value` - Inductance in henrys
    pub fn inductor(name: &str, node0: &str, node1: &str, value: Numeric) -> Self {
        Self::Inductor(InductorBundle::new(
            Arc::from(name),
            api_node(node0),
            api_node(node1),
            value,
        ))
    }

    /// Create a voltage source element
    ///
    /// Node indices are assigned when the element is added to a
    /// [`crate::api::Schematic`].
    ///
    /// # Arguments
    ///
    /// * `name` - Element name (e.g., "V1")
    /// * `node0` - Positive node name
    /// * `node1` - Negative node name
    /// * `value` - Voltage in volts
    pub fn vsource(name: &str, node0: &str, node1: &str, value: Numeric) -> Self {
        // The branch variable index is assigned when the element is added to a schematic
        let branch = Variable::new(Arc::from(format!("I({name})")), Unit::Ampere, 0);
        Self::VSource(VSourceBundle::new(
            Arc::from(name),
            branch,
            api_node(node0),
            api_node(node1),
            value,
            None, // ac_value
        ))
    }

    /// Reassign node/branch variable indices for elements created via the
    /// convenience constructors.
    ///
    /// Elements produced by a frontend already carry resolved indices, so
    /// this is a no-op for them.
    pub(crate) fn resolve_variables(&mut self, resolve: &mut impl FnMut(&Variable) -> Variable) {
        match self {
            Self::Resistor(ele) => ele.resolve_variables(resolve),
            Self::Capacitor(ele) => ele.resolve_variables(resolve),
            Self::Inductor(ele) => ele.resolve_variables(resolve),
            Self::VSource(ele) => ele.resolve_variables(resolve),
            _ => {}
        }
    }
}

/// Convert a node name into a placeholder variable for the convenience
/// constructors.
///
/// Node `"0"` is the ground reference and has no variable. The index is a
/// placeholder that [`crate::api::Schematic::add_element`] replaces with the
/// real index.
fn api_node(name: &str) -> Option<Variable> {
    (name != "0").then(|| Variable::new(Arc::from(name), Unit::Volt, 0))
}

/// Type alias for inductor map to reduce type complexity
type InductorMap = HashMap<Arc<str>, (Option<usize>, Option<usize>, Numeric)>;

/// The mutual inductance of a coupled inductor pair: `M = k * sqrt(L1 * L2)`.
/// Shared by the bundle and the store setup paths so both compute the same
/// value.
pub fn mutual_inductance(coupling_factor: Numeric, l1: Numeric, l2: Numeric) -> Numeric {
    coupling_factor * (l1 * l2).sqrt()
}

/// Helper function to validate and setup a single coupled inductor.
/// Returns the owned inductor names on success.
fn validate_and_setup_coupled_inductor(
    coupled: &mut CoupledInductorsBundle,
    inductor_map: &InductorMap,
    errors: &mut Vec<String>,
) -> Option<(Arc<str>, Arc<str>)> {
    let coupled_name = coupled.name();
    let inductor1_name = coupled.inductor1();
    let inductor2_name = coupled.inductor2();

    let ([node0_idx1, node1_idx1, node0_idx2, node1_idx2], [l1, l2]) = resolve_coupled_inductor(
        &coupled_name,
        &inductor1_name,
        &inductor2_name,
        coupled.coupling_factor(),
        inductor_map,
        errors,
    )?;

    // Set node indices and compute mutual inductance if both inductors are valid.
    coupled.set_node_indices(node0_idx1, node1_idx1, node0_idx2, node1_idx2);
    coupled.calculate_mutual_inductance(l1, l2);
    Some((inductor1_name, inductor2_name))
}

/// The inductor map of the coupled-inductor resolution, generic over the
/// node representation (the bundle path uses `usize` indices, the store
/// path uses the 32-bit node references).
type NodeInductorMap<Node> = HashMap<Arc<str>, (Option<Node>, Option<Node>, Numeric)>;

/// Resolve one coupled inductor against the inductor map: validate the
/// coupling factor, the referenced inductors and their node connections,
/// and return the four node indices plus the two inductances on success
/// (`None`, with every failure recorded, otherwise). Node-agnostic - the
/// bundle setup passes `usize` indices, the store setup passes the 32-bit
/// node references - so both paths share one validation sequence and
/// cannot diverge.
pub fn resolve_coupled_inductor<Node: Copy>(
    coupled_name: &Arc<str>,
    inductor1_name: &Arc<str>,
    inductor2_name: &Arc<str>,
    coupling_factor: Numeric,
    inductor_map: &NodeInductorMap<Node>,
    errors: &mut Vec<String>,
) -> Option<([Option<Node>; 4], [Numeric; 2])> {
    // Validate coupling factor
    if coupling_factor <= Numeric::zero() || coupling_factor >= Numeric::one() {
        errors.push(format!(
            "Coupled inductors '{coupled_name}': Invalid coupling factor {coupling_factor}. Must be 0 < k < 1"
        ));
    }

    // Check if referenced inductors exist
    let Some(&(node0_idx1, node1_idx1, l1)) = inductor_map.get(inductor1_name) else {
        errors.push(format!(
            "Coupled inductors '{coupled_name}': Referenced inductor '{inductor1_name}' not found"
        ));
        return None;
    };

    let Some(&(node0_idx2, node1_idx2, l2)) = inductor_map.get(inductor2_name) else {
        errors.push(format!(
            "Coupled inductors '{coupled_name}': Referenced inductor '{inductor2_name}' not found"
        ));
        return None;
    };

    // Check if inductors are distinct
    if inductor1_name == inductor2_name {
        errors.push(format!(
            "Coupled inductors '{coupled_name}': Inductor '{inductor1_name}' cannot be coupled to itself"
        ));
        return None;
    };

    // Validate that inductors have proper node connections
    validate_inductor_connections(coupled_name, inductor1_name, node0_idx1, node1_idx1, errors);

    validate_inductor_connections(coupled_name, inductor2_name, node0_idx2, node1_idx2, errors);

    // Only fully connected inductors resolve.
    if has_valid_connections(node0_idx1, node1_idx1)
        && has_valid_connections(node0_idx2, node1_idx2)
    {
        return Some(([node0_idx1, node1_idx1, node0_idx2, node1_idx2], [l1, l2]));
    }
    None
}

/// Validate that an inductor has at least one node connection
fn validate_inductor_connections<Node>(
    coupled_name: &Arc<str>,
    inductor_name: &Arc<str>,
    node0_idx: Option<Node>,
    node1_idx: Option<Node>,
    errors: &mut Vec<String>,
) {
    if node0_idx.is_none() && node1_idx.is_none() {
        errors.push(format!(
            "Coupled inductors '{coupled_name}': Inductor '{inductor_name}' has no node connections"
        ));
    }
}

/// Check if an inductor has valid connections (at least one node)
fn has_valid_connections<Node>(node0_idx: Option<Node>, node1_idx: Option<Node>) -> bool {
    node0_idx.is_some() || node1_idx.is_some()
}

/// Helper function to create inductor map entry data
/// Extracts node indices and value from an inductor into a tuple
fn create_inductor_map_entry(ind: &InductorBundle) -> (Option<usize>, Option<usize>, Numeric) {
    (ind.node0_idx(), ind.node1_idx(), ind.value)
}

#[cfg(test)]
mod tests;
