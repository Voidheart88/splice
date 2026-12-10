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
//! ## The Element Trait
//!
//! While `Element` is an enum, it provides trait-like methods for MNA contributions:
//!
//! - **`get_constant_triples()`**: Linear time-invariant matrix contributions
//! - **`get_time_variant_triples()`**: Dynamic elements (C, L) with timestep Δt
//! - **`get_nonlinear_triples()`**: Semiconductor devices (D, MOS, BJT)
//! - **`get_ac_triples()`**: Small-signal AC analysis at frequency f
//! - **`get_triple_indices()`**: Sparsity pattern for matrix assembly
//!
//! Contributions use [`Triples`] (row, col, value) for matrix A and [`Pairs`] (row, value) for vector b.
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
//! ```rust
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
//! - [`API_GUIDE.md`](../../notes/API_GUIDE.md) - Public API documentation

pub mod bjt;
pub mod capacitor;
pub mod controlled_sources;
pub mod coupled_inductors;
pub mod diode;
pub mod jfet;
pub mod switch;
pub mod gain;
pub mod inductor;
pub mod integrator;
pub mod isource;
pub mod isource_pulse;
pub mod isource_sine;
pub mod isource_step;
pub mod mosfet;
pub mod pairs;
pub mod resistor;
pub mod spice_utils;
pub mod summer;
pub mod terminal_utils;
pub mod triples;
pub mod variable_utils;
pub mod vsource;
pub mod vsource_pulse;
pub mod vsource_sine;
pub mod vsource_step;

use core::fmt::Display;
use std::collections::HashMap;
use std::sync::Arc;

use num::{Complex, One, Zero};

use crate::spot::*;
use serde::Serialize;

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
pub use self::isource_sine::ISourceSinBundle;
pub use self::isource_step::ISourceStepBundle;
pub use self::mosfet::Mos0Bundle;
pub use self::pairs::Pairs;
pub use self::resistor::ResistorBundle;
pub use self::summer::SummerBundle;
pub use self::triples::{TripleIdx, Triples};
pub use self::vsource::VSourceBundle;
pub use self::vsource_pulse::VSourcePulseBundle;
pub use self::vsource_sine::VSourceSinBundle;
pub use self::vsource_step::VSourceStepBundle;

pub use self::bjt::Bjt0Bundle;
pub use self::bjt::Bjt1Bundle;
pub use self::jfet::Jfet0Bundle;
pub use self::switch::{CswBundle, SwBundle};

/// An Enum representing the Unit of the Value - Necessary for parsing and display.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Unit {
    None,
    Volt,
    Ampere,
}

impl Display for Unit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Volt => write!(f, "V"),
            Self::Ampere => write!(f, "A"),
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
    ISource(ISourceBundle),
    ISourcePulse(ISourcePulseBundle),
    ISourceSin(ISourceSinBundle),
    ISourceStep(ISourceStepBundle),
    Gain(GainBundle),
    Integrator(IntegratorBundle),
    Summer(SummerBundle),
    VCVS(VCVSBundle),
    VCCS(VCCSBundle),
    CCCS(CCCSBundle),
    CCVS(CCVSBundle),
}

fn triples4_to_6<T: Copy + Default>(t: Triples<T, 4>) -> Triples<T, 6> {
    let d = t.data();
    Triples::new(&[d[0], d[1], d[2], d[3]])
}

/// Convert Triples<Numeric, N> to Triples<ComplexNumeric, 6>
fn numeric_triples_to_complex<const N: usize>(
    t: &Triples<Numeric, N>,
) -> Triples<ComplexNumeric, 6> {
    let complex_data: [(usize, usize, ComplexNumeric); 6] = t
        .as_slice()
        .iter()
        .take(6)
        .map(|(r, c, v)| (*r, *c, Complex::new(*v, 0.0)))
        .chain(std::iter::repeat((0, 0, Complex::default())))
        .take(6)
        .collect::<Vec<_>>()
        .try_into()
        .unwrap_or_else(|_| [(0, 0, Complex::default()); 6]);
    Triples::new(&complex_data)
}

impl Element {
    /// Returns the constant triples of the element, if applicable.
    pub(crate) fn get_constant_triples(&self) -> Option<Triples<Numeric, 6>> {
        match self {
            Self::VSourceSin(ele) => Some(triples4_to_6(ele.triples())),
            Self::VSource(ele) => Some(triples4_to_6(ele.triples())),
            Self::VSourceStep(ele) => Some(triples4_to_6(ele.triples())),
            Self::Resistor(ele) => Some(triples4_to_6(ele.triples())),
            Self::Gain(ele) => Some(triples4_to_6(ele.triples())), // Gain ist linear und konstant
            Self::Summer(ele) => Some(triples4_to_6(ele.triples())), // Summer ist linear und konstant
            Self::VCVS(ele) => Some(ele.triples()),
            Self::VCCS(ele) => Some(triples4_to_6(ele.triples())),
            Self::CCCS(ele) => Some(triples4_to_6(ele.triples())),
            Self::CCVS(ele) => Some(ele.triples()),
            _ => None,
        }
    }

    /// Returns the constant pairs of the element, if applicable.
    pub(crate) fn get_constant_pairs(&self) -> Option<Pairs<Numeric, 2>> {
        match self {
            Self::VSourceSin(ele) => Some(ele.pairs(None)),
            Self::VSource(ele) => Some(ele.pairs()),
            Self::ISource(ele) => Some(ele.pairs()),
            Self::ISourcePulse(ele) => Some(ele.pairs()),
            _ => None,
        }
    }

    /// Returns the time variant triples of the element, if applicable.
    pub(crate) fn get_time_variant_triples(
        &self,
        delta_t: &Numeric,
    ) -> Option<Triples<Numeric, 4>> {
        match self {
            Self::Capacitor(ele) => Some(ele.triples(Some(delta_t))),
            Self::Inductor(ele) => Some(ele.triples(Some(delta_t))),
            Self::CoupledInductors(ele) => Some(ele.get_time_variant_triples(delta_t)),
            Self::Integrator(ele) => Some(ele.triples(Some(delta_t))),
            _ => None,
        }
    }

    /// Returns the time variant triples of the element using trapezoidal integration.
    pub(crate) fn get_time_variant_triples_trapezoidal(
        &self,
        delta_t: &Numeric,
    ) -> Option<Triples<Numeric, 4>> {
        match self {
            Self::Capacitor(ele) => Some(ele.triples_trapezoidal(delta_t)),
            Self::Inductor(ele) => Some(ele.triples_trapezoidal(delta_t)),
            Self::CoupledInductors(ele) => Some(ele.get_time_variant_triples(delta_t)),
            Self::Integrator(ele) => Some(ele.triples(Some(delta_t))),
            _ => None,
        }
    }

    /// Returns the time variant pairs of the element, if applicable.
    pub(crate) fn get_time_variant_pairs(
        &self,
        time: Option<&Numeric>,
        delta_t: &Numeric,
    ) -> Option<Pairs<Numeric, 2>> {
        match self {
            Self::VSourceSin(ele) => Some(ele.pairs(time)),
            Self::VSourceStep(ele) => Some(ele.pairs(time)),
            Self::VSourcePulse(ele) => Some(ele.pairs(time)),
            Self::ISourceSin(ele) => Some(ele.pairs_at_time(time)),
            Self::ISourceStep(ele) => Some(ele.pairs_at_time(time)),
            Self::ISourcePulse(ele) => Some(ele.pairs_at_time(time)),
            Self::Capacitor(ele) => Some(ele.pairs(delta_t)),
            Self::Inductor(ele) => Some(ele.pairs(delta_t)),
            Self::CoupledInductors(ele) => Some(ele.get_pairs()),
            Self::Integrator(_) => None, // Integrator pairs handled separately with x_vec
            Self::VCVS(_) => None,
            Self::VCCS(_) => None,
            Self::CCCS(_) => None,
            Self::CCVS(_) => None,
            _ => None,
        }
    }

    /// Returns the time variant pairs of the element using BDF multi-step integration, if applicable.
    /// This includes the history contribution from previous time steps.
    pub(crate) fn get_time_variant_pairs_bdf(
        &self,
        time: Option<&Numeric>,
        delta_t: &Numeric,
    ) -> Option<Pairs<Numeric, 2>> {
        match self {
            Self::VSourceSin(ele) => Some(ele.pairs(time)), // Time sources use same method
            Self::VSourceStep(ele) => Some(ele.pairs(time)), // Time sources use same method
            Self::VSourcePulse(ele) => Some(ele.pairs(time)),
            Self::ISourceSin(ele) => Some(ele.pairs_at_time(time)),
            Self::ISourceStep(ele) => Some(ele.pairs_at_time(time)),
            Self::ISourcePulse(ele) => Some(ele.pairs_at_time(time)),
            Self::Capacitor(ele) => Some(ele.pairs_bdf(delta_t)),
            Self::Inductor(ele) => Some(ele.pairs_bdf(delta_t)),
            Self::CoupledInductors(ele) => Some(ele.get_pairs()), // Same as Euler for now
            Self::VCVS(_) => None,
            Self::VCCS(_) => None,
            Self::CCCS(_) => None,
            Self::CCVS(_) => None,
            _ => None,
        }
    }

    /// Returns the time variant pairs of the element using trapezoidal integration, if applicable.
    pub(crate) fn get_time_variant_pairs_trapezoidal(
        &self,
        time: Option<&Numeric>,
        delta_t: &Numeric,
    ) -> Option<Pairs<Numeric, 2>> {
        match self {
            Self::VSourceSin(ele) => Some(ele.pairs(time)), // Time sources use same method
            Self::VSourceStep(ele) => Some(ele.pairs(time)), // Time sources use same method
            Self::VSourcePulse(ele) => Some(ele.pairs(time)),
            Self::ISourceSin(ele) => Some(ele.pairs_at_time(time)),
            Self::ISourceStep(ele) => Some(ele.pairs_at_time(time)),
            Self::ISourcePulse(ele) => Some(ele.pairs_at_time(time)),
            Self::Capacitor(ele) => Some(ele.pairs_trapezoidal(delta_t)),
            Self::Inductor(ele) => Some(ele.pairs_trapezoidal(delta_t)),
            Self::CoupledInductors(ele) => Some(ele.get_pairs()), // Same as Euler for now
            Self::VCVS(_) => None,
            Self::VCCS(_) => None,
            Self::CCCS(_) => None,
            Self::CCVS(_) => None,
            _ => None,
        }
    }

    /// Returns the nonlinear triples. Nonlinear Triples are dependent on Vector x.
    pub(crate) fn get_nonlinear_triples(
        &self,
        x_vec: &[Numeric],
    ) -> Option<Vec<(usize, usize, Numeric)>> {
        fn to_vec<const N: usize>(t: Triples<Numeric, N>) -> Vec<(usize, usize, Numeric)> {
            t.as_slice().to_vec()
        }
        match self {
            Self::Diode(ele) => Some(to_vec(ele.triples(x_vec))),
            Self::Mos0(ele) => Some(to_vec(ele.triples(x_vec))),
            Self::Bjt0(ele) => Some(to_vec(ele.triples(x_vec))),
            Self::Bjt1(ele) => Some(to_vec(ele.triples(x_vec))),
            Self::Jfet0(ele) => Some(to_vec(ele.triples(x_vec))),
            Self::Sw(ele) => Some(to_vec(ele.triples(x_vec))),
            Self::Csw(ele) => Some(to_vec(ele.triples(x_vec, 0.0))),
            Self::VCVS(_) => None,
            Self::VCCS(_) => None,
            Self::CCCS(_) => None,
            Self::CCVS(_) => None,
            _ => None,
        }
    }

    /// Returns the nonlinear pairs of the element, if applicable.
    pub(crate) fn get_nonlinear_pairs(&self, x_vec: &[Numeric]) -> Option<Vec<(usize, Numeric)>> {
        fn to_vec<const N: usize>(p: Pairs<Numeric, N>) -> Vec<(usize, Numeric)> {
            p.as_slice().to_vec()
        }
        match self {
            Self::Diode(ele) => Some(to_vec(ele.pairs(x_vec))),
            Self::Mos0(ele) => Some(to_vec(ele.pairs(x_vec))),
            Self::Bjt0(ele) => Some(to_vec(ele.pairs(x_vec))),
            Self::Bjt1(ele) => Some(to_vec(ele.pairs(x_vec))),
            Self::Jfet0(ele) => Some(to_vec(ele.pairs(x_vec))),
            Self::Sw(ele) => Some(to_vec(ele.pairs(x_vec))),
            Self::Csw(ele) => Some(to_vec(ele.pairs(x_vec, 0.0))),
            Self::VCVS(_) => None,
            Self::VCCS(_) => None,
            Self::CCCS(_) => None,
            Self::CCVS(_) => None,
            _ => None,
        }
    }

    /// Checks if the element is nonlinear.
    pub(crate) const fn is_nonlinear(&self) -> bool {
        matches!(
            self,
            Self::Diode(_)
                | Self::Mos0(_)
                | Self::Bjt0(_)
                | Self::Bjt1(_)
                | Self::Jfet0(_)
                | Self::Sw(_)
                | Self::Csw(_)
                | Self::CoupledInductors(_)
        )
    }

    /// Returns the AC triples. AC Triples are dependent on frequency f.
    pub(crate) fn get_ac_triples(&self, freq: Numeric) -> Option<Triples<ComplexNumeric, 6>> {
        match self {
            Self::Diode(diode) => {
                // Diode should be linearized before AC analysis
                // Use ac_triples() which includes both conductance and capacitive susceptance
                Some(triples4_to_6(diode.ac_triples(freq)))
            }
            Self::Mos0(mos) => Some(triples4_to_6(mos.ac_triples())),
            Self::Bjt0(bjt) => {
                // BJT should be linearized before AC analysis
                // Use triples() which checks ac_mode internally
                Some(numeric_triples_to_complex(&bjt.triples(&[])))
            }
            Self::Bjt1(_) => None,
            Self::Jfet0(jfet) => Some(numeric_triples_to_complex(&jfet.triples(&[]))),
            Self::Sw(sw) => Some(numeric_triples_to_complex(&sw.triples(&[]))),
            Self::Csw(csw) => Some(numeric_triples_to_complex(&csw.triples(&[], 0.0))),
            Self::Capacitor(cap) => Some(triples4_to_6(cap.ac_triples(freq))),
            Self::Inductor(ind) => Some(triples4_to_6(ind.ac_triples(freq))),
            Self::CoupledInductors(coupled) => Some(triples4_to_6(coupled.get_ac_triples(freq))),
            Self::Resistor(res) => Some(triples4_to_6(res.ac_triples())),
            Self::VSource(vsource) => Some(triples4_to_6(vsource.ac_triples())),
            Self::VSourceStep(_) => None,
            Self::VSourcePulse(_) => None,
            Self::VSourceSin(_) => None,
            Self::ISource(_) => None,
            Self::ISourcePulse(_) => None,
            Self::ISourceSin(_) => None,
            Self::ISourceStep(_) => None,
            Self::Gain(gain) => Some(triples4_to_6(gain.ac_triples())),
            Self::Integrator(ele) => Some(triples4_to_6(ele.ac_triples(freq))),
            Self::Summer(ele) => Some(triples4_to_6(ele.ac_triples())),
            Self::VCVS(vcvs) => Some(vcvs.ac_triples()),
            Self::VCCS(vccs) => Some(triples4_to_6(vccs.ac_triples())),
            Self::CCCS(cccs) => Some(triples4_to_6(cccs.ac_triples())),
            Self::CCVS(ccvs) => Some(ccvs.ac_triples()),
        }
    }

    /// Returns the AC pairs of the element, if applicable.
    pub(crate) fn get_ac_pairs(&self, _: Numeric) -> Option<Pairs<ComplexNumeric, 2>> {
        match self {
            Self::Diode(_) => None,
            Self::Mos0(_) => None,
            Self::Bjt0(_) => None,
            Self::Bjt1(_) => None,
            Self::Jfet0(_) => None,
            Self::Sw(_) => None,
            Self::Csw(_) => None,
            Self::Capacitor(_) => None,
            Self::Inductor(_) => None,
            Self::Resistor(_) => None,
            Self::VSource(ele) => Some(ele.ac_pairs()),
            Self::VSourceStep(ele) => Some(ele.ac_pairs()),
            Self::VSourcePulse(_) => None,
            Self::VSourceSin(_) => None,
            Self::CoupledInductors(_) => None,
            Self::VCVS(_) => None,
            Self::VCCS(_) => None,
            Self::CCCS(_) => None,
            Self::CCVS(_) => None,
            Self::ISource(_) => None,
            Self::ISourcePulse(_) => None,
            Self::ISourceSin(_) => None,
            Self::ISourceStep(_) => None,
            Self::Gain(_) => None,
            Self::Integrator(_) => None,
            Self::Summer(_) => None,
        }
    }

    /// Returns the name of the element.
    pub(crate) fn name(&self) -> Arc<str> {
        match self {
            Self::Capacitor(ele) => ele.name(),
            Self::Inductor(ele) => ele.name(),
            Self::Resistor(ele) => ele.name(),
            Self::Diode(ele) => ele.name(),
            Self::Mos0(ele) => ele.name(),
            Self::Bjt0(ele) => ele.name(),
            Self::Bjt1(ele) => ele.name(),
            Self::Jfet0(ele) => ele.name(),
            Self::Sw(ele) => ele.name(),
            Self::Csw(ele) => ele.name(),
            Self::VSource(ele) => ele.name(),
            Self::VSourceStep(ele) => ele.name(),
            Self::VSourcePulse(ele) => ele.name(),
            Self::VSourceSin(ele) => ele.name(),
            Self::ISource(ele) => ele.name(),
            Self::ISourcePulse(ele) => ele.name(),
            Self::ISourceSin(ele) => ele.name(),
            Self::ISourceStep(ele) => ele.name(),
            Self::Gain(ele) => ele.name(),
            Self::Integrator(ele) => ele.name(),
            Self::Summer(ele) => ele.name(),
            Self::VCVS(ele) => ele.name(),
            Self::VCCS(ele) => ele.name(),
            Self::CCCS(ele) => ele.name(),
            Self::CCVS(ele) => ele.name(),
            Self::CoupledInductors(ele) => ele.name(),
        }
    }

    /// Returns the indices of the triples for the element.
    pub(crate) fn get_triple_indices(&self) -> Option<Vec<(usize, usize)>> {
        fn to_vec<const N: usize>(idx: TripleIdx<N>) -> Vec<(usize, usize)> {
            idx.as_slice().to_vec()
        }
        match self {
            Self::Capacitor(ele) => ele.triple_idx().map(to_vec),
            Self::Inductor(ele) => ele.triple_idx().map(to_vec),
            Self::CoupledInductors(ele) => ele.get_triple_indices().map(to_vec),
            Self::Resistor(ele) => ele.triple_idx().map(to_vec),
            Self::Diode(ele) => ele.triple_idx().map(to_vec),
            Self::Mos0(ele) => ele.triple_idx().map(to_vec),
            Self::Bjt0(ele) => ele.triple_idx().map(to_vec),
            Self::Bjt1(ele) => ele.triple_idx().map(to_vec),
            Self::Jfet0(ele) => ele.triple_idx().map(to_vec),
            Self::Sw(ele) => ele.triple_idx().map(to_vec),
            Self::Csw(ele) => ele.triple_idx().map(to_vec),
            Self::VSource(ele) => ele.triple_idx().map(to_vec),
            Self::VSourceStep(ele) => ele.triple_idx().map(to_vec),
            Self::VSourcePulse(ele) => ele.triple_idx().map(to_vec),
            Self::VSourceSin(ele) => ele.triple_idx().map(to_vec),
            Self::Gain(ele) => ele.triple_idx().map(to_vec),
            Self::Integrator(ele) => ele.triple_idx().map(to_vec),
            Self::Summer(ele) => ele.triple_idx().map(to_vec),
            Self::VCVS(ele) => ele.triple_idx().map(to_vec),
            Self::VCCS(ele) => ele.triple_idx().map(to_vec),
            Self::CCCS(ele) => ele.triple_idx().map(to_vec),
            Self::CCVS(ele) => ele.triple_idx().map(to_vec),
            Self::ISource(_) => None,
            Self::ISourcePulse(_) => None,
            Self::ISourceSin(_) => None,
            Self::ISourceStep(_) => None,
        }
    }
    /// Returns the indices of the complex triples for the element.
    pub(crate) fn get_cplx_triple_indices(&self) -> Option<Vec<(usize, usize)>> {
        fn to_vec<const N: usize>(idx: TripleIdx<N>) -> Vec<(usize, usize)> {
            idx.as_slice().to_vec()
        }
        match self {
            Self::Diode(_) => None,
            Self::Mos0(mos) => mos.triple_idx().map(to_vec),
            Self::Bjt0(_) => None,
            Self::Bjt1(_) => None,
            Self::Jfet0(_) => None,
            Self::Sw(_) => None,
            Self::Csw(_) => None,
            Self::Capacitor(cap) => cap.triple_idx().map(to_vec),
            Self::Inductor(ind) => ind.triple_idx().map(to_vec),
            Self::CoupledInductors(coupled) => coupled.get_cplx_triple_indices().map(to_vec),
            Self::Resistor(res) => res.triple_idx().map(to_vec),
            Self::VSource(vsource) => vsource.triple_idx().map(to_vec),
            Self::VSourceStep(vsource) => vsource.triple_idx().map(to_vec),
            Self::VSourcePulse(vsource) => vsource.triple_idx().map(to_vec),
            Self::VSourceSin(vsource) => vsource.triple_idx().map(to_vec),
            Self::Gain(ele) => ele.triple_idx().map(to_vec),
            Self::Integrator(ele) => ele.triple_idx().map(to_vec),
            Self::Summer(ele) => ele.triple_idx().map(to_vec),
            Self::VCVS(ele) => ele.triple_idx().map(to_vec),
            Self::VCCS(ele) => ele.triple_idx().map(to_vec),
            Self::CCCS(ele) => ele.triple_idx().map(to_vec),
            Self::CCVS(ele) => ele.triple_idx().map(to_vec),
            Self::ISource(_) => None,
            Self::ISourcePulse(_) => None,
            Self::ISourceSin(_) => None,
            Self::ISourceStep(_) => None,
        }
    }

    /// Setup coupled inductors by setting their node indices
    /// This should be called after all elements are parsed and before simulation
    /// Returns a list of validation errors, if any
    pub fn setup_coupled_inductors(elements: &mut [Self]) -> Vec<String> {
        let mut errors = Vec::new();

        // First, collect all inductor names, node indices, and values.
        let mut inductor_map: HashMap<Arc<str>, (Option<usize>, Option<usize>, Numeric)> =
            HashMap::new();

        elements.iter().for_each(|element| {
            if let Self::Inductor(ind) = element {
                let inductor_data = create_inductor_map_entry(ind);
                inductor_map.insert(ind.name.clone(), inductor_data);
            }
        });

        // Then, set up the coupled inductors with the node indices and mutual inductance.
        elements.iter_mut().for_each(|element| {
            if let Self::CoupledInductors(coupled) = element {
                validate_and_setup_coupled_inductor(coupled, &inductor_map, &mut errors);
            }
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

/// Helper function to validate and setup a single coupled inductor
/// This reduces nesting complexity by extracting the validation logic
fn validate_and_setup_coupled_inductor(
    coupled: &mut CoupledInductorsBundle,
    inductor_map: &InductorMap,
    errors: &mut Vec<String>,
) {
    let coupled_name = coupled.name();
    let inductor1_name = coupled.inductor1();
    let inductor2_name = coupled.inductor2();

    // Validate coupling factor
    validate_coupling_factor(coupled, &coupled_name, errors);

    // Check if referenced inductors exist
    let Some(&(node0_idx1, node1_idx1, l1)) = inductor_map.get(&inductor1_name) else {
        errors.push(format!(
            "Coupled inductors '{coupled_name}': Referenced inductor '{inductor1_name}' not found"
        ));
        return;
    };

    let Some(&(node0_idx2, node1_idx2, l2)) = inductor_map.get(&inductor2_name) else {
        errors.push(format!(
            "Coupled inductors '{coupled_name}': Referenced inductor '{inductor2_name}' not found"
        ));
        return;
    };

    // Check if inductors are distinct
    if inductor1_name == inductor2_name {
        errors.push(format!(
            "Coupled inductors '{coupled_name}': Inductor '{inductor1_name}' cannot be coupled to itself"
        ));
        return;
    }

    // Validate that inductors have proper node connections
    validate_inductor_connections(
        &coupled_name,
        &inductor1_name,
        node0_idx1,
        node1_idx1,
        errors,
    );

    validate_inductor_connections(
        &coupled_name,
        &inductor2_name,
        node0_idx2,
        node1_idx2,
        errors,
    );

    // Set node indices and compute mutual inductance if both inductors are valid.
    if has_valid_connections(node0_idx1, node1_idx1)
        && has_valid_connections(node0_idx2, node1_idx2)
    {
        coupled.set_node_indices(
            Some(node0_idx1.unwrap_or(0)),
            Some(node1_idx1.unwrap_or(0)),
            Some(node0_idx2.unwrap_or(0)),
            Some(node1_idx2.unwrap_or(0)),
        );
        coupled.calculate_mutual_inductance(l1, l2);
    }
}

/// Validate coupling factor is within valid range (0 < k < 1)
fn validate_coupling_factor(
    coupled: &CoupledInductorsBundle,
    coupled_name: &Arc<str>,
    errors: &mut Vec<String>,
) {
    let coupling_factor = coupled.coupling_factor();
    if coupling_factor <= Numeric::zero() || coupling_factor >= Numeric::one() {
        errors.push(format!(
            "Coupled inductors '{coupled_name}': Invalid coupling factor {coupling_factor}. Must be 0 < k < 1"
        ));
    }
}

/// Validate that an inductor has at least one node connection
fn validate_inductor_connections(
    coupled_name: &Arc<str>,
    inductor_name: &Arc<str>,
    node0_idx: Option<usize>,
    node1_idx: Option<usize>,
    errors: &mut Vec<String>,
) {
    if node0_idx.is_none() && node1_idx.is_none() {
        errors.push(format!(
            "Coupled inductors '{coupled_name}': Inductor '{inductor_name}' has no node connections"
        ));
    }
}

/// Check if an inductor has valid connections (at least one node)
const fn has_valid_connections(node0_idx: Option<usize>, node1_idx: Option<usize>) -> bool {
    node0_idx.is_some() || node1_idx.is_some()
}

/// Helper function to create inductor map entry data
/// Extracts node indices and value from an inductor into a tuple
fn create_inductor_map_entry(ind: &InductorBundle) -> (Option<usize>, Option<usize>, Numeric) {
    (ind.node0_idx(), ind.node1_idx(), ind.value)
}

#[cfg(test)]
mod tests;
