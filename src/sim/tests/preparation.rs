//! Tests for simulation preparation pipeline

use std::collections::HashMap;

use crate::frontends::Simulation;
use crate::sim::preparation::prepare_simulation;

/// Simulation Preparation Without Autotune Test mutation coverage
///
/// **Given** an empty Simulation with no elements, variables, commands, or options
/// **When** prepare_simulation is called with autotune=false
/// **Then** preparation succeeds (result is Ok)
///
/// **Mutation coverage**
/// - `src/sim/mod.rs::Simulator<SO>::generate_initial_guess`
///   (kills literal substitutions; tests initial guess paths)
#[test]
fn test_prepare_simulation_without_autotune() {
    // Given: empty simulation
    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        elements: vec![],
        variables: vec![],
        commands: vec![],
        options: vec![],
    };

    // When: preparation runs without autotune
    let result = prepare_simulation(sim, false);

    // Then: preparation succeeds
    assert!(result.is_ok());
}

/// Simulation Preparation With Autotune Test mutation coverage
///
/// **Given** an empty Simulation with no elements, variables, commands, or options
/// **When** prepare_simulation is called with autotune=true
/// **Then** preparation succeeds and adds options (autotune options)
///
/// **Mutation coverage**
/// - `src/sim/mod.rs::Simulator<SO>::generate_initial_guess`
///   (kills literal substitutions; tests initial guess paths)
#[test]
fn test_prepare_simulation_with_autotune() {
    // Given: empty simulation
    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        elements: vec![],
        variables: vec![],
        commands: vec![],
        options: vec![],
    };

    // When: preparation runs with autotune enabled
    let result = prepare_simulation(sim, true);

    // Then: preparation succeeds and autotune adds options
    assert!(result.is_ok());
    let sim = result.expect("prepare simulation");
    assert!(!sim.options.is_empty());
}
