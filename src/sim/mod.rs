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

pub(crate) mod commands;
pub mod integration; // FIXME: Is this Pub necessary?
pub(crate) mod newton_armijo;
pub(crate) mod newton_profiling;
pub mod options; // FIXME: Is this Pub necessary?
pub mod preparation; // FIXME: Is this Pub necessary?
pub mod simulation_result; // FIXME: Is this Pub necessary?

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
use crate::sim::newton_armijo::NewtonArmijo;

// Re-export for convenience
pub use commands::SimulationCommand;
pub use integration::IntegrationMethod;
pub use options::{IntegrationMethodEnum, SimulationOption};
pub use preparation::prepare_simulation;
// Note: NewtonArmijo and ArmijoParameters are now pub(crate) - internal only

use crate::Simulation;
use crate::models::{
    Bjt0Bundle, CoupledInductorsBundle, DiodeBundle, Element, InductorBundle, VSourceBundle,
    Variable,
};
use crate::solver::{Solver, SolverError};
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
    /// The simulation options for the backend.
    options: Vec<SimulationOption>,
    /// The variables used in the simulation.
    vars: Vec<Variable>,
    /// The backend used for solving the circuit equations.
    pub(crate) solver: SO,
}

impl<SO: Solver> Simulator<SO> {
    /// Returns the integration method to use for transient simulation
    /// Defaults to `BackwardEuler` for stability
    fn get_integration_method(&self) -> IntegrationMethodEnum {
        self.options
            .iter()
            .find_map(|opt| match opt {
                SimulationOption::IntegrationMethod(method) => Some(method.clone()),
                _ => None,
            })
            .unwrap_or(IntegrationMethodEnum::BackwardEuler)
    }

    /// Returns the GMIN value (minimum conductance to ground)
    /// Defaults to 1e-12 S if not specified
    fn get_gmin(&self) -> Numeric {
        self.options
            .iter()
            .find_map(|opt| match opt {
                SimulationOption::GMin(value) => Some(*value),
                _ => None,
            })
            .unwrap_or(crate::sim::options::defaults::GMIN)
    }

    /// Returns the RSHUNT value (shunt resistance to ground)
    /// Defaults to 1e9 Ω if not specified
    fn get_rshunt(&self) -> Numeric {
        self.options
            .iter()
            .find_map(|opt| match opt {
                SimulationOption::RShunt(value) => Some(*value),
                _ => None,
            })
            .unwrap_or(crate::sim::options::defaults::RSHUNT)
    }

    /// Returns the relative tolerance for Newton convergence.
    fn get_reltol(&self) -> Numeric {
        self.options
            .iter()
            .find_map(|opt| match opt {
                SimulationOption::RelTol(value) => Some(*value),
                _ => None,
            })
            .unwrap_or(DEFAULT_RELTOL)
    }

    /// Returns the absolute tolerance for Newton convergence.
    fn get_abstol(&self) -> Numeric {
        self.options
            .iter()
            .find_map(|opt| match opt {
                // FIXME: Since this pattern is often seen, you might want to make a generic helper here
                SimulationOption::AbsTol(value) => Some(*value),
                _ => None,
            })
            .unwrap_or(DEFAULT_ABSTOL)
    }

    /// Returns the maximum number of Newton iterations.
    pub(crate) fn get_maxiter(&self) -> usize {
        self.options
            .iter()
            .find_map(|opt| match opt {
                // FIXME: Since this pattern is often seen, you might want to make a generic helper here
                SimulationOption::MaxIter(value) => Some(*value),
                _ => None,
            })
            .unwrap_or(DEFAULT_MAXITER)
    }

    pub fn run(&mut self) -> Result<SimulationResults, SimulatorError> {
        //Inits matrices and sparsity patterns
        self.init_solver()?; // CHECK: Can this be rewritten as a typestate pattern? I'm very confident it could

        let commands = self.commands.clone();
        let results_vec = commands
            .iter()
            .map(|com| self.execute_command(com))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(SimulationResults {
            results: results_vec,
            // FIXME: This Clone is expensive. Since the options are part of the
            // simulation and are necessary in later stages (like output), this
            // Object should be part of the data transformation and should not
            // be used after this point.
            options: self.options.clone(),
        })
    }

    fn init_solver(&mut self) -> Result<(), SimulatorError> {
        // FIXME: This is a good opportunity for a typestate pattern
        let a_mat: Vec<(usize, usize)> = self
            .elements
            .iter()
            .filter_map(|ele| ele.get_triple_indices())
            .flatten()
            .collect();

        let cplx_a_mat: Vec<(usize, usize)> = self
            .elements
            .iter()
            .filter_map(|ele| ele.get_cplx_triple_indices())
            .flatten()
            .collect();

        self.solver.try_init(a_mat, cplx_a_mat)?;
        Ok(())
    }

    fn execute_command(&mut self, comm: &SimulationCommand) -> Result<Sim, SimulatorError> {
        self.solver.reset();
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
        self.solver.reset();
        self.build_constant_a_mat();
        self.build_constant_b_vec();

        if !self.has_nonlinear_elements() {
            let x_vec = self.solver.solve()?.clone();
            let res = self.add_var_name(x_vec);
            return Ok(res);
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

        let res = self.add_var_name(x_current);
        Ok(res)
    }

    pub(crate) fn build_constant_a_mat(&mut self) {
        self.elements
            .iter()
            .filter_map(|ele| ele.get_constant_triples())
            .flat_map(|triples| triples.data())
            .for_each(|triplet| self.solver.insert_a(&triplet));

        // Add GMIN and RSHUNT conductances to prevent floating nodes
        self.add_gmin_rshunt();
    }

    pub(crate) fn build_constant_b_vec(&mut self) {
        self.elements
            .iter()
            .filter_map(|ele| ele.get_constant_pairs())
            .flat_map(|pairs| pairs.data())
            .for_each(|pair| self.solver.insert_b(&pair));
    }

    fn build_time_variant_a_mat(&mut self, delta_t: &Numeric) {
        self.elements
            .iter()
            .filter_map(|ele| ele.get_time_variant_triples(delta_t))
            .flat_map(|triples| triples.data())
            .for_each(|triplet| self.solver.insert_a(&triplet));
    }

    fn build_time_variant_a_mat_trapezoidal(&mut self, delta_t: &Numeric) {
        self.elements
            .iter()
            .filter_map(|ele| ele.get_time_variant_triples_trapezoidal(delta_t))
            .flat_map(|triples| triples.data())
            .for_each(|triplet| self.solver.insert_a(&triplet));
    }

    fn build_time_variant_b_vec(&mut self, time: &Numeric, delta_t: &Numeric) {
        self.elements
            .iter()
            .filter_map(|ele| ele.get_time_variant_pairs(Some(time), delta_t))
            .flat_map(|pairs| pairs.data())
            .for_each(|pair| self.solver.insert_b(&pair));
    }

    fn build_time_variant_b_vec_trapezoidal(&mut self, time: &Numeric, delta_t: &Numeric) {
        self.elements
            .iter()
            .filter_map(|ele| ele.get_time_variant_pairs_trapezoidal(Some(time), delta_t))
            .flat_map(|pairs| pairs.data())
            .for_each(|pair| self.solver.insert_b(&pair));
    }

    fn build_time_variant_b_vec_bdf(&mut self, time: &Numeric, delta_t: &Numeric) {
        self.elements
            .iter()
            .filter_map(|ele| ele.get_time_variant_pairs_bdf(Some(time), delta_t))
            .flat_map(|pairs| pairs.data())
            .for_each(|pair| self.solver.insert_b(&pair));
    }

    fn build_nonlinear_a_mat(&mut self, x_vec: &[Numeric]) {
        self.elements
            .iter()
            .filter_map(|ele| ele.get_nonlinear_triples(x_vec))
            .flatten()
            .for_each(|triplet| self.solver.insert_a(&triplet));
    }

    fn build_nonlinear_b_vec(&mut self, x_vec: &[Numeric]) {
        self.elements
            .iter()
            .filter_map(|ele| ele.get_nonlinear_pairs(x_vec))
            .flatten()
            .for_each(|pair| self.solver.insert_b(&pair));
    }

    fn build_ac_a_mat(&mut self, freq: Numeric) {
        self.elements
            .iter()
            .filter_map(|ele| ele.get_ac_triples(freq))
            .flat_map(|triples| triples.data())
            .for_each(|triplet| self.solver.insert_cplx_a(&triplet));
    }

    fn build_ac_b_vec(&mut self, freq: Numeric) {
        self.elements
            .iter()
            .filter_map(|ele| ele.get_ac_pairs(freq))
            .flat_map(|pairs| pairs.data())
            .for_each(|pair| self.solver.insert_cplx_b(&pair));
    }

    /// Adds GMIN and RSHUNT conductances from every node to ground
    /// This prevents singular matrices in circuits with floating nodes
    fn add_gmin_rshunt(&mut self) {
        // FIXME: Since its task is to prevent singular matrices we could put the gmin only to floating nodes, could'nd we?
        let gmin = self.get_gmin();
        let rshunt = self.get_rshunt();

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
                self.solver.insert_a(&(idx, idx, g_total));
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
        let reltol = self.get_reltol();
        let abstol = self.get_abstol();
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
                let denominator = prev.abs().max(curr.abs()).max(1e-12);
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

    /// Updates capacitor voltages after each time step for proper transient simulation
    /// This is crucial for correct integration of capacitor behavior
    fn update_capacitor_voltages(&mut self, x_vec: &[Numeric]) {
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
                // Always update with the actual voltage across the capacitor.
                // This works for both OP initialization and transient steps.
                cap.update_previous_voltage(v_node0 - v_node1);
            });
    }

    /// Resolve a node's voltage, treating a missing node as ground.
    fn node_voltage(node: Option<&Variable>, x_vec: &[Numeric]) -> Numeric {
        node.map_or_else(Numeric::zero, |n| x_vec[n.idx()])
    }

    /// Compute the updated current for one inductor.
    fn inductor_current(
        ind: &InductorBundle,
        x_vec: &[Numeric],
        delta_t: &Numeric,
    ) -> (Arc<str>, Numeric) {
        let voltage = Self::node_voltage(ind.node0.as_ref(), x_vec)
            - Self::node_voltage(ind.node1.as_ref(), x_vec);
        // Backward Euler: I_k = I_{k-1} + (dt/L) * V_k
        let current = f64::mul_add(delta_t / ind.value, voltage, ind.previous_current());
        (ind.name.clone(), current)
    }

    /// Compute the voltage across one inductor.
    fn inductor_voltage(ind: &InductorBundle, x_vec: &[Numeric]) -> (Arc<str>, Numeric) {
        let voltage = Self::node_voltage(ind.node0.as_ref(), x_vec)
            - Self::node_voltage(ind.node1.as_ref(), x_vec);
        (ind.name.clone(), voltage)
    }

    /// Apply cached current/voltage values to one inductor.
    fn apply_inductor_update(
        ind: &mut InductorBundle,
        currents: &HashMap<Arc<str>, Numeric>,
        voltages: &HashMap<Arc<str>, Numeric>,
    ) {
        if let Some(&current) = currents.get(&ind.name) {
            ind.update_previous_current(current);
        }
        if let Some(&voltage) = voltages.get(&ind.name) {
            ind.set_previous_voltage(voltage);
        }
    }

    /// Apply cached currents to one coupled-inductor pair.
    fn apply_coupled_update(
        coupled: &mut CoupledInductorsBundle,
        currents: &HashMap<Arc<str>, Numeric>,
    ) {
        let (Some(&current1), Some(&current2)) = (
            currents.get(&coupled.inductor1()),
            currents.get(&coupled.inductor2()),
        ) else {
            return;
        };
        coupled.update_previous_currents(current1, current2);
    }

    /// This is crucial for correct integration of inductor behavior
    fn update_inductor_currents(&mut self, x_vec: &[Numeric], delta_t: &Numeric) {
        // First, collect all inductor currents and voltages
        let inductor_currents: HashMap<Arc<str>, Numeric> = self
            .elements
            .iter()
            .filter_map(|element| match element {
                Element::Inductor(ind) => Some(Self::inductor_current(ind, x_vec, delta_t)),
                _ => None,
            })
            .collect();

        let inductor_voltages: HashMap<Arc<str>, Numeric> = self
            .elements
            .iter()
            .filter_map(|element| match element {
                Element::Inductor(ind) => Some(Self::inductor_voltage(ind, x_vec)),
                _ => None,
            })
            .collect();

        // Update inductor currents and voltages
        self.elements
            .iter_mut()
            .filter_map(|element| match element {
                Element::Inductor(ind) => Some(ind),
                _ => None,
            })
            .for_each(|ind| {
                Self::apply_inductor_update(ind, &inductor_currents, &inductor_voltages);
            });

        // Update coupled inductor currents
        self.elements
            .iter_mut()
            .filter_map(|element| match element {
                Element::CoupledInductors(coupled) => Some(coupled),
                _ => None,
            })
            .for_each(|coupled| Self::apply_coupled_update(coupled, &inductor_currents));
    }
}

impl<SO: Solver> Debug for Simulator<SO> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Simulator").finish()
    }
}

impl<SO: Solver> From<Simulation> for Simulator<SO> {
    fn from(sim: Simulation) -> Self {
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

        let backend = SO::new(variables.len())
            .expect("Failed to create solver backend. This indicates a system resource limitation or invalid configuration.");

        Self {
            elements,
            commands,
            options,
            solver: backend,
            vars: variables,
        }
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
pub(crate) struct SmallSignalParams {
    pub(crate) diode_g: HashMap<String, Numeric>,
    pub(crate) diode_c: HashMap<String, Numeric>, // Junction + diffusion capacitance
    pub(crate) bjt_params: HashMap<String, BJTACParams>,
    pub(crate) mos_params: HashMap<String, MOSFETACParams>,
}

impl SmallSignalParams {
    pub(crate) fn new() -> Self {
        Self {
            diode_g: HashMap::new(),
            diode_c: HashMap::new(),
            bjt_params: HashMap::new(),
            mos_params: HashMap::new(),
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
