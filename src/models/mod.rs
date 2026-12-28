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
//! - **`get_stamp_indices()`**: Sparsity pattern for matrix assembly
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

use crate::sim::integration::CompanionCoeffs;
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
pub use self::isource_sine::ISourceSinBundle;
pub use self::isource_step::ISourceStepBundle;
pub use self::jfet::Jfet0Bundle;
pub use self::model_kind::ModelKind;
pub use self::mosfet::Mos0Bundle;
pub use self::pairs::Pairs;
pub use self::resistor::ResistorBundle;
pub use self::summer::SummerBundle;
pub use self::switch::{CswBundle, SwBundle};
pub use self::triples::{StampIndices, Triples};
pub use self::vsource::VSourceBundle;
pub use self::vsource_pulse::VSourcePulseBundle;
pub use self::vsource_sine::VSourceSinBundle;
pub use self::vsource_step::VSourceStepBundle;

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
            | Self::CCVS(_) => ModelKind::Linear,
            // Stamps that change with frequency or time step.
            Self::Capacitor(_)
            | Self::Inductor(_)
            | Self::CoupledInductors(_)
            | Self::Integrator(_)
            | Self::VSourceSin(_)
            | Self::VSourceStep(_)
            | Self::VSourcePulse(_)
            | Self::ISourceSin(_)
            | Self::ISourceStep(_)
            | Self::ISourcePulse(_) => ModelKind::LinearReactive,
            // Stamps that depend on the solution.
            Self::Bjt1(_) | Self::Sw(_) | Self::Csw(_) => ModelKind::Nonlinear,
            // Solution-dependent and frequency-dependent (junction capacitance).
            Self::Bjt0(_) | Self::Mos0(_) | Self::Jfet0(_) | Self::Diode(_) => {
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

#[cfg(test)]
fn triples_to_16<T: Copy + Default, const N: usize>(t: Triples<T, N>) -> Triples<T, 16> {
    // Only convert the valid entries: `data()` exposes the full fixed
    // capacity, whose unfilled slots default to (0, 0, T::default()) and
    // would inject phantom stamps at (0, 0).
    let d = t.as_slice();
    Triples::new(d)
}

#[cfg(test)]
fn pairs2_to_4<T: Copy + Default>(p: Pairs<T, 2>) -> Pairs<T, 4> {
    let d = p.as_slice();
    match d {
        [a, b] => Pairs::new(&[*a, *b]),
        [a] => Pairs::new(&[*a]),
        _ => Pairs::new(&[]),
    }
}

/// Convert Triples<Numeric, N> to Triples<ComplexNumeric, 16>.
///
/// Only the valid entries are converted: padding the fixed-capacity array
/// with `(0, 0)` defaults would inject phantom stamps at `(0, 0)`.
/// Test-only: the AC migration (slice 2) moved the production stamp path
/// into the store.
#[cfg(test)]
fn numeric_triples_to_complex<const N: usize>(
    t: &Triples<Numeric, N>,
) -> Triples<ComplexNumeric, 16> {
    let complex_data: Vec<(usize, usize, ComplexNumeric)> = t
        .as_slice()
        .iter()
        .take(16)
        .map(|&(r, c, v)| (r, c, Complex::new(v, 0.0)))
        .collect();
    Triples::new(&complex_data)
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

/// Stamp contributions of one element: matrix (A) entries and right-hand
/// side (b) entries.
///
/// Fixed-capacity, so stamping never allocates in the Newton hot loop.
/// Both parts come from a single model evaluation, so work shared between the
/// Jacobian and the companion currents is done only once.
#[cfg(test)]
#[derive(Debug, Clone, PartialEq)]
pub struct Stamps {
    triples: Triples<Numeric, MAX_STAMP_TRIPLES>,
    pairs: Pairs<Numeric, MAX_STAMP_PAIRS>,
}

/// Maximum matrix entries one element stamps (MOSFET nonlinear stamps).
#[cfg(test)]
const MAX_STAMP_TRIPLES: usize = 48;
/// Maximum right-hand-side entries one element stamps.
#[cfg(test)]
const MAX_STAMP_PAIRS: usize = 16;

#[cfg(test)]
impl Stamps {
    /// Build stamps from fixed-size model contributions.
    fn new<const TN: usize, const PN: usize>(
        (triples, pairs): (Triples<Numeric, TN>, Pairs<Numeric, PN>),
    ) -> Self {
        Self {
            triples: Triples::new(triples.as_slice()),
            pairs: Pairs::new(pairs.as_slice()),
        }
    }

    /// Combine optional fixed-size parts; `None` when both are absent.
    fn from_parts<const TN: usize, const PN: usize>(
        triples: Option<Triples<Numeric, TN>>,
        pairs: Option<Pairs<Numeric, PN>>,
    ) -> Option<Self> {
        (triples.is_some() || pairs.is_some()).then(|| Self {
            triples: triples.map_or_else(|| Triples::new(&[]), |t| Triples::new(t.as_slice())),
            pairs: pairs.map_or_else(|| Pairs::new(&[]), |p| Pairs::new(p.as_slice())),
        })
    }

    /// Matrix entries.
    pub fn triples(&self) -> &[(usize, usize, Numeric)] {
        self.triples.as_slice()
    }

    /// Right-hand-side entries.
    pub fn pairs(&self) -> &[(usize, Numeric)] {
        self.pairs.as_slice()
    }
}

impl Element {
    /// Returns the constant triples of the element, if applicable.
    ///
    /// Test-only: the production constant stamps come from the store families
    /// (slice 3b deleted the `Vec<Element>` walk that used this).
    #[cfg(test)]
    pub(crate) fn get_constant_triples(&self) -> Option<Triples<Numeric, 16>> {
        match self {
            Self::VSourceSin(ele) => Some(triples_to_16(ele.triples())),
            Self::VSource(ele) => Some(triples_to_16(ele.triples())),
            Self::VSourceStep(ele) => Some(triples_to_16(ele.triples())),
            Self::VSourcePulse(ele) => Some(triples_to_16(ele.triples())),
            Self::Resistor(ele) => Some(triples_to_16(ele.triples())),
            Self::Gain(ele) => Some(triples_to_16(ele.triples())), // Gain ist linear und konstant
            Self::Summer(ele) => Some(triples_to_16(ele.triples())), // Summer ist linear und konstant
            Self::VCVS(ele) => Some(triples_to_16(ele.triples())),
            Self::VCCS(ele) => Some(triples_to_16(ele.triples())),
            Self::CCCS(ele) => Some(triples_to_16(ele.triples())),
            Self::CCVS(ele) => Some(triples_to_16(ele.triples())),
            _ => None,
        }
    }

    /// Returns the constant pairs of the element, if applicable.
    ///
    /// Test-only: the production constant pairs come from the store families
    /// (slice 3b deleted the `Vec<Element>` walk). Time-dependent sources
    /// provide their DC/initial value through the time-variant path
    /// (`time = None`); stamping it here too would count it twice.
    #[cfg(test)]
    pub(crate) fn get_constant_pairs(&self) -> Option<Pairs<Numeric, 2>> {
        match self {
            Self::VSource(ele) => Some(ele.pairs()),
            Self::ISource(ele) => Some(ele.pairs()),
            _ => None,
        }
    }

    /// Returns the time variant triples of the element, if applicable.
    ///
    /// Test-only: the production reactive stamps come from the store families
    /// (slice 3b deleted the `Vec<Element>` walk). The coherence test still
    /// exercises this dispatch.
    #[cfg(test)]
    pub(crate) fn get_time_variant_triples(
        &self,
        coeffs: &CompanionCoeffs,
    ) -> Option<Triples<Numeric, 16>> {
        match self {
            Self::Capacitor(ele) => Some(triples_to_16(ele.triples(coeffs))),
            Self::Inductor(ele) => Some(triples_to_16(ele.triples(coeffs))),
            Self::CoupledInductors(ele) => Some(ele.get_time_variant_triples(coeffs)),
            Self::Integrator(ele) => Some(triples_to_16(ele.triples(coeffs))),
            _ => None,
        }
    }

    /// Returns the time variant pairs of the element, if applicable.
    ///
    /// Test-only: see [`Self::get_time_variant_triples`].
    #[cfg(test)]
    pub(crate) fn get_time_variant_pairs(
        &self,
        time: Option<&Numeric>,
        coeffs: &CompanionCoeffs,
    ) -> Option<Pairs<Numeric, 4>> {
        match self {
            Self::VSourceSin(ele) => Some(pairs2_to_4(ele.pairs(time))),
            Self::VSourceStep(ele) => Some(pairs2_to_4(ele.pairs(time))),
            Self::VSourcePulse(ele) => Some(pairs2_to_4(ele.pairs(time))),
            Self::ISourceSin(ele) => Some(pairs2_to_4(ele.pairs_at_time(time))),
            Self::ISourceStep(ele) => Some(pairs2_to_4(ele.pairs_at_time(time))),
            Self::ISourcePulse(ele) => Some(pairs2_to_4(ele.pairs_at_time(time))),
            Self::Capacitor(ele) => Some(pairs2_to_4(ele.pairs(coeffs))),
            Self::Inductor(ele) => Some(pairs2_to_4(ele.pairs(coeffs))),
            Self::CoupledInductors(ele) => Some(ele.get_pairs(coeffs)),
            _ => None,
        }
    }

    /// Returns the time-variant stamp contributions, evaluated once.
    ///
    /// Test-only: the production path stamps reactive contributions from the
    /// store; this dispatch backs the per-family coherence test (slice 3b).
    #[cfg(test)]
    pub(crate) fn get_time_variant_stamps(
        &self,
        time: Option<&Numeric>,
        coeffs: &CompanionCoeffs,
    ) -> Option<Stamps> {
        Stamps::from_parts(
            self.get_time_variant_triples(coeffs),
            self.get_time_variant_pairs(time, coeffs),
        )
    }

    /// Returns the nonlinear stamp contributions, evaluated once.
    ///
    /// This is the Newton hot path: models that share work between the
    /// Jacobian (triples) and the companion currents (pairs) evaluate it only
    /// once and hand both parts back together. `vt` is the thermal voltage
    /// `k·T/q` of the circuit temperature.
    ///
    /// `coeffs` is the companion context of the analysis: the DC coefficients
    /// in the operating point, the timestep's in transient - models decide
    /// from it which reactive-looking parts they may contribute.
    ///
    /// Test-only: the production Newton hot path stamps from the store
    /// families (slice 3b deleted the `Vec<Element>` walk); this dispatch
    /// backs the allocation + coherence tests.
    #[cfg(test)]
    pub(crate) fn get_nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        vt: Numeric,
        coeffs: &CompanionCoeffs,
        previous: &[Numeric],
    ) -> Option<Stamps> {
        match self {
            Self::Diode(ele) => Some(Stamps::new(
                ele.nonlinear_stamps(x_vec, vt, coeffs, previous),
            )),
            Self::Mos0(ele) => Some(Stamps::new(
                ele.nonlinear_stamps(x_vec, vt, coeffs, previous),
            )),
            Self::Bjt0(ele) => Some(Stamps::new(
                ele.nonlinear_stamps(x_vec, vt, coeffs, previous),
            )),
            Self::Bjt1(ele) => Some(Stamps::new(
                ele.nonlinear_stamps(x_vec, vt, coeffs, previous),
            )),
            Self::Jfet0(ele) => Some(Stamps::new(
                ele.nonlinear_stamps(x_vec, vt, coeffs, previous),
            )),
            Self::Sw(ele) => Some(Stamps::new(ele.nonlinear_stamps(x_vec, coeffs, previous))),
            Self::Csw(ele) => Some(Stamps::new(ele.nonlinear_stamps(x_vec, coeffs, previous))),
            _ => None,
        }
    }

    /// Returns the nonlinear triples. Nonlinear Triples are dependent on Vector x.
    #[cfg(test)]
    pub(crate) fn get_nonlinear_triples(
        &self,
        x_vec: &[Numeric],
        vt: Numeric,
    ) -> Option<Vec<(usize, usize, Numeric)>> {
        self.get_nonlinear_stamps(x_vec, vt, &CompanionCoeffs::dc(), x_vec)
            .map(|stamps| stamps.triples().to_vec())
    }

    /// Returns the nonlinear pairs of the element, if applicable.
    #[cfg(test)]
    pub(crate) fn get_nonlinear_pairs(&self, x_vec: &[Numeric]) -> Option<Vec<(usize, Numeric)>> {
        self.get_nonlinear_stamps(x_vec, UT, &CompanionCoeffs::dc(), x_vec)
            .map(|stamps| stamps.pairs().to_vec())
    }

    /// Applies temperature-dependent model preparation (one-shot, in setup).
    ///
    /// Models that scale parameters by temperature implement this; others
    /// are temperature-independent for now.
    pub(crate) fn apply_temperature(&mut self, temp: Numeric) {
        if let Self::Diode(ele) = self {
            ele.apply_temperature(temp);
        }
    }

    /// Checks if the element is nonlinear.
    ///
    /// Test-only: the production `has_nonlinear_elements` check moved to the
    /// store's per-family `has_nonlinear` (slice 3); this predicate stays for
    /// its characterization tests until the element vector is deleted.
    #[cfg(test)]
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
        )
    }

    /// Returns the frequency-independent AC triples.
    ///
    /// These are assembled once per sweep; only reactive elements
    /// ([`ModelKind::is_reactive`]) contribute frequency-dependent stamps on
    /// top of them. Test-only: the AC migration (slice 2) moved the
    /// production stamp path into the store; this element dispatch is the
    /// dual-write pin's oracle and is deleted with the element vector in
    /// slice 4.
    #[cfg(test)]
    pub(crate) fn get_ac_constant_triples(&self) -> Option<Triples<ComplexNumeric, 16>> {
        match self {
            Self::Diode(diode) => {
                // Diode should be linearized before AC analysis
                // Use the conductance part; the susceptance is frequency-dependent
                Some(triples_to_16(diode.ac_conductance_triples()))
            }
            Self::Mos0(mos) => Some(triples_to_16(mos.ac_triples())),
            Self::Bjt0(bjt) => {
                // BJT should be linearized before AC analysis
                // Use triples() which checks ac_mode internally
                Some(numeric_triples_to_complex(&bjt.triples(&[])))
            }
            Self::Bjt1(bjt) => Some(numeric_triples_to_complex(&bjt.triples(&[]))),
            Self::Jfet0(jfet) => Some(jfet.ac_triples()),
            Self::Sw(sw) => Some(numeric_triples_to_complex(&sw.ac_triples())),
            Self::Csw(csw) => Some(numeric_triples_to_complex(&csw.ac_triples())),
            Self::Resistor(res) => Some(triples_to_16(res.ac_triples())),
            Self::VSource(vsource) => Some(triples_to_16(vsource.ac_triples())),
            Self::VSourceSin(ele) => Some(triples_to_16(ele.ac_triples())),
            Self::VSourceStep(ele) => Some(numeric_triples_to_complex(&ele.triples())),
            Self::VSourcePulse(ele) => Some(triples_to_16(ele.ac_triples())),
            Self::Gain(gain) => Some(triples_to_16(gain.ac_triples())),
            Self::Summer(ele) => Some(triples_to_16(ele.ac_triples())),
            Self::VCVS(vcvs) => Some(triples_to_16(vcvs.ac_triples())),
            Self::VCCS(vccs) => Some(triples_to_16(vccs.ac_triples())),
            Self::CCCS(cccs) => Some(triples_to_16(cccs.ac_triples())),
            Self::CCVS(ccvs) => Some(triples_to_16(ccvs.ac_triples())),
            // Reactive elements have no frequency-independent AC stamp.
            Self::Capacitor(_)
            | Self::Inductor(_)
            | Self::CoupledInductors(_)
            | Self::Integrator(_)
            | Self::ISource(_)
            | Self::ISourcePulse(_)
            | Self::ISourceSin(_)
            | Self::ISourceStep(_) => None,
        }
    }

    /// Returns the frequency-dependent AC triples of one sweep point.
    /// Test-only: see [`Self::get_ac_constant_triples`].
    #[cfg(test)]
    pub(crate) fn get_ac_reactive_triples(
        &self,
        freq: Numeric,
    ) -> Option<Triples<ComplexNumeric, 16>> {
        match self {
            Self::Capacitor(cap) => Some(triples_to_16(cap.ac_triples(freq))),
            Self::Inductor(ind) => Some(triples_to_16(ind.ac_triples(freq))),
            Self::CoupledInductors(coupled) => Some(coupled.get_ac_triples(freq)),
            Self::Integrator(ele) => Some(triples_to_16(ele.ac_triples(freq))),
            Self::Diode(diode) => Some(triples_to_16(diode.ac_susceptance_triples(freq))),
            Self::Jfet0(jfet) => Some(jfet.ac_reactive_triples(freq)),
            Self::Mos0(mos) => Some(mos.ac_reactive_triples(freq)),
            Self::Bjt0(bjt) => Some(bjt.ac_reactive_triples(freq)),
            _ => None,
        }
    }

    /// Returns the AC pairs of the element, if applicable.
    /// Test-only: see [`Self::get_ac_constant_triples`].
    #[cfg(test)]
    pub(crate) fn get_ac_pairs(&self) -> Option<Pairs<ComplexNumeric, 2>> {
        match self {
            Self::VSource(ele) => Some(ele.ac_pairs()),
            Self::VSourceSin(ele) => Some(ele.ac_pairs()),
            Self::VSourceStep(ele) => Some(ele.ac_pairs()),
            Self::VSourcePulse(ele) => Some(ele.ac_pairs()),
            Self::ISourceSin(ele) => Some(ele.ac_pairs()),
            _ => None,
        }
    }

    /// Returns the name of the element.
    pub(crate) fn name(&self) -> Arc<str> {
        element_dispatch!(
            self;
            ele => ele.name();
            all [
                Capacitor, Inductor, CoupledInductors, Resistor, Diode, Mos0, Bjt0,
                Bjt1, Jfet0, Sw, Csw, VSource, VSourceSin, VSourceStep, VSourcePulse,
                ISource, ISourcePulse, ISourceSin, ISourceStep, Gain, Integrator,
                Summer, VCVS, VCCS, CCCS, CCVS,
            ]
        )
    }

    /// Returns the `(row, col)` positions the element stamps into matrix A.
    ///
    /// These are the structural positions only (no values). Test-only: the
    /// production sparsity pattern moved to the store's `stamp_patterns`
    /// (slice 3b); this AoS dispatch is the equivalence test's oracle and the
    /// pattern-completeness characterization, deleted with the element vector.
    #[cfg(test)]
    pub(crate) fn get_stamp_indices(&self) -> Option<Vec<(usize, usize)>> {
        fn to_vec<const N: usize>(idx: StampIndices<N>) -> Vec<(usize, usize)> {
            idx.as_slice().to_vec()
        }
        element_dispatch!(
            self;
            ele => ele.stamp_indices().map(to_vec);
            extra CoupledInductors => ele.get_stamp_indices().map(to_vec);
            some [
                Capacitor, Inductor, Resistor, Diode, Mos0, Bjt0, Bjt1, Jfet0, Sw,
                Csw, VSource, VSourceStep, VSourcePulse, VSourceSin, Gain,
                Integrator, Summer, VCVS, VCCS, CCCS, CCVS,
            ]
            none [ISource, ISourcePulse, ISourceSin, ISourceStep]
        )
    }

    /// Returns the `(row, col)` positions the element stamps into the
    /// complex matrix during AC analysis.
    ///
    /// The declared complex pattern must be a superset of every position the
    /// element can stamp during AC analysis. Nonlinear devices (Diode, Bjt0,
    /// Jfet0, Sw, Csw) contribute no complex entries in nonlinear mode, but
    /// after small-signal linearization their AC admittance stamps land on
    /// the same terminal positions as the real stamps - so they declare
    /// their `stamp_indices` here. Bjt1 has no AC path and stays excluded.
    ///
    /// Test-only: see [`Self::get_stamp_indices`].
    #[cfg(test)]
    pub(crate) fn get_cplx_stamp_indices(&self) -> Option<Vec<(usize, usize)>> {
        fn to_vec<const N: usize>(idx: StampIndices<N>) -> Vec<(usize, usize)> {
            idx.as_slice().to_vec()
        }
        element_dispatch!(
            self;
            ele => ele.stamp_indices().map(to_vec);
            extra CoupledInductors => ele.get_cplx_stamp_indices().map(to_vec);
            some [
                Mos0, Capacitor, Inductor, Resistor, VSource, VSourceStep,
                VSourcePulse, VSourceSin, Gain, Integrator, Summer, VCVS, VCCS,
                CCCS, CCVS, Diode, Bjt0, Jfet0, Sw, Csw,
            ]
            none [Bjt1, ISource, ISourcePulse, ISourceSin, ISourceStep]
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
