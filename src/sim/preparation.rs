//! Simulation Preparation - Post-Processing and Validation
//!
//! This module handles post-processing steps that prepare a simulation
//! for execution. These steps are common across all frontends.
//!
//! # Transformation Pipeline
//!
//! ```text
//! Raw Simulation → Validate → Setup Coupled Inductors → Apply Autotune → Prepared Simulation
//! ```
//!
//! # Example
//!
//! Prepare simulation for execution with validation and autotune:
//!
//! ```ignore
//! # use splice::frontends::Simulation;
//! # use splice::sim::preparation::prepare_simulation;
//! let raw_sim: Simulation = /* frontend.simulation()? */;
//! let prepared_sim = prepare_simulation(raw_sim, true)?;
//! // let results = simulator.run()?;
//! ```

use crate::FrontendError;
use crate::frontends::Simulation;
use crate::models::Element;
use log::{error, info};
use std::collections::HashMap;
use std::sync::Arc;

/// Prepare a simulation for execution
///
/// # Transformation
///
/// `Raw Simulation → Prepared Simulation`
///
/// This function performs all necessary post-processing steps:
/// 1. Setup coupled inductor node indices
/// 2. Apply autotune options (if enabled)
/// 3. Validate simulation consistency
///
/// # Arguments
///
/// * `simulation` - Raw simulation from frontend
/// * `autotune` - Whether to apply autotune analysis
///
/// # Returns
///
/// A prepared simulation ready for solver execution
///
/// # Errors
///
/// Returns error if:
/// - Coupled inductor setup fails
/// - Autotune analysis fails
/// - Simulation validation fails
pub fn prepare_simulation(
    mut simulation: Simulation,
    autotune: bool,
) -> Result<Simulation, FrontendError> {
    // Stage 1: Setup coupled inductors.
    // This must run after parsing: coupling needs the node indices and values
    // of the coupled inductors, which are only known once every element exists.
    setup_coupled_inductors(&mut simulation)?;

    // Stage 2: Resolve current-controlled switch control branches.
    // The controlling voltage source is only known once all variables exist.
    setup_switch_control_branches(&mut simulation);

    // Stage 3: Apply autotune (if enabled)
    if autotune {
        apply_autotune(&mut simulation)?;
    }

    // Stage 4: Validate (already done by validate_unique_elements in frontends)
    // Additional validation can be added here

    Ok(simulation)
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
}

/// Apply autotune analysis to simulation
///
/// Analyzes the circuit and suggests optimal simulation settings.
/// This can improve convergence and performance.
///
/// # Arguments
///
/// * `simulation` - Simulation to analyze and tune
///
/// # Errors
///
/// Returns error if autotune analysis fails
fn apply_autotune(simulation: &mut Simulation) -> Result<(), FrontendError> {
    info!("Autotune mode enabled");

    let autotune_options = crate::sim::autotune::analyze_circuit_and_suggest_settings(
        &simulation.elements,
        &simulation.commands,
    );

    simulation.options.extend(autotune_options);

    Ok(())
}
