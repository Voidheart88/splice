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
//! - **Forward Euler (FE)**: First-order, explicit, limited stability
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
//! - [`API_GUIDE.md`](../../notes/API_GUIDE.md) - Public API documentation
//! - [`docs/integration.md`](../../docs/integration.md) - Integration method comparison
//! - [`crate::models`] - Circuit element definitions

#![allow(clippy::collapsible_if)]
pub(crate) mod commands;
pub mod integration;
pub(crate) mod newton_armijo;
pub(crate) mod newton_profiling;
pub mod options;
pub mod pipeline;
pub mod preparation;
pub mod simulation_result;

mod ac;
pub mod autotune; // FIXME: Is this Pub necessary?
mod dc;
mod op;
mod tran;

use std::collections::HashMap;
use std::fmt::{self, Debug};
use std::sync::Arc;

use itertools::{Itertools, izip};
use miette::Diagnostic;
use num::{Complex, One, Zero};
use thiserror::Error;

use crate::models::bjt::BJTACParams;
use crate::models::mosfet::MOSFETACParams;
use crate::sim::integration::CompanionCoeffs;
use crate::sim::newton_armijo::NewtonArmijo;

// Re-export for convenience
pub use commands::SimulationCommand;
pub use options::{IntegrationMethodEnum, SimulationOption, SimulationOptions};
pub use preparation::prepare_simulation;
// Note: NewtonArmijo and ArmijoParameters are now pub(crate) - internal only

use crate::Simulation;
use crate::models::{
    Bjt0Bundle, CapacitorBundle, DiodeBundle, Element, InductorBundle, Pairs, Triples,
    VSourceBundle, Variable,
};
use crate::solver::{LinearSystem, PatternReady, Solver, SolverError, SolverState};
use crate::spot::*;
use ac::AcSimulation;
use dc::DcSimulation;
use op::OpSimulation;
use simulation_result::Sim;
use simulation_result::SimulationResults;
use tran::TranSimulation;

#[derive(Debug, Error, Diagnostic)]
pub enum SimulatorError {
    #[error("{0}")]
    BackendError(SolverError), // FIXME: The naming can cause irritation since backends mean in this project output generators and not solver

    #[error("The Simulation did not converge after {max_iter} steps (VECTOL={tol})")]
    #[diagnostic(help("Try increasing VECTOL (current: {tol}) or check for unstable elements"))]
    NonConvergentMaxIter { max_iter: usize, tol: Numeric },

    #[error("Voltage source {0} not found")]
    #[diagnostic(help("Check the source in your .dc command"))]
    VoltageSourceNotFound(String),

    #[error("{0}")]
    #[diagnostic(help("Check your circuit for coupling errors"))]
    CircuitError(String),
}

impl From<SolverError> for SimulatorError {
    fn from(error: SolverError) -> Self {
        Self::BackendError(error)
    }
}

pub struct Simulator<SO: Solver> {
    /// The elements in the circuit.
    elements: Vec<Element>,
    /// The simulation commands to be executed.
    commands: Vec<SimulationCommand>,
    /// The typed simulation settings for the backend.
    pub(crate) settings: SimulationOptions,
    /// The variables used in the simulation.
    vars: Vec<Variable>,
    /// The solver backend, with its sparsity pattern initialized.
    pub(crate) solver: SolverState<SO, PatternReady>,
}

impl<SO: Solver> Simulator<SO> {
    pub fn run(&mut self) -> Result<SimulationResults, SimulatorError> {
        let commands = self.commands.clone();
        let results_vec = commands
            .iter()
            .map(|com| self.execute_command(com))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(results_vec.into())
    }

    fn execute_command(&mut self, comm: &SimulationCommand) -> Result<Sim, SimulatorError> {
        let res = match comm {
            SimulationCommand::Op => self.run_op()?,
            SimulationCommand::Tran(tstep, tstop) => self.run_tran(tstep, tstop)?,
            SimulationCommand::Ac(fstart, fend, steps, options) => {
                self.run_ac(fstart, fend, steps, options)?
            }
            SimulationCommand::Dc(vs, vstart, vstop, vstep, optional) => {
                self.run_dc(vs, vstart, vstop, vstep, optional)?
            }
        };
        Ok(res)
    }

    fn has_nonlinear_elements(&self) -> bool {
        self.elements.iter().any(|element| element.is_nonlinear())
    }

    fn add_var_name(&self, solution: Vec<Numeric>) -> Vec<(Variable, Numeric)> {
        izip!(&self.vars, solution)
            .map(|(var, val)| (var.clone(), val))
            .collect_vec()
    }

    fn add_complex_var_name(
        &self,
        solution: Vec<Complex<Numeric>>,
    ) -> Vec<(Variable, Complex<Numeric>)> {
        solution
            .into_iter()
            .enumerate()
            .map(|(idx, var)| (self.vars[idx].clone(), var))
            .collect_vec()
    }

    fn find_op(&mut self) -> Result<Vec<(Variable, Numeric)>, SimulatorError> {
        if !self.has_nonlinear_elements() {
            let system = self.assemble_dc();
            let x_vec = self.solver.solve(&system)?.clone();
            return Ok(self.add_var_name(x_vec));
        }

        // Use Newton-Raphson with Armijo step size control for global convergence
        let armijo_solver = NewtonArmijo::new();
        let x = self.generate_initial_guess();
        let x_current = armijo_solver.solve(&mut *self, x, VECTOL)?;

        // Profiling: report Newton-Raphson statistics when requested
        if std::env::var("SPLICE_PROFILE_NEWTON").is_ok() {
            let profile = crate::sim::newton_profiling::get_profile();
            if profile.iterations > 0 {
                profile.print_report("Nonlinear OP Analysis");
            }
        }

        Ok(self.add_var_name(x_current))
    }

    /// Assemble the constant (topology-only) linear system.
    pub(crate) fn assemble_constant(&self) -> LinearSystem {
        let mut system = LinearSystem::new(self.vars.len());
        self.stamp_triples(&mut system, Element::get_constant_triples, |sys, t| {
            sys.stamp_a(t);
        });
        self.stamp_pairs(&mut system, Element::get_constant_pairs, |sys, p| {
            sys.stamp_b(p);
        });
        // Add GMIN and RSHUNT conductances to prevent floating nodes
        self.add_gmin_rshunt(&mut system);
        system
    }

    /// Assemble the nonlinear contributions at `x_vec` on top of a base system.
    fn stamp_nonlinear(&self, x_vec: &[Numeric], system: &mut LinearSystem) {
        self.stamp_items(
            system,
            |ele| ele.get_nonlinear_triples(x_vec),
            |sys, t| sys.stamp_a(t),
        );
        self.stamp_items(
            system,
            |ele| ele.get_nonlinear_pairs(x_vec),
            |sys, p| sys.stamp_b(p),
        );
    }

    /// Assemble the DC operating-point system (constant + DC reactive stamps).
    pub(crate) fn assemble_dc(&self) -> LinearSystem {
        let mut system = self.assemble_constant();
        // Capacitor/inductor DC behavior (open/short) and coupled-inductor DC stamps.
        let dc = CompanionCoeffs::dc();
        self.stamp_triples(
            &mut system,
            |ele| ele.get_time_variant_triples(&dc),
            |sys, t| {
                sys.stamp_a(t);
            },
        );
        system
    }

    /// Assemble the operating-point system at `x_vec`.
    pub(crate) fn assemble_op(&self, x_vec: &[Numeric]) -> LinearSystem {
        let mut system = self.assemble_dc();
        self.stamp_nonlinear(x_vec, &mut system);
        system
    }

    /// Assemble the time-variant contributions on top of a base system.
    fn stamp_time_variant(
        &self,
        coeffs: &CompanionCoeffs,
        time: &Numeric,
        system: &mut LinearSystem,
    ) {
        self.stamp_triples(
            system,
            |ele| ele.get_time_variant_triples(coeffs),
            |sys, t| {
                sys.stamp_a(t);
            },
        );
        self.stamp_pairs(
            system,
            |ele| ele.get_time_variant_pairs(Some(time), coeffs),
            |sys, p| sys.stamp_b(p),
        );
    }

    /// Assemble the transient base (constant + time-variant) for one timestep.
    pub(crate) fn assemble_tran_base(
        &self,
        coeffs: &CompanionCoeffs,
        time: &Numeric,
    ) -> LinearSystem {
        let mut system = self.assemble_constant();
        self.stamp_time_variant(coeffs, time, &mut system);
        system
    }

    /// Assemble the AC system at a frequency (elements are linearized).
    pub(crate) fn assemble_ac(&self, freq: Numeric) -> LinearSystem {
        let mut system = LinearSystem::new(self.vars.len());
        self.stamp_triples(
            &mut system,
            |ele| ele.get_ac_triples(freq),
            |sys, t| {
                sys.stamp_cplx_a(t);
            },
        );
        self.stamp_pairs(
            &mut system,
            |ele| ele.get_ac_pairs(freq),
            |sys, p| {
                sys.stamp_cplx_b(p);
            },
        );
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

    /// Stamps every element's variable-length contribution into the system.
    fn stamp_items<T>(
        &self,
        system: &mut LinearSystem,
        extract: impl Fn(&Element) -> Option<Vec<T>>,
        stamp: impl Fn(&mut LinearSystem, T),
    ) {
        self.elements
            .iter()
            .filter_map(extract)
            .flatten()
            .for_each(|item| stamp(system, item));
    }

    /// Adds GMIN and RSHUNT conductances from every node to ground
    /// This prevents singular matrices in circuits with floating nodes
    fn add_gmin_rshunt(&self, system: &mut LinearSystem) {
        // FIXME: Since its task is to prevent singular matrices we could put the gmin only to floating nodes, could'nd we?
        let gmin = self.settings.gmin;
        let rshunt = self.settings.rshunt;

        // Convert RSHUNT to conductance (G = 1/R)
        let gshunt = if rshunt > 0.0 { 1.0 / rshunt } else { 0.0 };

        // Total conductance to add from each node to ground
        let g_total = gmin + gshunt;

        // Skip if both are zero
        if g_total <= 0.0 {
            return;
        }

        // Add conductance from each node to ground (node 0).
        // Only node (voltage) variables get a shunt - branch current
        // unknowns must not be regularized, otherwise genuinely singular
        // circuits (e.g. two parallel ideal voltage sources) solve to
        // numerical garbage instead of reporting MatrixNonInvertible.
        // Ground itself is never a variable, so no index needs to be skipped.
        (0..self.vars.len())
            .filter(|&idx| self.vars[idx].unit() == crate::models::Unit::Volt)
            .for_each(|idx| {
                system.stamp_a((idx, idx, g_total));
            });
    }

    pub(crate) fn generate_initial_guess(&self) -> Vec<Numeric> {
        let len = self.vars.len();
        let mut acc = vec![0.0; len];
        self.elements.iter().for_each(|element| {
            // FIXME: I'd like to have the inner iterator in a helper function
            let mut local_guess = vec![0.0; len];
            match element {
                Element::VSource(vsource) => Self::guess_vsource(vsource, &mut local_guess),
                Element::Diode(diode) => Self::guess_diode(diode, &mut local_guess),
                Element::Bjt0(bjt) => Self::guess_bjt(bjt, &mut local_guess),
                _ => {}
            }

            local_guess
                .iter()
                .enumerate()
                .for_each(|(i, &val)| acc[i] += val);
        });

        acc
    }

    fn guess_vsource(vsource: &VSourceBundle, local_guess: &mut [Numeric]) {
        let value = vsource.value();
        if let Some(node0_idx) = vsource.node0_idx() {
            local_guess[node0_idx] = -value;
        }
        if let Some(node1_idx) = vsource.node1_idx() {
            local_guess[node1_idx] = value;
        }
    }

    fn guess_diode(diode: &DiodeBundle, local_guess: &mut [Numeric]) {
        let half = DIO_GUESS / (Numeric::one() + Numeric::one());
        match (diode.a_idx(), diode.c_idx()) {
            (None, Some(c_idx)) => local_guess[c_idx] = -half,
            (Some(a_idx), None) => local_guess[a_idx] = DIO_GUESS,
            (Some(a_idx), Some(c_idx)) => {
                local_guess[a_idx] = half;
                local_guess[c_idx] = -half;
            }
            _ => {}
        }
    }

    fn guess_bjt(bjt: &Bjt0Bundle, local_guess: &mut [Numeric]) {
        // Assume Vbe ≈ 0.7V, Vbc ≈ 0V (reverse-biased)
        match (bjt.b_idx(), bjt.e_idx()) {
            (Some(b), Some(e)) => {
                local_guess[b] = DIO_GUESS; // Vb ≈ 0.7V above ground
                local_guess[e] = 0.0; // Ve = 0 (emitter at ground reference)
            }
            (Some(b), None) => local_guess[b] = DIO_GUESS, // emitter grounded
            (None, Some(e)) => local_guess[e] = -DIO_GUESS, // base grounded
            _ => {}
        }
        // Collector voltage: assume some bias, start at 0
        if let Some(c) = bjt.c_idx() {
            local_guess[c] = 0.0;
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

    /// Returns a mask indicating which solution entries are node voltages
    /// (as opposed to branch currents). Used for junction-style step limiting.
    pub(crate) fn voltage_var_mask(&self) -> Vec<bool> {
        self.vars
            .iter()
            .map(|var| var.unit() == crate::models::Unit::Volt)
            .collect()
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
        let error_estimate: Numeric = x_prev
            .iter()
            .zip(x_current.iter())
            .map(|(&prev, &curr)| {
                // Relative error with protection against division by zero
                let denominator = prev.abs().max(curr.abs()).max(NUMERIC_EPSILON);
                (curr - prev).abs() / denominator
            })
            .sum(); // FIXME this is a sum of differences and sounds so generic, that it can be a generic math. helper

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
    fn update_capacitor_voltages(&mut self, x_vec: &[Numeric], coeffs: &CompanionCoeffs) {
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

        // Update standalone inductors in place.
        self.elements.iter_mut().for_each(|element| {
            if let Element::Inductor(ind) = element {
                let voltage = Self::inductor_voltage(ind, x_vec);
                let current = Self::inductor_current(ind, x_vec, coeffs);
                ind.set_previous_voltage(voltage);
                ind.update_previous_current(current);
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

impl<SO: Solver> TryFrom<Simulation> for Simulator<SO> {
    type Error = SimulatorError;

    /// Builds a simulator (solver backend + sparsity pattern) from a simulation.
    ///
    /// # Errors
    ///
    /// Returns [`SimulatorError`] if the solver backend cannot be created or
    /// its sparsity pattern cannot be initialized.
    fn try_from(sim: Simulation) -> Result<Self, Self::Error> {
        let Simulation {
            commands,
            options,
            mut elements,
            variables,
            models,
            ..
        } = sim;

        // Resolve model parameters for devices with models
        elements
            .iter_mut()
            .filter_map(|e| match e {
                Element::Diode(d) => Some(d),
                _ => None,
            })
            .for_each(|diode| diode.resolve_model(&models));

        elements
            .iter_mut()
            .filter_map(|e| match e {
                Element::Bjt0(b) => Some(b),
                _ => None,
            })
            .for_each(|bjt| bjt.resolve_model(&models));

        elements
            .iter_mut()
            .filter_map(|e| match e {
                Element::Jfet0(j) => Some(j),
                _ => None,
            })
            .for_each(|jfet| jfet.resolve_model(&models));

        elements
            .iter_mut()
            .filter_map(|e| match e {
                Element::Mos0(m) => Some(m),
                _ => None,
            })
            .for_each(|mos| mos.resolve_model(&models));

        elements
            .iter_mut()
            .filter_map(|e| match e {
                Element::Sw(s) => Some(s),
                _ => None,
            })
            .for_each(|sw| sw.resolve_model(&models));

        elements
            .iter_mut()
            .filter_map(|e| match e {
                Element::Csw(c) => Some(c),
                _ => None,
            })
            .for_each(|csw| csw.resolve_model(&models));

        let backend = SO::new(variables.len())?;

        // Collect the sparsity pattern once from the element topology and
        // initialize the solver. The typestate guarantees this happens exactly
        // once before any numerical solve.
        let a_mat: Vec<(usize, usize)> = elements
            .iter()
            .filter_map(|ele| ele.get_triple_indices())
            .flatten()
            .collect();
        let cplx_a_mat: Vec<(usize, usize)> = elements
            .iter()
            .filter_map(|ele| ele.get_cplx_triple_indices())
            .flatten()
            .collect();
        let solver = SolverState::new(backend).with_pattern(a_mat, cplx_a_mat)?;

        Ok(Self {
            elements,
            commands,
            settings: options.into(),
            solver,
            vars: variables,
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

/// Small-signal parameters extracted from nonlinear devices
/// Uses index-based lookup instead of string-keyed HashMap for better performance.
/// The index corresponds to the element's position in the simulator's elements vector.
pub(crate) struct SmallSignalParams {
    pub(crate) diode_g: Vec<Numeric>,
    pub(crate) diode_c: Vec<Numeric>, // Junction + diffusion capacitance
    pub(crate) bjt_params: Vec<BJTACParams>,
    pub(crate) mos_params: Vec<MOSFETACParams>,
}

impl SmallSignalParams {
    pub(crate) fn new() -> Self {
        Self {
            diode_g: Vec::new(),
            diode_c: Vec::new(),
            bjt_params: Vec::new(),
            mos_params: Vec::new(),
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
    }
}

impl Default for SmallSignalParams {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
