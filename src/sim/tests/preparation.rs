//! Tests for simulation preparation pipeline

use crate::frontends::Simulation;
use crate::sim::preparation::prepare_simulation;

#[test]
fn test_prepare_simulation_without_autotune() {
    // Test basic preparation without autotune
    let sim = Simulation {
        elements: vec![],
        variables: vec![],
        commands: vec![],
        options: vec![],
    };
    
    let result = prepare_simulation(sim, false);
    assert!(result.is_ok());
}

#[test]
fn test_prepare_simulation_with_autotune() {
    // Test preparation with autotune enabled
    let sim = Simulation {
        elements: vec![],
        variables: vec![],
        commands: vec![],
        options: vec![],
    };
    
    let result = prepare_simulation(sim, true);
    assert!(result.is_ok());
    // Autotune should add options
    let sim = result.unwrap();
    assert!(!sim.options.is_empty());
}
