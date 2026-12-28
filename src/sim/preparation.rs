//! Simulation Preparation - Post-Processing and Validation
//!
//! This module handles post-processing steps that prepare a simulation
//! for execution. These steps are common across all frontends.
//!
//! # Transformation Pipeline
//!
//! ```text
//! Simulation → Validate → Setup Coupled Inductors → Setup Switch Branches
//!            → Apply Autotune → PreparedSimulation
//! ```
//!
//! [`PreparedSimulation`] is the only input a [`crate::sim::Simulator`] accepts,
//! so the preparation steps cannot be skipped by accident.
//!
//! # Example
//!
//! Prepare a simulation for execution with validation and autotune:
//!
//! ```ignore
//! # use splice::frontends::Simulation;
//! # use splice::sim::preparation::PreparedSimulation;
//! let raw_sim: Simulation = /* frontend.simulation()? */;
//! let prepared_sim = PreparedSimulation::try_from(raw_sim)?;
//! // let results = simulator.run()?;
//! ```

use crate::FrontendError;
use crate::frontends::Simulation;
use crate::models::Element;
#[cfg(test)]
use crate::models::Variable;
use crate::sim::autotune::analyze_circuit_and_suggest_settings;
use crate::sim::options::SimulationOption;
use log::{error, info};
use std::collections::HashMap;
use std::sync::Arc;

/// A [`Simulation`] that passed the preparation stage.
///
/// Constructing a [`crate::sim::Simulator`] requires this type, which makes
/// the cross-element setup (coupled inductors, switch control branches) and
/// the autotune analysis unskippable: the only way to obtain one is
/// [`PreparedSimulation::try_from`].
#[derive(Debug, Clone)]
pub struct PreparedSimulation(Simulation);

impl PreparedSimulation {
    /// Unwrap the prepared simulation.
    pub fn into_inner(self) -> Simulation {
        self.0
    }

    /// The MNA variables of the prepared simulation.
    #[cfg(test)]
    pub fn variables(&self) -> &[Variable] {
        &self.0.variables
    }

    /// The number of MNA variables.
    #[cfg(test)]
    pub const fn num_variables(&self) -> usize {
        self.0.variables.len()
    }
}

impl TryFrom<Simulation> for PreparedSimulation {
    type Error = FrontendError;

    /// Prepare a raw frontend result for simulation.
    ///
    /// # Transformation
    ///
    /// `Raw Simulation → Prepared Simulation`
    ///
    /// This function performs all necessary post-processing steps:
    /// 1. Setup coupled inductor node indices
    /// 2. Resolve current-controlled switch control branches
    /// 3. Apply autotune options (if requested via `SimulationOption::AutoTune`)
    ///
    /// # Errors
    ///
    /// Returns [`FrontendError`] if coupled inductors are misconfigured.
    fn try_from(mut simulation: Simulation) -> Result<Self, Self::Error> {
        setup_coupled_inductors(&mut simulation)?;
        setup_switch_control_branches(&mut simulation);
        apply_autotune_if_requested(&mut simulation);
        Ok(Self(simulation))
    }
}

/// Setup coupled inductor node indices
///
/// Coupled inductors need special handling to link their branches.
/// This function updates the internal state of coupled inductor elements.
///
/// # Arguments
///
/// * `simulation` - Simulation to process
///
/// # Errors
///
/// Returns `FrontendError` if any coupled inductor has invalid configuration
fn setup_coupled_inductors(simulation: &mut Simulation) -> Result<(), FrontendError> {
    let coupling_errors = Element::setup_coupled_inductors(&mut simulation.elements);

    if !coupling_errors.is_empty() {
        coupling_errors.iter().for_each(|err| error!("{err}"));
        return Err(FrontendError::ParseError(format!(
            "Invalid coupled inductor configuration ({} error(s)): {}",
            coupling_errors.len(),
            coupling_errors.join("; ")
        )));
    }

    // Dual write: the store resolves the couplings itself, through the same
    // shared validation core as the bundle path, so its errors are
    // identical by construction.
    let store_errors = simulation.store.setup_coupled_inductors();
    debug_assert!(
        store_errors.is_empty(),
        "store coupled-inductor setup diverged from the bundle setup: {store_errors:?}"
    );

    Ok(())
}

/// Resolve the controlling voltage source of every current-controlled switch
/// to the MNA index of its branch current variable.
///
/// The branch current of a voltage source `V1` is stored in the variable
/// `V1#branch`, so the index is looked up by that name.
fn setup_switch_control_branches(simulation: &mut Simulation) {
    let branch_indices: HashMap<Arc<str>, usize> = simulation
        .variables
        .iter()
        .enumerate()
        .map(|(idx, var)| (var.name(), idx))
        .collect();

    simulation
        .elements
        .iter_mut()
        .filter_map(|element| match element {
            Element::Csw(csw) => Some(csw),
            _ => None,
        })
        .for_each(|csw| {
            let branch_idx = csw.control_vsource.as_ref().and_then(|source| {
                let branch_name = format!("{source}#branch");
                branch_indices.get(branch_name.as_str()).copied()
            });
            csw.set_control_branch(branch_idx);
        });

    // Dual write: the store resolves the branch indices itself, from the
    // same variable table (the store-side twin of the bundle pass above).
    simulation
        .store
        .setup_switch_control_branches(&branch_indices);
}

/// Consume the `autotune` option and prepend the suggested settings.
///
/// The suggestions are prepended so that explicit user options - applied
/// later when the option list is folded into
/// [`crate::sim::options::SimulationOptions`] - take precedence over the
/// autotuned values.
fn apply_autotune_if_requested(simulation: &mut Simulation) {
    let requested = simulation
        .options
        .iter()
        .any(|option| matches!(option, SimulationOption::AutoTune(true)));
    simulation
        .options
        .retain(|option| !matches!(option, SimulationOption::AutoTune(_)));
    if !requested {
        return;
    }

    info!("Autotune mode enabled");
    let mut suggested =
        analyze_circuit_and_suggest_settings(&simulation.elements, &simulation.commands);
    suggested.append(&mut simulation.options);
    simulation.options = suggested;
}
