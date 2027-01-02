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
mod noise;
mod op;
mod tran;

use std::collections::HashMap;
use std::fmt::{self, Debug};
use std::sync::Arc;

use miette::Diagnostic;
use num::{Complex, Zero};
use thiserror::Error;

use crate::frontends::FrontendError;
use crate::models::NodeRef;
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
use noise::NoiseSimulation;
use op::OpSimulation;
use tran::TranSimulation;

#[derive(Debug, Error, Diagnostic)]
pub enum SimulatorError {
    #[error("Simulation failed ({phase}): {source}{context}")]
    #[diagnostic(help(
        "Cause: linear solver failure. Source: {source}. Where: {phase}{context}. Hints: check for singular topology (floating nodes, shorted ideal voltage sources, zero-resistance loops) or invalid component values."
    ))]
    SolverFailure {
        phase: &'static str,
        context: String,
        #[source]
        source: SolverError,
    },

    #[error(
        "Simulation failed ({phase}): Newton did not converge after {max_iter} iterations (abstol={tol}){context}"
    )]
    #[diagnostic(help(
        "Cause: nonlinear Newton iteration did not converge. Where: {phase}{context} (max_iter={max_iter}, abstol={tol}). Hints: increase maxiter/abstol, enable or adjust GMIN/RSHUNT, check model parameters/initial conditions, or simplify source stepping."
    ))]
    NonConvergentMaxIter {
        phase: &'static str,
        max_iter: usize,
        tol: Numeric,
        context: String,
    },

    #[error(
        "Simulation failed ({phase}): transient timestep became too small at t={time} s (dt={timestep} s, min_dt={min_timestep} s)"
    )]
    #[diagnostic(help(
        "Cause: transient Newton solve failed and timestep adaptation reached the minimum timestep. Where: {phase} at t={time} s, dt={timestep} s (min_dt={min_timestep} s), max_iter={max_iter}, abstol={tol}. Source: transient integration step (source not isolated). Hints: reduce initial timestep, add initial conditions/parasitics, soften source discontinuities, or relax/check solver settings (maxiter/abstol/GMIN/RSHUNT)."
    ))]
    TimestepTooSmall {
        phase: &'static str,
        time: Numeric,
        timestep: Numeric,
        min_timestep: Numeric,
        max_iter: usize,
        tol: Numeric,
    },

    #[error("Simulation failed ({phase}): source '{name}' not found")]
    #[diagnostic(help(
        "Cause: referenced source does not exist. Source: '{name}'. Where: {phase}. Hints: check the source name in the command/netlist (names are case-insensitive for .step)."
    ))]
    VoltageSourceNotFound { phase: &'static str, name: String },

    #[error("Simulation failed ({phase}): {message}")]
    #[diagnostic(help(
        "Cause: invalid circuit/setup. Source: {message}. Where: {phase}. Hints: check circuit connectivity, model references, and command parameters."
    ))]
    CircuitError {
        phase: &'static str,
        message: String,
    },

    /// Error raised while preparing the parsed simulation.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Preparation(#[from] FrontendError),
}

impl From<SolverError> for SimulatorError {
    fn from(source: SolverError) -> Self {
        Self::SolverFailure {
            phase: "simulation",
            context: String::new(),
            source,
        }
    }
}

impl SimulatorError {
    /// Build a solver-failure post-mortem.
    pub const fn solver_failure(phase: &'static str, source: SolverError) -> Self {
        Self::SolverFailure {
            phase,
            context: String::new(),
            source,
        }
    }

    /// Build a non-convergence post-mortem.
    pub const fn non_convergent(phase: &'static str, max_iter: usize, tol: Numeric) -> Self {
        Self::NonConvergentMaxIter {
            phase,
            max_iter,
            tol,
            context: String::new(),
        }
    }

    /// Attach/override phase for solver failures.
    pub fn with_phase(self, phase: &'static str) -> Self {
        match self {
            Self::SolverFailure {
                source, context, ..
            } => Self::SolverFailure {
                phase,
                context,
                source,
            },
            Self::NonConvergentMaxIter {
                max_iter,
                tol,
                context,
                ..
            } => Self::NonConvergentMaxIter {
                phase,
                max_iter,
                tol,
                context,
            },
            Self::TimestepTooSmall {
                time,
                timestep,
                min_timestep,
                max_iter,
                tol,
                ..
            } => Self::TimestepTooSmall {
                phase,
                time,
                timestep,
                min_timestep,
                max_iter,
                tol,
            },
            Self::VoltageSourceNotFound { name, .. } => Self::VoltageSourceNotFound { phase, name },
            Self::CircuitError { message, .. } => Self::CircuitError { phase, message },
            Self::Preparation(err) => Self::Preparation(err),
        }
    }

    /// Add context to an error.
    pub fn with_context(self, extra: impl Into<String>) -> Self {
        let extra = extra.into();
        match self {
            Self::SolverFailure {
                phase,
                context,
                source,
            } => Self::SolverFailure {
                phase,
                context: append_context(context, &extra),
                source,
            },
            Self::NonConvergentMaxIter {
                phase,
                max_iter,
                tol,
                context,
            } => Self::NonConvergentMaxIter {
                phase,
                max_iter,
                tol,
                context: append_context(context, &extra),
            },
            other => other,
        }
    }
}

fn append_context(existing: String, extra: &str) -> String {
    if existing.is_empty() {
        extra.to_owned()
    } else {
        format!("{existing}; {extra}")
    }
}

pub struct Simulator<SO: Solver> {
    /// The per-family structure-of-arrays device store - the circuit's
    /// only device representation (slice 4 deleted the element vector).
    store: crate::models::Elements,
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
    /// Parameter sweep specs (`.step`).
    steps: Vec<crate::sim::commands::StepSpec>,
    /// Initial conditions (node name, value).
    initial_conditions: Vec<crate::frontends::InitialCondition>,
}

#[derive(Debug)]
struct SteppedOutcome {
    results: Vec<Sim>,
    labels: Vec<Option<(String, Numeric)>>,
}

fn source_original(store: &crate::models::Elements, name: &str) -> Option<(bool, usize, Numeric)> {
    let v = store
        .vsources
        .index_of_name(name)
        .or_else(|| store.vsources.index_of_name_ignore_case(name));
    if let Some(idx) = v {
        return Some((true, idx, store.vsources.value(idx)));
    }
    let i = store
        .isources
        .index_of_name(name)
        .or_else(|| store.isources.index_of_name_ignore_case(name));
    i.map(|idx| (false, idx, store.isources.value(idx)))
}

fn apply_source_step(
    store: &mut crate::models::Elements,
    name: &str,
    value: Numeric,
) -> Result<(), SimulatorError> {
    let v = store
        .vsources
        .index_of_name(name)
        .or_else(|| store.vsources.index_of_name_ignore_case(name));
    if let Some(idx) = v {
        store.vsources.set_value(idx, value);
        return Ok(());
    }
    let i = store
        .isources
        .index_of_name(name)
        .or_else(|| store.isources.index_of_name_ignore_case(name));
    if let Some(idx) = i {
        store.isources.set_value(idx, value);
        return Ok(());
    }
    Err(SimulatorError::VoltageSourceNotFound {
        phase: "step",
        name: name.to_string(),
    })
}

fn restore_source_step<SO: Solver>(
    sim: &mut Simulator<SO>,
    original_source: Option<(bool, usize, Numeric)>,
) {
    let Some((is_v, idx, value)) = original_source else {
        return;
    };
    if is_v {
        sim.store.vsources.set_value(idx, value);
    } else {
        sim.store.isources.set_value(idx, value);
    }
}
impl<SO: Solver> Simulator<SO> {
    pub fn run(&mut self) -> Result<SimulationResults, SimulatorError> {
        // Move the commands out instead of cloning them; restored afterwards.
        let commands = std::mem::take(&mut self.commands);
        let steps = std::mem::take(&mut self.steps);
        let (results, step_labels) = if steps.is_empty() {
            let res = commands
                .iter()
                .map(|com| self.execute_command(com))
                .collect::<Result<Vec<_>, _>>()?;
            (res, Vec::new())
        } else {
            {
                let stepped = self.run_stepped(&commands, &steps)?;
                (stepped.results, stepped.labels)
            }
        };
        self.commands = commands;
        self.steps = steps;

        Ok(SimulationResults {
            variables: VariableTable::new(&self.vars),
            results,
            step_labels,
        })
    }

    fn run_stepped(
        &mut self,
        commands: &[SimulationCommand],
        steps: &[crate::sim::commands::StepSpec],
    ) -> Result<SteppedOutcome, SimulatorError> {
        if steps.len() != 1 {
            return Err(SimulatorError::CircuitError {
                phase: "step",
                message: "multiple .step directives are not supported yet".to_string(),
            });
        }
        let spec = &steps[0];
        let mut out = Vec::new();
        let mut labels = Vec::new();
        let original_temp = self.settings.temp;
        let original_source = self.step_source_original(spec);
        let label_name = match &spec.target {
            crate::sim::commands::StepTarget::Source(name) => name.to_string(),
            crate::sim::commands::StepTarget::Temp => "temp".to_string(),
        };
        let run = spec
            .values
            .iter()
            .try_for_each(|&value| -> Result<(), SimulatorError> {
                self.apply_step_value(spec, value)?;
                Self::push_step_results(self, commands, &label_name, value, &mut out, &mut labels)
            });
        self.restore_step_value(spec, original_temp, original_source);
        run?;
        Ok(SteppedOutcome {
            results: out,
            labels,
        })
    }

    fn step_source_original(
        &self,
        spec: &crate::sim::commands::StepSpec,
    ) -> Option<(bool, usize, Numeric)> {
        match &spec.target {
            crate::sim::commands::StepTarget::Source(name) => {
                source_original(&self.store, name.as_ref())
            }
            crate::sim::commands::StepTarget::Temp => None,
        }
    }

    fn apply_step_value(
        &mut self,
        spec: &crate::sim::commands::StepSpec,
        value: Numeric,
    ) -> Result<(), SimulatorError> {
        match &spec.target {
            crate::sim::commands::StepTarget::Source(name) => {
                apply_source_step(&mut self.store, name.as_ref(), value)
            }
            crate::sim::commands::StepTarget::Temp => {
                self.settings.temp = value;
                self.store.apply_temperature(value);
                Ok(())
            }
        }
    }

    fn push_step_results(
        &mut self,
        commands: &[SimulationCommand],
        label_name: &str,
        value: Numeric,
        out: &mut Vec<Sim>,
        labels: &mut Vec<Option<(String, Numeric)>>,
    ) -> Result<(), SimulatorError> {
        commands
            .iter()
            .try_for_each(|com| -> Result<(), SimulatorError> {
                let sim = self.execute_command(com)?;
                labels.push(Some((label_name.to_string(), value)));
                out.push(sim);
                Ok(())
            })
    }

    fn restore_step_value(
        &mut self,
        spec: &crate::sim::commands::StepSpec,
        original_temp: Numeric,
        original_source: Option<(bool, usize, Numeric)>,
    ) {
        match &spec.target {
            crate::sim::commands::StepTarget::Source(_) => {
                restore_source_step(self, original_source);
            }
            crate::sim::commands::StepTarget::Temp => {
                self.settings.temp = original_temp;
                self.store.apply_temperature(original_temp);
            }
        }
    }

    fn resolve_initial_condition(
        &self,
        ic: &crate::frontends::InitialCondition,
    ) -> Result<Option<usize>, SimulatorError> {
        use crate::frontends::IcTargetKind;
        let find = |name: &str| {
            self.vars
                .iter()
                .find(|v| v.name().as_ref() == name)
                .map(|v| v.idx())
        };
        let idx = match ic.kind {
            IcTargetKind::Node => find(ic.name.as_ref()),
            IcTargetKind::BranchCurrent => find(&format!("I({})", ic.name)),
            IcTargetKind::Auto => {
                find(ic.name.as_ref()).or_else(|| find(&format!("I({})", ic.name)))
            }
        };
        if let Some(i) = idx {
            return Ok(Some(i));
        }
        // Inductor current ICs are applied to store state (no solver var).
        if self.store.has_inductor_named(ic.name.as_ref()) {
            return Ok(None);
        }
        Err(SimulatorError::CircuitError {
            phase: "simulation",
            message: format!("unknown ic node/target '{}'", ic.name),
        })
    }

    fn validate_initial_conditions(&self) -> Result<(), SimulatorError> {
        self.initial_conditions
            .iter()
            .try_for_each(|ic| self.resolve_initial_condition(ic).map(|_| ()))
    }

    fn apply_initial_conditions_to_store(&mut self) {
        self.initial_conditions.iter().for_each(|ic| {
            let _ = self
                .store
                .set_inductor_initial_current(ic.name.as_ref(), ic.value);
        });
    }

    fn execute_command(&mut self, comm: &SimulationCommand) -> Result<Sim, SimulatorError> {
        self.validate_initial_conditions()?;
        self.apply_initial_conditions_to_store();
        let res = match comm {
            SimulationCommand::Op => self.run_op()?,
            SimulationCommand::Tran(tstep, tstop, uic) => self.run_tran(tstep, tstop, *uic)?,
            SimulationCommand::Ac(sweep) => self.run_ac(sweep)?,
            SimulationCommand::Dc(vs, vstart, vstop, vstep, optional) => {
                self.run_dc(vs, vstart, vstop, vstep, optional)?
            }
            SimulationCommand::Noise(spec) => self.run_noise(spec)?,
        };
        Ok(res)
    }

    const fn has_nonlinear_elements(&self) -> bool {
        self.store.has_nonlinear()
    }

    pub(crate) fn has_active_thermal(&self) -> bool {
        self.vars
            .iter()
            .any(|v| v.unit() == crate::models::Unit::Kelvin)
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
            let x_vec = self
                .solver
                .solve(&system)
                .map_err(|e| SimulatorError::solver_failure("dc op (linear)", e))?
                .to_vec();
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
                let stepped = self.gmin_stepping(&armijo_solver, x);
                stepped.map_err(|e| e.with_phase("dc op (gmin stepping)"))?
            }
            Err(error) => return Err(error.with_phase("dc op")),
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
                phase: "dc op (plain newton)",
                max_iter: self.settings.maxiter,
                tol: self.settings.abstol,
                context: String::new(),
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
        self.store.vsource_pwls.constant_triplets(&mut triplets);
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
        // Every constant-stamping family is stamped from the store above -
        // the `Vec<Element>` walk that used to catch the rest is gone (the
        // store's family set is exactly the set with constant stamps).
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
        // without a time) from the store.
        let mut pairs = self.pair_scratch.borrow_mut();
        pairs.clear();
        self.store.vsource_sins.time_variant_pairs(None, &mut pairs);
        self.store
            .vsource_steps
            .time_variant_pairs(None, &mut pairs);
        self.store
            .vsource_pulses
            .time_variant_pairs(None, &mut pairs);
        self.store.vsource_pwls.time_variant_pairs(None, &mut pairs);
        self.store.isource_sins.time_variant_pairs(None, &mut pairs);
        self.store
            .isource_steps
            .time_variant_pairs(None, &mut pairs);
        self.store
            .isource_pulses
            .time_variant_pairs(None, &mut pairs);

        self.store.isource_pwls.time_variant_pairs(None, &mut pairs);
        system.stamp_b_entries(&pairs);
        drop(pairs);
        // The reactive families stamp their DC companion from the store.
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
        self.store
            .coupled_inductors
            .time_variant_stamps(&dc, &mut triplets, &mut reactive_pairs);
        self.store
            .integrators
            .time_variant_triplets(&dc, &mut triplets);
        system.stamp_a_entries(&triplets);
        system.stamp_b_entries(&reactive_pairs);
        drop(triplets);
        drop(reactive_pairs);
        // Every reactive variant stamps from the store above (the four
        // element families and the six waveform sources); the element walk
        // is gone with them.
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
        // BJT1 stamps its stated junction capacitances' companions outside
        // DC too (2026-12-29).
        self.store
            .bjt0s
            .nonlinear_stamps(x_vec, vt, coeffs, previous, &mut triplets, &mut pairs);
        self.store
            .bjt1s
            .nonlinear_stamps(x_vec, vt, coeffs, previous, &mut triplets, &mut pairs);
        self.store
            .jfets
            .nonlinear_stamps(x_vec, vt, coeffs, previous, &mut triplets, &mut pairs);
        // The switches are pure conductances: no thermal voltage, no
        // companion coefficients, no previous iterate.
        self.store
            .sws
            .nonlinear_stamps(x_vec, &mut triplets, &mut pairs);
        self.store
            .csws
            .nonlinear_stamps(x_vec, &mut triplets, &mut pairs);
        // Thermal-coupled resistors (electro-thermal, full Jacobian).
        let tnom = self.settings.temp;
        self.store
            .thermal_resistors
            .nonlinear_stamps(x_vec, tnom, &mut triplets, &mut pairs);
        system.stamp_a_entries(&triplets);
        system.stamp_b_entries(&pairs);
        drop(triplets);
        drop(pairs);
        // Every nonlinear family is stamped from the store above; the
        // `Vec<Element>` walk that used to follow is gone (the store's
        // nonlinear family set is exactly the set with nonlinear stamps).
    }

    /// Assemble the time-variant contributions on top of a base system.
    fn stamp_time_variant(
        &self,
        coeffs: &CompanionCoeffs,
        time: &Numeric,
        system: &mut LinearSystem,
    ) {
        // The waveform sources stamp their time-variant pairs from the
        // store.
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
            .vsource_pwls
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

        self.store
            .isource_pwls
            .time_variant_pairs(Some(time), &mut pairs);
        system.stamp_b_entries(&pairs);
        drop(pairs);
        // The reactive families stamp their time-variant companion from
        // the store.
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
        self.store.coupled_inductors.time_variant_stamps(
            coeffs,
            &mut triplets,
            &mut reactive_pairs,
        );
        self.store
            .integrators
            .time_variant_triplets(coeffs, &mut triplets);
        system.stamp_a_entries(&triplets);
        system.stamp_b_entries(&reactive_pairs);
        drop(triplets);
        drop(reactive_pairs);
        // Every reactive variant stamps from the store above; the element
        // walk is gone with them.
    }

    /// Assemble the frequency-independent AC system into `system`.
    ///
    /// The reactive entries are stamped on top per sweep point with
    /// [`Self::stamp_ac_reactive`], so the base is assembled once per sweep.
    pub(crate) fn assemble_ac_into(&self, system: &mut LinearSystem) {
        system.reset(self.vars.len());
        let mut triplets = Vec::new();
        self.store.ac_constant_triplets(&mut triplets);
        system.stamp_cplx_a_entries(&triplets);
        let mut pairs = Vec::new();
        self.store.ac_pairs(&mut pairs);
        system.stamp_cplx_b_entries(&pairs);
        self.add_ac_rshunt(system);
    }

    /// Stamp the reactive AC entries of one frequency on top of the base.
    pub(crate) fn stamp_ac_reactive(&self, freq: Numeric, system: &mut LinearSystem) {
        let mut triplets = Vec::new();
        self.store.ac_reactive_triplets(freq, &mut triplets);
        system.stamp_cplx_a_entries(&triplets);
    }

    /// Assemble the AC system at a frequency (elements are linearized).
    #[cfg(test)]
    pub(crate) fn assemble_ac(&self, freq: Numeric) -> LinearSystem {
        let mut system = LinearSystem::new(self.vars.len());
        self.assemble_ac_into(&mut system);
        self.stamp_ac_reactive(freq, &mut system);
        system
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

    /// Adds GMIN and RSHUNT conductances to ground.
    ///
    /// RSHUNT is ngspice's node shunt: when set, a `1/RSHUNT` conductance
    /// is added from *every* node to ground, connected rows included
    /// (ngspice shunts every node unconditionally - on a high-impedance
    /// node the shunt is the dominant parasitic, which is exactly what the
    /// MOS corpus AC deviation was). The default is off, like ngspice.
    ///
    /// GMIN is splice's singular-matrix guard: a voltage row whose
    /// constant-stamp diagonal is zero has no galvanic path to ground, so
    /// it gains `gmin` and floating nodes solve instead of erroring. Rows
    /// that elements already stamped keep their exact values. Branch
    /// current unknowns must not be regularized, otherwise genuinely
    /// singular circuits (e.g. two parallel ideal voltage sources) solve
    /// to numerical garbage instead of reporting MatrixNonInvertible.
    /// Ground itself is never a variable, so no index needs to be skipped.
    ///
    /// The guard runs first so `mark_connected_diagonals` sees the pure
    /// element stamps; the unconditional RSHUNT comes after.
    fn add_gmin_rshunt(&self, system: &mut LinearSystem) {
        self.add_gmin_floating_guard(system);
        self.add_rshunt(system);
    }

    /// The GMIN singular-matrix guard: `gmin` on every floating voltage
    /// row (see [`Self::add_gmin_rshunt`]).
    fn add_gmin_floating_guard(&self, system: &mut LinearSystem) {
        let gmin = self.settings.gmin;
        if gmin <= 0.0 {
            return;
        }

        // Rows with a nonzero constant diagonal are connected; only the
        // rest are floating.
        self.mark_connected_diagonals(system);
        let floating = self.floating_scratch.borrow();

        (0..self.vars.len())
            .filter(|&idx| self.vars[idx].unit() == Unit::Volt)
            .filter(|&idx| floating[idx])
            .for_each(|idx| {
                system.stamp_a((idx, idx, gmin));
            });
    }

    /// ngspice's RSHUNT: `1/RSHUNT` from every voltage node to ground when
    /// set (see [`Self::add_gmin_rshunt`]).
    fn add_rshunt(&self, system: &mut LinearSystem) {
        let rshunt = self.settings.rshunt;
        if rshunt <= 0.0 {
            return;
        }
        let gshunt = 1.0 / rshunt;

        (0..self.vars.len())
            .filter(|&idx| self.vars[idx].unit() == Unit::Volt)
            .for_each(|idx| {
                system.stamp_a((idx, idx, gshunt));
            });
    }

    /// The AC-side RSHUNT: a resistor to ground is frequency-independent,
    /// so its real conductance joins the complex AC base system (ngspice
    /// stamps it in AC too). The GMIN guard stays a DC/tran concern - AC
    /// rows that no element stamps are a deck error, not a floating node.
    fn add_ac_rshunt(&self, system: &mut LinearSystem) {
        let rshunt = self.settings.rshunt;
        if rshunt <= 0.0 {
            return;
        }
        let gshunt = ComplexNumeric::new(1.0 / rshunt, Numeric::zero());

        (0..self.vars.len())
            .filter(|&idx| self.vars[idx].unit() == Unit::Volt)
            .for_each(|idx| {
                system.stamp_cplx_a((idx, idx, gshunt));
            });
    }

    pub(crate) fn generate_initial_guess(&self) -> Vec<Numeric> {
        let len = self.vars.len();
        let mut acc = vec![0.0; len];
        // Each family writes only its own variable slots directly into the
        // accumulator - never a full-size temporary per device (that is O(n^2)
        // and dominates the setup beyond ~20k variables). The contributions
        // use `+=` so devices sharing a node accumulate.
        self.store.vsources.guess_contribution(&mut acc);
        self.store.diodes.guess_contribution(&mut acc);
        self.store.bjt0s.guess_contribution(&mut acc);
        // Thermal nodes are absolute Kelvin; zero is a bad initial guess.
        let tnom = self.settings.temp;
        self.vars.iter().for_each(|v| {
            if v.unit() == crate::models::Unit::Kelvin {
                acc[v.idx()] = tnom;
            }
        });
        self.initial_conditions.iter().for_each(|ic| {
            if let Ok(Some(idx)) = self.resolve_initial_condition(ic)
                && let Some(slot) = acc.get_mut(idx)
            {
                *slot = ic.value;
            }
        });

        acc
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
    /// This is crucial for correct transient simulation. The device state
    /// lives in the store family (slice 4: the bundle dual-writes are gone);
    /// the loop walks the family in deck order.
    fn update_capacitor_voltages(&mut self, x_vec: &[Numeric], coeffs: &CompanionCoeffs) {
        let capacitors = &mut self.store.capacitors;
        let count = capacitors.nodes.len();
        (0..count).for_each(|device| {
            let nodes = capacitors.nodes[device];
            let v0 = Self::node_voltage_ref(nodes[0], x_vec);
            let v1 = Self::node_voltage_ref(nodes[1], x_vec);
            let voltage = v0 - v1;
            let value = capacitors.values[device];
            let history = &capacitors.voltage_histories[device];
            let previous = capacitors.previous_currents[device];
            let current = coeffs.capacitor_current(value, voltage, history, previous);
            capacitors.update_state(device, voltage, current);
        });
        let vt = crate::spot::KB * self.settings.temp / crate::spot::ELE_CHRG;
        self.store.bjt1s.commit_excess_phase(x_vec, vt, coeffs.dt());
    }

    /// Resolve a store node reference's voltage, treating ground (`None`) as
    /// zero. The store encodes nodes 1-based, so the variable index is
    /// `n.get() - 1`.
    fn node_voltage_ref(node: NodeRef, x_vec: &[Numeric]) -> Numeric {
        node.map_or_else(Numeric::zero, |n| x_vec[n.get() as usize - 1])
    }

    /// This is crucial for correct integration of inductor behavior. The
    /// device state lives in the store families (slice 4: the bundle
    /// dual-writes are gone); the loops walk the families in deck order.
    fn update_inductor_currents(&mut self, x_vec: &[Numeric], coeffs: &CompanionCoeffs) {
        // Snapshot names of inductors that are owned by coupled elements -
        // from the store's coupled family.
        let coupled_owned: Vec<Arc<str>> = self
            .store
            .coupled_inductors
            .inductor1
            .iter()
            .chain(self.store.coupled_inductors.inductor2.iter())
            .cloned()
            .collect();

        // Update standalone inductors in place.
        let inductors = &mut self.store.inductors;
        let count = inductors.nodes.len();
        (0..count).for_each(|device| {
            let nodes = inductors.nodes[device];
            let v0 = Self::node_voltage_ref(nodes[0], x_vec);
            let v1 = Self::node_voltage_ref(nodes[1], x_vec);
            let voltage = v0 - v1;
            let value = inductors.values[device];
            let history = &inductors.current_histories[device];
            let previous_voltage = inductors.previous_voltages[device];
            let current = coeffs.inductor_current(value, voltage, history, previous_voltage);
            inductors.update_state(device, voltage, current);
        });

        // Collect currents/voltages for coupled-owned inductors by name. The
        // store state read here is post-step-2 (the update above already
        // recorded this step).
        let mut coupled_values: HashMap<Arc<str>, (Numeric, Numeric)> = HashMap::new();
        let inductors = &self.store.inductors;
        let count = inductors.names.len();
        (0..count).for_each(|device| {
            let name = &inductors.names[device];
            if !coupled_owned.iter().any(|owned| owned == name) {
                return;
            }
            let nodes = inductors.nodes[device];
            let v =
                Self::node_voltage_ref(nodes[0], x_vec) - Self::node_voltage_ref(nodes[1], x_vec);
            let i = coeffs.inductor_current(
                inductors.values[device],
                v,
                &inductors.current_histories[device],
                inductors.previous_voltages[device],
            );
            coupled_values.insert(name.clone(), (i, v));
        });

        // Update coupled elements.
        let coupled_inductors = &mut self.store.coupled_inductors;
        let count = coupled_inductors.inductor1.len();
        (0..count).for_each(|device| {
            let name1 = &coupled_inductors.inductor1[device];
            let name2 = &coupled_inductors.inductor2[device];
            let voltages = (
                coupled_values.get(name1).map(|x| x.1),
                coupled_values.get(name2).map(|x| x.1),
            );
            let currents = (
                coupled_values.get(name1).map(|x| x.0),
                coupled_values.get(name2).map(|x| x.0),
            );
            if let (Some(v1), Some(v2)) = voltages {
                coupled_inductors.update_state_voltages(device, v1, v2);
            }
            if let (Some(i1), Some(i2)) = currents {
                coupled_inductors.update_state_currents(device, i1, i2);
            }
        });
    }
}

impl<SO: Solver> Debug for Simulator<SO> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Simulator").finish()
    }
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
            variables,
            models,
            mut store,
            steps,
            initial_conditions,
            ..
        } = sim.into_inner();

        let settings: SimulationOptions = options.into();

        // The store comes from the producing frontend (Phase 2 producer
        // migration): the frontends built it as they parsed, and the
        // preparation setup resolved the coupled inductors and the switch
        // control branches into it. Slice 4 deleted the element vector -
        // the store is the only device representation from here on.

        // Resolve model parameters for devices with models, then the
        // temperature-dependent model preparation (one-shot, before solving).
        store.resolve_models(&models);
        store.apply_temperature(settings.temp);

        let backend = SO::new(variables.len())?;

        // Collect the sparsity pattern once from the store's per-family node
        // data (slice 3b) - the store-side replacement for the AoS
        // `get_stamp_indices` walk. The typestate guarantees this happens
        // exactly once before any numerical solve.
        // Every diagonal is structurally present: the Newton damping stamps a
        // shift on all of them (including branch-current rows, which no
        // element declares), and pattern-based solvers drop unknown entries.
        let mut a_mat = Vec::new();
        let mut cplx_a_mat = Vec::new();
        store.stamp_patterns(&mut a_mat, &mut cplx_a_mat);
        (0..variables.len()).for_each(|idx| a_mat.push((idx, idx)));
        let solver = SolverState::new(backend).with_pattern(a_mat, cplx_a_mat)?;
        let vars_len = variables.len();

        Ok(Self {
            store,
            commands,
            settings,
            solver,
            vars: variables,
            floating_scratch: std::cell::RefCell::new(vec![true; vars_len]),
            triplet_scratch: std::cell::RefCell::new(Vec::new()),
            pair_scratch: std::cell::RefCell::new(Vec::new()),
            steps,
            initial_conditions,
        })
    }
}

pub mod help;
#[cfg(test)]
pub mod tests;
