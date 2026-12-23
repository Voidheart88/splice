//! Tests for simulation preparation pipeline

use std::collections::HashMap;

use crate::frontends::Simulation;
use crate::sim::PreparedSimulation;
use crate::sim::options::{IntegrationMethodEnum, SimulationOption};

/// Build an empty raw simulation with the given options.
fn empty_simulation(options: Vec<SimulationOption>) -> Simulation {
    Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        elements: vec![],
        variables: vec![],
        commands: vec![],
        options,
    }
}

/// Simulation Preparation Without Autotune Test
///
/// **Given** an empty Simulation with no elements, variables, commands, or options
/// **When** `PreparedSimulation::try_from` is called
/// **Then** preparation succeeds and adds no options
///
/// **Mutation coverage**
/// - `src/sim/preparation.rs` - `apply_autotune_if_requested`
///   (kills mutants that drop the `requested` check or add suggestions unconditionally)
///
/// **Characterization**
/// - Asserts preparation of an empty simulation adds no options; catches
///   suggestions being injected when autotune was not requested.
///
/// Tags: [contract,pipeline]
#[test]
fn test_prepare_simulation_without_autotune() {
    // Given: empty simulation
    let sim = empty_simulation(vec![]);

    // When: preparation runs without an autotune option
    let result = PreparedSimulation::try_from(sim);

    // Then: preparation succeeds and the option list stays empty
    let prepared = result.expect("prepare simulation");
    assert!(prepared.into_inner().options.is_empty());
}

/// Simulation Preparation With Autotune Test
///
/// **Given** an empty Simulation whose options request autotune
/// **When** `PreparedSimulation::try_from` is called
/// **Then** preparation succeeds, consumes the autotune option and adds suggestions
///
/// **Mutation coverage**
/// - `src/sim/preparation.rs` - `apply_autotune_if_requested`
///   (kills mutants in the retain of `AutoTune` and the prepend of suggestions)
///
/// **Characterization**
/// - Asserts autotune both adds suggestions and strips itself; catches a
///   dropped retain or an early return before suggestions are prepended.
///
/// Tags: [contract,pipeline]
#[test]
fn test_prepare_simulation_with_autotune() {
    // Given: empty simulation requesting autotune
    let sim = empty_simulation(vec![SimulationOption::AutoTune(true)]);

    // When: preparation runs with autotune enabled
    let result = PreparedSimulation::try_from(sim);

    // Then: preparation succeeds, autotune adds options and is consumed itself
    let prepared = result.expect("prepare simulation").into_inner();
    assert!(!prepared.options.is_empty());
    assert!(
        !prepared
            .options
            .iter()
            .any(|option| matches!(option, SimulationOption::AutoTune(_))),
        "the autotune option must be stripped during preparation"
    );
}

/// Explicit Options Win Over Autotune Test
///
/// **Given** a Simulation that requests autotune and sets an integration method
/// **When** `PreparedSimulation::try_from` is called
/// **Then** the explicit method comes last, so folding the options keeps it
///
/// **Mutation coverage**
/// - `src/sim/preparation.rs` - `apply_autotune_if_requested`
///   (kills mutants that append the suggestions instead of prepending them)
///
/// **Characterization**
/// - Checks ordering semantics: the explicit method must be the last one, so
///   appended (not prepended) suggestions would fail; does not check values.
///
/// Tags: [contract,pipeline]
#[test]
fn test_explicit_options_win_over_autotune() {
    // Given: autotune requested plus an explicit integration method
    let sim = empty_simulation(vec![
        SimulationOption::AutoTune(true),
        SimulationOption::IntegrationMethod(IntegrationMethodEnum::Trapezoidal),
    ]);

    // When: preparation runs
    let prepared = PreparedSimulation::try_from(sim)
        .expect("prepare simulation")
        .into_inner();

    // Then: the last integration method in the list is the explicit one
    let last_method = prepared
        .options
        .iter()
        .rev()
        .find_map(|option| match option {
            SimulationOption::IntegrationMethod(method) => Some(method.clone()),
            _ => None,
        });
    assert_eq!(last_method, Some(IntegrationMethodEnum::Trapezoidal));
}
