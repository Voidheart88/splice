//! # Simulation Engine Module
//!
//! This module provides the core simulation engine and control structures for Splice.
//! It orchestrates the complete simulation workflow from circuit setup through solution.
//!
//! ## Architecture Overview
//!
//! The simulation flow follows this pipeline:
//!
//! ```text
//! Simulation → Simulator → Solver → Results
//!     ↓          ↓          ↓        ↓
//!  Circuit    Control    Linear   Output
//!  Definition Engine    System   Data
//! ```
//!
//! ## Key Types
//!
//! - **`Simulator<SO>`**: Main simulation engine that manages the solution process.
//!   Generic over solver type `SO` (e.g., `FaerSolver`, `NalgebraSolver`).
//!
//! - **`SimulationCommand`**: Analysis type specification (OP, TRAN, AC, DC).
//!
//! - **`SimulationOption`**: Configuration parameters (timestep, tolerance, integration method).
//!
//! - **`SimulationResults`**: Container for simulation output data.
//!
//! ## Data Flow
//!
//! 1. **Setup**: `Simulation` is converted into `Simulator` with solver backend
//! 2. **Matrix Build**: Elements contribute to system matrix A and vector b via `stamp()`
//! 3. **Solve**: Solver computes x where A·x = b
//! 4. **Post-process**: Results are collected and returned
//!
//! ## Integration Methods
//!
//! For transient analysis, Splice supports multiple numerical integration methods:
//!
//! - **Backward Euler (BE)**: First-order, L-stable, default choice
//! - **Trapezoidal (TRAP)**: Second-order, A-stable, no numerical damping
//! - **BDF/Gear**: Multi-step, higher-order accuracy for stiff circuits
//!
//! For detailed comparison and selection guidance, see
//! [`docs/integration.md`](../../docs/integration.md).
//!
//! ## Example
//!
//! ```rust,no_run
//! use splice::api::{Schematic, SimOptions, simulate};
//! use splice::Element;
//!
//! // Build circuit
//! let mut schematic = Schematic::new();
//! schematic.add_element(Element::vsource("V1", "0", "in", 5.0))?;
//! schematic.add_element(Element::resistor("R1", "in", "out", 1000.0))?;
//! schematic.add_element(Element::capacitor("C1", "out", "0", 1e-6))?;
//!
//! // Configure transient simulation
//! let mut options = SimOptions::new();
//! options.tran(1e-6, 1e-3); // 1µs step, 1ms stop
//!
//! // Run simulation
//! let results = simulate(&schematic, &options)?;
//!
//! // Extract waveform
//! if let Some(waveform) = results.transient("out") {
//!     for (time, voltage) in waveform {
//!         println!("t={:.6}s, V={:.3}V", time, voltage);
//!     }
//! }
//! # Ok::<(), splice::api::SimError>(())
//! ```
//!
//! ## See Also
//!
//! - [`API_GUIDE.md`](../../docs/notes/API_GUIDE.md) - Public API documentation
//! - [`docs/integration.md`](../../docs/integration.md) - Integration method comparison
//! - [`crate::models`] - Circuit element definitions

pub mod commands;
// `pub` (not `pub(crate)`): the external benchmarks build
// `SimulationOption`/`IntegrationMethodEnum` through this module
// (documented in docs/notes/architecture.md, Tier 2).
pub mod integration;
pub mod newton_armijo;
pub mod newton_profiling;
// `pub`: re-exported at `sim::SimulationOption` for the public API and
// the external benchmarks.
pub mod options;
// `pub`: `main.rs` converts a `Simulation` into `SimulationResults` through
// this module's public re-export path.
pub mod pipeline;
pub mod preparation;
pub mod simulation_result;

mod ac;
pub mod autotune;
mod dc;
mod op;
mod tran;

use std::collections::HashMap;
use std::fmt::{self, Debug};
use std::sync::Arc;

use miette::Diagnostic;
use num::{Complex, One, Zero};
use thiserror::Error;

use crate::frontends::FrontendError;
use crate::models::bjt::BJTACParams;
use crate::models::jfet::jfet0::JFETACParams;
use crate::models::model_kind::ModelKind;
use crate::models::mosfet::MOSFETACParams;
use crate::models::{
    Bjt0Bundle, CapacitorBundle, DiodeBundle, InductorBundle, Pairs, Stamps, Triples, VSourceBundle,
};
use crate::prelude::*;
use crate::sim::integration::CompanionCoeffs;
use crate::sim::newton_armijo::NewtonArmijo;

// Re-export for convenience
pub use commands::SimulationCommand;
pub use options::SimulationOptions;
#[cfg(feature = "bench-internals")]
pub use options::{IntegrationMethodEnum, SimulationOption};
pub use preparation::PreparedSimulation;
// Note: NewtonArmijo and ArmijoParameters are now pub(crate) - internal only

#[cfg(feature = "profiling")]
use crate::sim::newton_profiling::get_profile;
use crate::solver::{PatternReady, SolverState};
use crate::spot::*;
use ac::AcSimulation;
use dc::DcSimulation;
use op::OpSimulation;
use tran::TranSimulation;

#[derive(Debug, Error, Diagnostic)]
pub enum SimulatorError {
    #[error("{0}")]
    SolverFailure(SolverError),

    #[error("The Simulation did not converge after {max_iter} steps (abstol={tol})")]
    #[diagnostic(help(
        "Try increasing maxiter or abstol (current: {tol}) or check for unstable elements"
    ))]
    NonConvergentMaxIter { max_iter: usize, tol: Numeric },

    #[error("Voltage source {0} not found")]
    #[diagnostic(help("Check the source in your .dc command"))]
    VoltageSourceNotFound(String),

    #[error("{0}")]
    #[diagnostic(help("Check your circuit for coupling errors"))]
    CircuitError(String),

    /// An element's stamps contradict its declared capability kind.
    #[error("Inconsistent model classification: {0}")]
    #[diagnostic(help(
        "A model stamps a contribution its ModelKind does not declare - this is a classification bug"
    ))]
    ModelKindMismatch(String),

    /// Error raised while preparing the parsed simulation.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Preparation(#[from] FrontendError),
}

impl From<SolverError> for SimulatorError {
    fn from(error: SolverError) -> Self {
        Self::SolverFailure(error)
    }
}

pub struct Simulator<SO: Solver> {
    /// The elements in the circuit.
    elements: Vec<Element>,
    /// The per-family structure-of-arrays device store, built once from the
    /// elements after setup. Adapter era: families enter the store only when
    /// their data is immutable after setup (resistors today) - the elements
    /// stay the source of truth for every non-migrated path.
    store: crate::models::Elements,
    /// Capability kind per element, resolved once at initialization.
    model_kinds: Vec<ModelKind>,
    /// The simulation commands to be executed.
    commands: Vec<SimulationCommand>,
    /// The typed simulation settings for the backend.
    pub(crate) settings: SimulationOptions,
    /// The variables used in the simulation.
    vars: Vec<Variable>,
    /// The solver backend, with its sparsity pattern initialized.
    pub(crate) solver: SolverState<SO, PatternReady>,
    /// Scratch for the floating-node detection in `add_gmin_rshunt`, sized
    /// once at construction so the repeated assemblies stay allocation-free.
    floating_scratch: std::cell::RefCell<Vec<bool>>,
    /// Reusable triplet buffer for the store families' stamps, so the
    /// repeated assemblies stay allocation-free.
    triplet_scratch: std::cell::RefCell<Vec<(usize, usize, Numeric)>>,
    /// Reusable right-hand-side buffer for the store families' stamps.
    pair_scratch: std::cell::RefCell<Vec<(usize, Numeric)>>,
}

impl<SO: Solver> Simulator<SO> {
    pub fn run(&mut self) -> Result<SimulationResults, SimulatorError> {
        // Move the commands out instead of cloning them; restored afterwards.
        let commands = std::mem::take(&mut self.commands);
        let results = commands
            .iter()
            .map(|com| self.execute_command(com))
            .collect::<Result<Vec<_>, _>>();
        self.commands = commands;
        let results = results?;

        Ok(SimulationResults {
            variables: VariableTable::new(&self.vars),
            results,
        })
    }

    fn execute_command(&mut self, comm: &SimulationCommand) -> Result<Sim, SimulatorError> {
        let res = match comm {
            SimulationCommand::Op => self.run_op()?,
            SimulationCommand::Tran(tstep, tstop) => self.run_tran(tstep, tstop)?,
            SimulationCommand::Ac(sweep) => self.run_ac(sweep)?,
            SimulationCommand::Dc(vs, vstart, vstop, vstep, optional) => {
                self.run_dc(vs, vstart, vstop, vstep, optional)?
            }
        };
        Ok(res)
    }

    fn has_nonlinear_elements(&self) -> bool {
        self.elements.iter().any(|element| element.is_nonlinear())
    }

    /// Pair each solution entry with its variable index.
    fn add_var_name(solution: Vec<Numeric>) -> Vec<(usize, Numeric)> {
        solution.into_iter().enumerate().collect()
    }

    /// Pair each complex solution entry with its variable index.
    fn add_complex_var_name(solution: Vec<Complex<Numeric>>) -> Vec<(usize, Complex<Numeric>)> {
        solution.into_iter().enumerate().collect()
    }

    fn find_op(&mut self) -> Result<Vec<(usize, Numeric)>, SimulatorError> {
        self.find_op_with_guess(None)
    }

    /// Operating point from an optional warm start (e.g. the previous sweep
    /// point), falling back to the generated initial guess.
    fn find_op_with_guess(
        &mut self,
        guess: Option<Vec<Numeric>>,
    ) -> Result<Vec<(usize, Numeric)>, SimulatorError> {
        if !self.has_nonlinear_elements() {
            let system = self.assemble_dc();
            let x_vec = self.solver.solve(&system)?.to_vec();
            return Ok(Self::add_var_name(x_vec));
        }

        // Use Newton-Raphson with Armijo step size control for global convergence
        let armijo_solver = NewtonArmijo::new();
        let x = guess.unwrap_or_else(|| self.generate_initial_guess());
        let x_current = match armijo_solver.solve(&mut *self, x.clone()) {
            Ok(solution) => solution,
            Err(SimulatorError::NonConvergentMaxIter { .. }) => {
                // Plain Newton failed: retry along a gmin homotopy.
                log::info!("operating point did not converge - starting gmin stepping");
                self.gmin_stepping(&armijo_solver, x)?
            }
            Err(error) => return Err(error),
        };

        // Profiling builds report the Newton-Raphson statistics of every
        // operating point; without the feature this block does not exist.
        #[cfg(feature = "profiling")]
        {
            let profile = get_profile();
            if profile.iterations > 0 {
                profile.print_report("Nonlinear OP Analysis");
            }
        }

        Ok(Self::add_var_name(x_current))
    }

    /// Solve the operating point with a gmin homotopy after plain Newton
    /// failed.
    ///
    /// Starts at `max(gmin, GMIN_STEP_START)` (an easy, strongly regularized
    /// system), lowers the shunt conductance towards the configured gmin and
    /// warm-starts every step with the previous solution. A failed step
    /// shrinks the step factor instead of aborting; `GMIN_STEP_BUDGET` bounds
    /// the total effort. The configured gmin is restored afterwards.
    fn gmin_stepping(
        &mut self,
        armijo: &NewtonArmijo,
        x: Vec<Numeric>,
    ) -> Result<Vec<Numeric>, SimulatorError> {
        let target = self.settings.gmin;
        let mut last_good = target.max(GMIN_STEP_START);
        let mut next = last_good;
        let mut x = x;
        let mut step = GMIN_STEP_FACTOR;
        let mut attempts = 0;

        while attempts < GMIN_STEP_BUDGET {
            attempts += 1;
            let Some(solution) = self.gmin_attempt(armijo, &x, next) else {
                step *= 2.0;
                next = (last_good / step).max(target);
                log::info!("gmin stepping: gmin={next:e} retry (step factor {step})");
                continue;
            };
            x = solution;
            last_good = next;
            log::info!("gmin stepping: gmin={next:e} converged");
            if next <= target {
                break;
            }
            step = GMIN_STEP_FACTOR;
            next = (next / step).max(target);
        }
        self.settings.gmin = target;

        if last_good > target {
            return Err(SimulatorError::NonConvergentMaxIter {
                max_iter: self.settings.maxiter,
                tol: self.settings.abstol,
            });
        }
        Ok(x)
    }

    /// One gmin ladder attempt: solve at `gmin`, returning the solution when
    /// it converges.
    fn gmin_attempt(
        &mut self,
        armijo: &NewtonArmijo,
        x: &[Numeric],
        gmin: Numeric,
    ) -> Option<Vec<Numeric>> {
        self.settings.gmin = gmin;
        armijo.solve(&mut *self, x.to_vec()).ok()
    }

    /// Assemble the constant (topology-only) linear system into `system`.
    pub(crate) fn assemble_constant_into(&self, system: &mut LinearSystem) {
        system.reset(self.vars.len());
        // Migrated families stamp from the store: contiguous per-family
        // arrays instead of the AoS walk.
        let mut triplets = self.triplet_scratch.borrow_mut();
        triplets.clear();
        self.store.resistors.constant_triplets(&mut triplets);
        self.store.vsources.constant_triplets(&mut triplets);
        self.store.vsource_sins.constant_triplets(&mut triplets);
        self.store.vsource_steps.constant_triplets(&mut triplets);
        self.store.vsource_pulses.constant_triplets(&mut triplets);
        self.store.gains.constant_triplets(&mut triplets);
        self.store.summers.constant_triplets(&mut triplets);
        self.store.vcvss.constant_triplets(&mut triplets);
        self.store.vccss.constant_triplets(&mut triplets);
        self.store.cccss.constant_triplets(&mut triplets);
        self.store.ccvss.constant_triplets(&mut triplets);
        system.stamp_a_entries(&triplets);
        drop(triplets);
        // The plain sources (current and voltage) stamp their constant
        // pairs from the store; the voltage values are the sweep-written
        // copies.
        let mut pairs = self.pair_scratch.borrow_mut();
        pairs.clear();
        self.store.isources.constant_pairs(&mut pairs);
        self.store.vsources.constant_pairs(&mut pairs);
        system.stamp_b_entries(&pairs);
        drop(pairs);
        self.elements
            .iter()
            // The store families stamp above; stamping them here again
            // would double their contribution.
            .filter(|element| !store_constant_family(element))
            .filter_map(Element::get_constant_stamps)
            .for_each(|stamps| Self::stamp_stamps(system, &stamps));
        // Add GMIN and RSHUNT conductances to prevent floating nodes
        self.add_gmin_rshunt(system);
    }

    /// Assemble the constant (topology-only) linear system.
    #[cfg(test)]
    pub(crate) fn assemble_constant(&self) -> LinearSystem {
        let mut system = LinearSystem::new(self.vars.len());
        self.assemble_constant_into(&mut system);
        system
    }

    /// Assemble the DC operating-point system into `system`.
    pub(crate) fn assemble_dc_into(&self, system: &mut LinearSystem) {
        self.assemble_constant_into(system);
        // The waveform sources stamp their DC value (time-variant pairs
        // without a time) from the store; the reactive walk below skips
        // them.
        let mut pairs = self.pair_scratch.borrow_mut();
        pairs.clear();
        self.store.vsource_sins.time_variant_pairs(None, &mut pairs);
        self.store
            .vsource_steps
            .time_variant_pairs(None, &mut pairs);
        self.store
            .vsource_pulses
            .time_variant_pairs(None, &mut pairs);
        self.store.isource_sins.time_variant_pairs(None, &mut pairs);
        self.store
            .isource_steps
            .time_variant_pairs(None, &mut pairs);
        self.store
            .isource_pulses
            .time_variant_pairs(None, &mut pairs);
        system.stamp_b_entries(&pairs);
        drop(pairs);
        // The standalone reactive families stamp their DC companion from
        // the store; the walk below skips them (the coupled inductors and
        // the integrator still stamp through it).
        let dc = CompanionCoeffs::dc();
        let mut triplets = self.triplet_scratch.borrow_mut();
        let mut reactive_pairs = self.pair_scratch.borrow_mut();
        triplets.clear();
        reactive_pairs.clear();
        self.store
            .capacitors
            .time_variant_stamps(&dc, &mut triplets, &mut reactive_pairs);
        self.store
            .inductors
            .time_variant_stamps(&dc, &mut triplets, &mut reactive_pairs);
        system.stamp_a_entries(&triplets);
        system.stamp_b_entries(&reactive_pairs);
        drop(triplets);
        drop(reactive_pairs);
        self.reactive_elements()
            .filter(|element| !store_waveform_family(element))
            .filter(|element| !store_reactive_family(element))
            .filter_map(|ele| ele.get_time_variant_stamps(None, &dc))
            .for_each(|stamps| Self::stamp_stamps(system, &stamps));
    }

    /// Elements whose model has frequency/time-dependent stamps.
    fn reactive_elements(&self) -> impl Iterator<Item = &Element> + '_ {
        self.elements
            .iter()
            .zip(self.model_kinds.iter())
            .filter(|(_, kind)| kind.is_reactive())
            .map(|(element, _)| element)
    }

    /// Elements whose model has solution-dependent stamps.
    fn nonlinear_elements(&self) -> impl Iterator<Item = &Element> + '_ {
        self.elements
            .iter()
            .zip(self.model_kinds.iter())
            .filter(|(_, kind)| kind.is_nonlinear())
            .map(|(element, _)| element)
    }

    /// Classify every element and reject incoherent classifications.
    ///
    /// An element whose model stamps a companion (frequency/time-dependent)
    /// contribution must be classified reactive, otherwise an assembly loop
    /// would silently drop it.
    fn resolve_model_kinds(elements: &[Element]) -> Result<Vec<ModelKind>, SimulatorError> {
        elements
            .iter()
            .map(|element| {
                let kind = element.model_kind();
                Self::validate_model_kind(element, kind)?;
                Ok(kind)
            })
            .collect()
    }

    /// Reject a kind that cannot produce the element's companion stamps.
    fn validate_model_kind(element: &Element, kind: ModelKind) -> Result<(), SimulatorError> {
        let dc = CompanionCoeffs::dc();
        if element.get_time_variant_stamps(None, &dc).is_some() && !kind.is_reactive() {
            return Err(SimulatorError::ModelKindMismatch(format!(
                "{} is classified {kind:?} but stamps a companion contribution",
                element.name()
            )));
        }
        Ok(())
    }

    /// Assemble the DC operating-point system (constant + DC reactive stamps).
    pub(crate) fn assemble_dc(&self) -> LinearSystem {
        let mut system = LinearSystem::new(self.vars.len());
        self.assemble_dc_into(&mut system);
        system
    }

    /// Assemble the operating-point system at `x_vec` into `system`.
    ///
    /// Test-only: the Newton loop assembles the DC base once and stamps only
    /// the nonlinear delta per iteration (see `NewtonArmijo::solve`).
    #[cfg(test)]
    pub(crate) fn assemble_op_into(&self, x_vec: &[Numeric], system: &mut LinearSystem) {
        self.assemble_dc_into(system);
        self.stamp_nonlinear(x_vec, system, &CompanionCoeffs::dc(), x_vec);
    }

    /// Assemble the operating-point system at `x_vec`.
    #[cfg(test)]
    pub(crate) fn assemble_op(&self, x_vec: &[Numeric]) -> LinearSystem {
        let mut system = LinearSystem::new(self.vars.len());
        self.assemble_op_into(x_vec, &mut system);
        system
    }

    /// Assemble the nonlinear contributions at `x_vec` on top of a base system.
    fn stamp_nonlinear(
        &self,
        x_vec: &[Numeric],
        system: &mut LinearSystem,
        coeffs: &CompanionCoeffs,
        previous: &[Numeric],
    ) {
        let vt = KB * self.settings.temp / ELE_CHRG;
        // Migrated families stamp from the store: contiguous per-family
        // evaluation instead of the AoS walk.
        let mut triplets = self.triplet_scratch.borrow_mut();
        let mut pairs = self.pair_scratch.borrow_mut();
        triplets.clear();
        pairs.clear();
        self.store
            .diodes
            .nonlinear_stamps(x_vec, vt, coeffs, previous, &mut triplets, &mut pairs);
        self.store
            .mosfets
            .nonlinear_stamps(x_vec, vt, coeffs, previous, &mut triplets, &mut pairs);
        // BJT0/BJT1/JFET0's Newton stamps ignore the companion coefficients
        // (their capacitances are stamped in the AC path only).
        self.store
            .bjt0s
            .nonlinear_stamps(x_vec, vt, previous, &mut triplets, &mut pairs);
        self.store
            .bjt1s
            .nonlinear_stamps(x_vec, vt, previous, &mut triplets, &mut pairs);
        self.store
            .jfets
            .nonlinear_stamps(x_vec, vt, previous, &mut triplets, &mut pairs);
        // The switches are pure conductances: no thermal voltage, no
        // companion coefficients, no previous iterate.
        self.store
            .sws
            .nonlinear_stamps(x_vec, &mut triplets, &mut pairs);
        self.store
            .csws
            .nonlinear_stamps(x_vec, &mut triplets, &mut pairs);
        system.stamp_a_entries(&triplets);
        system.stamp_b_entries(&pairs);
        drop(triplets);
        drop(pairs);
        self.nonlinear_elements()
            .filter(|element| !store_stamp_family(element))
            .filter_map(|ele| ele.get_nonlinear_stamps(x_vec, vt, coeffs, previous))
            .for_each(|stamps| Self::stamp_stamps(system, &stamps));
    }

    /// Stamps all entries of one element's contribution into the system.
    fn stamp_stamps(system: &mut LinearSystem, stamps: &Stamps) {
        system.stamp_a_entries(stamps.triples());
        system.stamp_b_entries(stamps.pairs());
    }

    /// Assemble the time-variant contributions on top of a base system.
    fn stamp_time_variant(
        &self,
        coeffs: &CompanionCoeffs,
        time: &Numeric,
        system: &mut LinearSystem,
    ) {
        // The waveform sources stamp their time-variant pairs from the
        // store; the reactive walk below skips them.
        let mut pairs = self.pair_scratch.borrow_mut();
        pairs.clear();
        self.store
            .vsource_sins
            .time_variant_pairs(Some(time), &mut pairs);
        self.store
            .vsource_steps
            .time_variant_pairs(Some(time), &mut pairs);
        self.store
            .vsource_pulses
            .time_variant_pairs(Some(time), &mut pairs);
        self.store
            .isource_sins
            .time_variant_pairs(Some(time), &mut pairs);
        self.store
            .isource_steps
            .time_variant_pairs(Some(time), &mut pairs);
        self.store
            .isource_pulses
            .time_variant_pairs(Some(time), &mut pairs);
        system.stamp_b_entries(&pairs);
        drop(pairs);
        // The standalone reactive families stamp their time-variant
        // companion from the store; the walk below skips them.
        let mut triplets = self.triplet_scratch.borrow_mut();
        let mut reactive_pairs = self.pair_scratch.borrow_mut();
        triplets.clear();
        reactive_pairs.clear();
        self.store
            .capacitors
            .time_variant_stamps(coeffs, &mut triplets, &mut reactive_pairs);
        self.store
            .inductors
            .time_variant_stamps(coeffs, &mut triplets, &mut reactive_pairs);
        system.stamp_a_entries(&triplets);
        system.stamp_b_entries(&reactive_pairs);
        drop(triplets);
        drop(reactive_pairs);
        self.reactive_elements()
            .filter(|element| !store_waveform_family(element))
            .filter(|element| !store_reactive_family(element))
            .filter_map(|ele| ele.get_time_variant_stamps(Some(time), coeffs))
            .for_each(|stamps| Self::stamp_stamps(system, &stamps));
    }

    /// Assemble the frequency-independent AC system into `system`.
    ///
    /// The reactive entries are stamped on top per sweep point with
    /// [`Self::stamp_ac_reactive`], so the base is assembled once per sweep.
    pub(crate) fn assemble_ac_into(&self, system: &mut LinearSystem) {
        system.reset(self.vars.len());
        self.stamp_triples(system, Element::get_ac_constant_triples, |sys, t| {
            sys.stamp_cplx_a(t);
        });
        self.stamp_pairs(system, Element::get_ac_pairs, |sys, p| {
            sys.stamp_cplx_b(p);
        });
    }

    /// Stamp the reactive AC entries of one frequency on top of the base.
    pub(crate) fn stamp_ac_reactive(&self, freq: Numeric, system: &mut LinearSystem) {
        self.reactive_elements()
            .filter_map(|ele| ele.get_ac_reactive_triples(freq))
            .for_each(|triples| {
                let entries = triples.as_slice();
                entries.iter().for_each(|&entry| system.stamp_cplx_a(entry));
            });
    }

    /// Assemble the AC system at a frequency (elements are linearized).
    #[cfg(test)]
    pub(crate) fn assemble_ac(&self, freq: Numeric) -> LinearSystem {
        let mut system = LinearSystem::new(self.vars.len());
        self.assemble_ac_into(&mut system);
        self.stamp_ac_reactive(freq, &mut system);
        system
    }

    /// Stamps every element's fixed-size triple contribution into the system.
    ///
    /// `extract` returns the optional contribution of one element and
    /// `stamp` inserts a single entry into the system.
    fn stamp_triples<T, const N: usize>(
        &self,
        system: &mut LinearSystem,
        extract: impl Fn(&Element) -> Option<Triples<T, N>>,
        stamp: impl Fn(&mut LinearSystem, (usize, usize, T)),
    ) where
        T: Copy + Default,
    {
        self.elements
            .iter()
            .filter_map(extract)
            .for_each(|triples| Self::stamp_entries(system, triples.as_slice(), &stamp));
    }

    /// Stamps every entry of one fixed-size contribution into the system.
    fn stamp_entries<E: Copy>(
        system: &mut LinearSystem,
        entries: &[E],
        stamp: &impl Fn(&mut LinearSystem, E),
    ) {
        entries.iter().for_each(|&entry| stamp(system, entry));
    }

    /// Stamps every element's fixed-size pair contribution into the system.
    fn stamp_pairs<T, const N: usize>(
        &self,
        system: &mut LinearSystem,
        extract: impl Fn(&Element) -> Option<Pairs<T, N>>,
        stamp: impl Fn(&mut LinearSystem, (usize, T)),
    ) where
        T: Copy + Default,
    {
        self.elements
            .iter()
            .filter_map(extract)
            .for_each(|pairs| Self::stamp_entries(system, pairs.as_slice(), &stamp));
    }

    /// Marks every row that has a nonzero constant-stamp diagonal as
    /// connected in the [`Self::floating_scratch`] buffer.
    fn mark_connected_diagonals(&self, system: &LinearSystem) {
        let mut floating = self.floating_scratch.borrow_mut();
        floating.fill(true);
        system.a().iter().for_each(|&(row, col, value)| {
            if row == col && value != Numeric::zero() {
                floating[row] = false;
            }
        });
    }

    /// Adds GMIN and RSHUNT conductances from floating nodes to ground.
    ///
    /// A voltage row whose constant-stamp diagonal is zero has no galvanic
    /// path to ground, so its row would be singular without a shunt. Rows
    /// that elements already stamped keep their exact values: GMIN/RSHUNT
    /// are a singular-matrix guard, not a parasitic load on every node
    /// (matching ngspice, where RSHUNT is the node shunt and GMIN lives in
    /// the junction stamps).
    fn add_gmin_rshunt(&self, system: &mut LinearSystem) {
        let gmin = self.settings.gmin;
        let rshunt = self.settings.rshunt;

        // Convert RSHUNT to conductance (G = 1/R)
        let gshunt = if rshunt > 0.0 { 1.0 / rshunt } else { 0.0 };

        // Total conductance to add from each floating node to ground
        let g_total = gmin + gshunt;

        // Skip if both are zero
        if g_total <= 0.0 {
            return;
        }

        // Rows with a nonzero constant diagonal are connected; only the
        // rest are floating. Branch current unknowns must not be
        // regularized, otherwise genuinely singular circuits (e.g. two
        // parallel ideal voltage sources) solve to numerical garbage
        // instead of reporting MatrixNonInvertible. Ground itself is never
        // a variable, so no index needs to be skipped.
        self.mark_connected_diagonals(system);
        let floating = self.floating_scratch.borrow();

        (0..self.vars.len())
            .filter(|&idx| self.vars[idx].unit() == Unit::Volt)
            .filter(|&idx| floating[idx])
            .for_each(|idx| {
                system.stamp_a((idx, idx, g_total));
            });
    }

    pub(crate) fn generate_initial_guess(&self) -> Vec<Numeric> {
        let len = self.vars.len();
        let mut acc = vec![0.0; len];
        // Each element writes only its own variable slots directly into
        // the accumulator - never a full-size temporary per element (that
        // is O(n^2) and dominates the setup beyond ~20k variables).
        self.elements.iter().for_each(|element| match element {
            Element::VSource(vsource) => Self::guess_vsource(vsource, &mut acc),
            Element::Diode(diode) => Self::guess_diode(diode, &mut acc),
            Element::Bjt0(bjt) => Self::guess_bjt(bjt, &mut acc),
            _ => {}
        });

        acc
    }

    /// Initial-guess contributions use `+=` so elements sharing a node
    /// accumulate, matching the original per-element sum.
    fn guess_vsource(vsource: &VSourceBundle, local_guess: &mut [Numeric]) {
        let value = vsource.value();
        if let Some(node0_idx) = vsource.node0_idx() {
            local_guess[node0_idx] += value;
        }
        if let Some(node1_idx) = vsource.node1_idx() {
            local_guess[node1_idx] += -value;
        }
    }

    fn guess_diode(diode: &DiodeBundle, local_guess: &mut [Numeric]) {
        let half = DIO_GUESS / (Numeric::one() + Numeric::one());
        match (diode.a_idx(), diode.c_idx()) {
            (None, Some(c_idx)) => local_guess[c_idx] += -half,
            (Some(a_idx), None) => local_guess[a_idx] += DIO_GUESS,
            (Some(a_idx), Some(c_idx)) => {
                local_guess[a_idx] += half;
                local_guess[c_idx] += -half;
            }
            _ => {}
        }
    }

    fn guess_bjt(bjt: &Bjt0Bundle, local_guess: &mut [Numeric]) {
        // Assume Vbe ≈ 0.7V, Vbc ≈ 0V (reverse-biased)
        match (bjt.b_idx(), bjt.e_idx()) {
            (Some(b), Some(_)) => {
                local_guess[b] += DIO_GUESS; // Vb ≈ 0.7V above ground
            }
            (Some(b), None) => local_guess[b] += DIO_GUESS, // emitter grounded
            (None, Some(e)) => local_guess[e] += -DIO_GUESS, // base grounded
            _ => {}
        }
    }

    /// Check if the Newton iteration has converged
    ///
    /// Returns true if every component changed by at most
    /// `reltol * max(|old|, |new|) + abstol`. With the default `reltol = 0`
    /// this is the historical absolute tolerance check.
    pub(crate) fn has_converged(&self, x_old: &[Numeric], x_new: &[Numeric]) -> bool {
        let reltol = self.settings.reltol;
        let abstol = self.settings.abstol;
        x_old.iter().zip(x_new.iter()).all(|(&old, &new)| {
            (old - new).abs() <= reltol.mul_add(old.abs().max(new.abs()), abstol)
        })
    }

    /// Fills `mask` with the voltage-variable mask, reusing its capacity.
    pub(crate) fn fill_voltage_mask(&self, mask: &mut Vec<bool>) {
        mask.clear();
        mask.extend(self.vars.iter().map(|var| var.unit() == Unit::Volt));
    }

    /// Adjusts the timestep based on error estimation for adaptive timestep control
    /// Uses a simple error estimation based on the change in solution between time steps
    fn adjust_timestep(
        &self,
        x_prev: &[Numeric],
        x_current: &[Numeric],
        current_timestep: Numeric,
    ) -> Numeric {
        // Calculate the error estimate based on the relative change in the solution
        let error_estimate = relative_change_sum(x_prev, x_current);

        // Normalize the error estimate by the number of variables
        let normalized_error = error_estimate / x_prev.len().max(1) as Numeric;

        // Calculate the optimal timestep based on the error
        let error_ratio = (ADAPTIVE_TOLERANCE / normalized_error).sqrt();
        let mut new_timestep = current_timestep * error_ratio * ADAPTIVE_SAFETY_FACTOR;

        // Apply growth factor limits to prevent too rapid changes
        let growth_factor = new_timestep / current_timestep;
        if growth_factor > ADAPTIVE_MAX_GROWTH_FACTOR {
            new_timestep = current_timestep * ADAPTIVE_MAX_GROWTH_FACTOR;
        } else if growth_factor < ADAPTIVE_MIN_GROWTH_FACTOR {
            new_timestep = current_timestep * ADAPTIVE_MIN_GROWTH_FACTOR;
        }

        // Clamp the timestep to the allowed range
        new_timestep = new_timestep.clamp(ADAPTIVE_MIN_TIMESTEP, ADAPTIVE_MAX_TIMESTEP);

        new_timestep
    }

    /// Updates capacitor state after each time step for proper transient simulation.
    /// This is crucial for correct integration of capacitor behavior.
    ///
    /// The device counter mirrors the store family's deck order: the
    /// dual write keeps the bundle and the store state in sync (the bundle
    /// stays the source for the update-side readers, the store for the
    /// stamp path).
    fn update_capacitor_voltages(&mut self, x_vec: &[Numeric], coeffs: &CompanionCoeffs) {
        let capacitors = &mut self.store.capacitors;
        let mut device = 0;
        self.elements
            .iter_mut()
            .filter_map(|element| match element {
                Element::Capacitor(cap) => Some(cap),
                _ => None,
            })
            .for_each(|cap| {
                // Calculate voltage across capacitor: V = V(node0) - V(node1)
                let v_node0 = Self::node_voltage(cap.node0.as_ref(), x_vec);
                let v_node1 = Self::node_voltage(cap.node1.as_ref(), x_vec);
                let voltage = v_node0 - v_node1;
                let current = Self::capacitor_current(cap, voltage, coeffs);
                cap.update_state(voltage, current);
                capacitors.update_state(device, voltage, current);
                device += 1;
            });
    }

    /// Companion-model current of one capacitor using its pre-update history.
    fn capacitor_current(
        cap: &CapacitorBundle,
        voltage: Numeric,
        coeffs: &CompanionCoeffs,
    ) -> Numeric {
        let history = cap.voltage_history.as_slice();
        coeffs.capacitor_current(cap.value, voltage, history, cap.previous_current)
    }

    /// Resolve a node's voltage, treating a missing node as ground.
    fn node_voltage(node: Option<&Variable>, x_vec: &[Numeric]) -> Numeric {
        node.map_or_else(Numeric::zero, |n| x_vec[n.idx()])
    }

    /// Compute the updated current for one inductor.
    fn inductor_current(
        ind: &InductorBundle,
        x_vec: &[Numeric],
        coeffs: &CompanionCoeffs,
    ) -> Numeric {
        let voltage = Self::node_voltage(ind.node0.as_ref(), x_vec)
            - Self::node_voltage(ind.node1.as_ref(), x_vec);
        coeffs.inductor_current(
            ind.value,
            voltage,
            &ind.current_history,
            ind.previous_voltage(),
        )
    }

    /// Compute the voltage across one inductor.
    fn inductor_voltage(ind: &InductorBundle, x_vec: &[Numeric]) -> Numeric {
        Self::node_voltage(ind.node0.as_ref(), x_vec)
            - Self::node_voltage(ind.node1.as_ref(), x_vec)
    }

    /// This is crucial for correct integration of inductor behavior.
    fn update_inductor_currents(&mut self, x_vec: &[Numeric], coeffs: &CompanionCoeffs) {
        // Snapshot names of inductors that are owned by coupled elements.
        let coupled_owned: Vec<Arc<str>> = self
            .elements
            .iter()
            .filter_map(|element| match element {
                Element::CoupledInductors(c) => Some((c.inductor1(), c.inductor2())),
                _ => None,
            })
            .flat_map(|(a, b)| vec![a, b])
            .collect();

        // Update standalone inductors in place. The dual write keeps the
        // bundle and the store state in sync - the device counter mirrors
        // the store family's deck order.
        let inductors = &mut self.store.inductors;
        let mut device = 0;
        self.elements.iter_mut().for_each(|element| {
            if let Element::Inductor(ind) = element {
                let voltage = Self::inductor_voltage(ind, x_vec);
                let current = Self::inductor_current(ind, x_vec, coeffs);
                ind.set_previous_voltage(voltage);
                ind.update_previous_current(current);
                inductors.update_state(device, voltage, current);
                device += 1;
            }
        });

        // Collect currents/voltages for coupled-owned inductors by name.
        let mut coupled_values: HashMap<Arc<str>, (Numeric, Numeric)> = HashMap::new();
        self.elements.iter().for_each(|element| {
            let Element::Inductor(ind) = element else {
                return;
            };
            if !coupled_owned.iter().any(|n| n == &ind.name) {
                return;
            }
            let v = Self::node_voltage(ind.node0.as_ref(), x_vec)
                - Self::node_voltage(ind.node1.as_ref(), x_vec);
            let i =
                coeffs.inductor_current(ind.value, v, &ind.current_history, ind.previous_voltage());
            coupled_values.insert(ind.name.clone(), (i, v));
        });

        // Update coupled elements.
        self.elements.iter_mut().for_each(|element| {
            let Element::CoupledInductors(coupled) = element else {
                return;
            };
            let voltages = (
                coupled_values.get(&coupled.inductor1()).map(|x| x.1),
                coupled_values.get(&coupled.inductor2()).map(|x| x.1),
            );
            let currents = (
                coupled_values.get(&coupled.inductor1()).map(|x| x.0),
                coupled_values.get(&coupled.inductor2()).map(|x| x.0),
            );
            if let (Some(v1), Some(v2)) = voltages {
                coupled.update_previous_voltages(v1, v2);
            }
            if let (Some(i1), Some(i2)) = currents {
                coupled.update_previous_currents(i1, i2);
            }
        });
    }
}

impl<SO: Solver> Debug for Simulator<SO> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Simulator").finish()
    }
}

/// Resolves model parameters for every element of the listed variants.
///
/// Collapses the repeated `iter_mut → filter_map → resolve_model` pattern in
/// [`Simulator::try_from`] to one variant list.
macro_rules! resolve_models {
    ($elements:expr, $models:expr, $( $variant:ident ),+ $(,)?) => {
        $(
            $elements.iter_mut()
                .filter_map(|e| match e { Element::$variant(bundle) => Some(bundle), _ => None })
                .for_each(|bundle| bundle.resolve_model($models));
        )+
    };
}

impl<SO: Solver> TryFrom<PreparedSimulation> for Simulator<SO> {
    type Error = SimulatorError;

    /// Builds a simulator (solver backend + sparsity pattern) from a prepared simulation.
    ///
    /// # Errors
    ///
    /// Returns [`SimulatorError`] if the solver backend cannot be created or
    /// its sparsity pattern cannot be initialized.
    fn try_from(sim: PreparedSimulation) -> Result<Self, Self::Error> {
        let Simulation {
            commands,
            options,
            mut elements,
            variables,
            models,
            ..
        } = sim.into_inner();

        let settings: SimulationOptions = options.into();

        // Resolve model parameters for devices with models
        resolve_models!(elements, &models, Diode, Bjt0, Jfet0, Mos0, Sw, Csw);
        // Temperature-dependent model preparation (one-shot, before solving).
        elements
            .iter_mut()
            .for_each(|element| element.apply_temperature(settings.temp));

        // Resolve the capability kind of every model once, after parameters
        // and temperature are final. Incoherent classifications are rejected
        // here, before any simulation runs.
        let model_kinds = Self::resolve_model_kinds(&elements)?;

        let backend = SO::new(variables.len())?;

        // Collect the sparsity pattern once from the element topology and
        // initialize the solver. The typestate guarantees this happens exactly
        // once before any numerical solve.
        // Every diagonal is structurally present: the Newton damping stamps a
        // shift on all of them (including branch-current rows, which no
        // element declares), and pattern-based solvers drop unknown entries.
        let a_mat: Vec<(usize, usize)> = elements
            .iter()
            .filter_map(|ele| ele.get_stamp_indices())
            .flatten()
            .chain((0..variables.len()).map(|idx| (idx, idx)))
            .collect();
        let cplx_a_mat: Vec<(usize, usize)> = elements
            .iter()
            .filter_map(|ele| ele.get_cplx_stamp_indices())
            .flatten()
            .collect();
        let solver = SolverState::new(backend).with_pattern(a_mat, cplx_a_mat)?;
        let vars_len = variables.len();
        let store = crate::models::Elements::from_elements(&elements);

        Ok(Self {
            elements,
            store,
            model_kinds,
            commands,
            settings,
            solver,
            vars: variables,
            floating_scratch: std::cell::RefCell::new(vec![true; vars_len]),
            triplet_scratch: std::cell::RefCell::new(Vec::new()),
            pair_scratch: std::cell::RefCell::new(Vec::new()),
        })
    }
}

fn is_vsource_with_name(element: &Element, srcnam: &Arc<str>) -> bool {
    if let Element::VSource(vs) = element {
        vs.name() == *srcnam
    } else {
        false
    }
}

const fn get_vsource_value(element: &mut Element) -> Option<Numeric> {
    if let Element::VSource(vs) = element {
        Some(vs.value())
    } else {
        None
    }
}

/// The element families whose Newton stamps come from the device store -
/// skipped in the `Vec<Element>` walk of `stamp_nonlinear`.
const fn store_stamp_family(element: &Element) -> bool {
    matches!(
        element,
        Element::Diode(_)
            | Element::Mos0(_)
            | Element::Bjt0(_)
            | Element::Bjt1(_)
            | Element::Jfet0(_)
            | Element::Sw(_)
            | Element::Csw(_)
    )
}

/// The element families whose constant stamps come from the device store -
/// skipped in the `Vec<Element>` walk of `assemble_constant_into`.
const fn store_constant_family(element: &Element) -> bool {
    matches!(
        element,
        Element::Resistor(_)
            | Element::ISource(_)
            | Element::VSource(_)
            | Element::VSourceSin(_)
            | Element::VSourceStep(_)
            | Element::VSourcePulse(_)
            | Element::Gain(_)
            | Element::Summer(_)
            | Element::VCVS(_)
            | Element::VCCS(_)
            | Element::CCCS(_)
            | Element::CCVS(_)
    )
}

/// The waveform source families whose time-variant pairs come from the
/// device store - skipped in the reactive walks of `assemble_dc_into` and
/// `stamp_time_variant`.
const fn store_waveform_family(element: &Element) -> bool {
    matches!(
        element,
        Element::VSourceSin(_)
            | Element::VSourceStep(_)
            | Element::VSourcePulse(_)
            | Element::ISourceSin(_)
            | Element::ISourceStep(_)
            | Element::ISourcePulse(_)
    )
}

/// The standalone reactive element families whose time-variant companion
/// stamps come from the device store - skipped in the reactive walks of
/// `assemble_dc_into` and `stamp_time_variant`. The coupled inductors and
/// the integrator are not yet migrated.
const fn store_reactive_family(element: &Element) -> bool {
    matches!(element, Element::Capacitor(_) | Element::Inductor(_))
}

/// Small-signal parameters extracted from nonlinear devices
/// Uses index-based lookup instead of string-keyed HashMap for better performance.
/// The index corresponds to the element's position in the simulator's elements vector.
pub struct SmallSignalParams {
    pub(crate) diode_g: Vec<Numeric>,
    pub(crate) diode_c: Vec<Numeric>, // Junction + diffusion capacitance
    pub(crate) bjt_params: Vec<BJTACParams>,
    pub(crate) mos_params: Vec<MOSFETACParams>,
    pub(crate) jfet_params: Vec<JFETACParams>,
    /// OP conductance per switch (Sw/Csw), `None` where not extracted.
    pub(crate) switch_g: Vec<Option<Numeric>>,
}

impl SmallSignalParams {
    pub(crate) const fn new() -> Self {
        Self {
            diode_g: Vec::new(),
            diode_c: Vec::new(),
            bjt_params: Vec::new(),
            mos_params: Vec::new(),
            jfet_params: Vec::new(),
            switch_g: Vec::new(),
        }
    }

    /// Get diode conductance by index
    pub(crate) fn get_diode_g(&self, idx: usize) -> Numeric {
        self.diode_g.get(idx).copied().unwrap_or(0.0)
    }

    /// Get diode capacitance by index
    pub(crate) fn get_diode_c(&self, idx: usize) -> Numeric {
        self.diode_c.get(idx).copied().unwrap_or(0.0)
    }

    /// Get BJT AC parameters by index
    pub(crate) fn get_bjt_params(&self, idx: usize) -> Option<&BJTACParams> {
        self.bjt_params.get(idx)
    }

    /// Get MOSFET AC parameters by index
    pub(crate) fn get_mos_params(&self, idx: usize) -> Option<&MOSFETACParams> {
        self.mos_params.get(idx)
    }

    /// Get JFET AC parameters by index
    pub(crate) fn get_jfet_params(&self, idx: usize) -> Option<&JFETACParams> {
        self.jfet_params.get(idx)
    }

    /// Get the OP conductance of a switch by index
    pub(crate) fn get_switch_g(&self, idx: usize) -> Option<Numeric> {
        self.switch_g.get(idx).copied().flatten()
    }

    /// Extend vectors to accommodate a new element at the given index
    pub(crate) fn extend_to_capacity(&mut self, idx: usize) {
        let diode_g_len = self.diode_g.len();
        if idx >= diode_g_len {
            self.diode_g.resize(idx + 1, 0.0);
        }
        let diode_c_len = self.diode_c.len();
        if idx >= diode_c_len {
            self.diode_c.resize(idx + 1, 0.0);
        }
        let bjt_len = self.bjt_params.len();
        if idx >= bjt_len {
            self.bjt_params.resize(idx + 1, BJTACParams::default());
        }
        let mos_len = self.mos_params.len();
        if idx >= mos_len {
            self.mos_params.resize(idx + 1, MOSFETACParams::default());
        }
        let jfet_len = self.jfet_params.len();
        if idx >= jfet_len {
            self.jfet_params.resize(idx + 1, JFETACParams::default());
        }
        let switch_len = self.switch_g.len();
        if idx >= switch_len {
            self.switch_g.resize(idx + 1, None);
        }
    }
}

impl Default for SmallSignalParams {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
pub mod tests;
