/// Tests for IntegratorBundle
use super::*;

/// [IntegratorBundle] Create an integrator and verify its name mutation coverage
///
/// **Given** an integrator with name "INT1" and no connections
/// **When** the integrator bundle is created
/// **Then** the name is correctly set
///
/// **Mutation coverage**
/// - `src/models/integrator.rs` — `IntegratorBundle::new`
///   (kills literal substitutions; tests constructor return paths)
///
/// **Characterization**
/// - Only the name is asserted; no behavior is checked.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_integrator_creation() {
    // Given: an integrator with name "INT1" and no connections
    let integrator = IntegratorBundle::new("INT1".into(), None, None, 1.0, 0.0);

    // Then: the name is correctly set
    assert_eq!(integrator.name(), "INT1".into());
}

/// [IntegratorBundle] Verify gain property of an integrator mutation coverage
///
/// **Given** an integrator with gain 2.5
/// **When** the integrator bundle is created
/// **Then** the gain is correctly set to 2.5
///
/// **Mutation coverage**
/// - `src/models/integrator.rs` — `IntegratorBundle::new`
///   (kills literal substitutions; tests constructor return paths)
///
/// **Characterization**
/// - Catches a dropped gain in the constructor; exact value.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_integrator_with_gain() {
    // Given: an integrator with gain 2.5
    let integrator = IntegratorBundle::new("INT1".into(), None, None, 2.5, 0.0);

    // Then: the gain is correctly set to 2.5
    assert_eq!(integrator.gain(), 2.5);
}

/// [IntegratorBundle] Verify initial condition of an integrator mutation coverage
///
/// **Given** an integrator with initial condition 5.0
/// **When** the integrator bundle is created
/// **Then** initial_condition and previous_output are both 5.0
///
/// **Mutation coverage**
/// - `src/models/integrator.rs` — `IntegratorBundle::new`
///   (kills literal substitutions; tests constructor return paths)
///
/// **Characterization**
/// - Catches initial condition not seeding previous_output; exact values.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_integrator_initial_condition() {
    // Given: an integrator with initial condition 5.0
    let integrator = IntegratorBundle::new("INT1".into(), None, None, 1.0, 5.0);

    // Then: initial_condition and previous_output are both 5.0
    assert_eq!(integrator.initial_condition(), 5.0);
    assert_eq!(integrator.previous_output(), 5.0);
}

/// [IntegratorBundle] Verify input and output indices
///
/// **Given** an integrator with input at index 0 and output at index 1
/// **When** input_idx and output_idx are queried
/// **Then** they return the correct indices
///
/// **Characterization**
/// - Catches swapped or lost terminal indices; exact Option values.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_integrator_input_output_idx() {
    use crate::models::Unit;

    // Given: an integrator with input at index 0 and output at index 1
    let input = Variable::new("in".into(), Unit::Volt, 0);
    let output = Variable::new("out".into(), Unit::Volt, 1);

    let integrator = IntegratorBundle::new("INT1".into(), Some(input), Some(output), 1.0, 0.0);

    // When: input_idx and output_idx are queried
    // Then: they return the correct indices
    assert_eq!(integrator.input_idx(), Some(0));
    assert_eq!(integrator.output_idx(), Some(1));
}

/// [IntegratorBundle] Verify update_previous_output function
///
/// **Given** an integrator with output at index 1
/// **When** update_previous_output is called with x_vec where x[1]=7.5
/// **Then** previous_output is updated to 7.5
///
/// **Characterization**
/// - Catches a wrong index lookup when recording the solved output; exact
///   before/after values.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_integrator_update_previous_output() {
    use crate::models::Unit;

    // Given: an integrator with output at index 1
    let input = Variable::new("in".into(), Unit::Volt, 0);
    let output = Variable::new("out".into(), Unit::Volt, 1);

    let mut integrator = IntegratorBundle::new("INT1".into(), Some(input), Some(output), 1.0, 0.0);

    // Initial previous_output should be initial_condition
    assert_eq!(integrator.previous_output(), 0.0);

    // When: update_previous_output is called with x_vec where x[1]=7.5
    let x_vec = vec![1.0, 7.5, 3.0];
    integrator.update_previous_output(&x_vec);

    // Then: previous_output is updated to 7.5
    assert_eq!(integrator.previous_output(), 7.5);
}

/// [IntegratorBundle] Verify reset function restores initial condition
///
/// **Given** an integrator with initial condition 10.0 and modified previous_output=5.0
/// **When** reset is called
/// **Then** previous_output is restored to initial condition (10.0)
///
/// **Characterization**
/// - Catches reset not restoring the initial condition; exact values.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_integrator_reset() {
    use crate::models::Unit;

    // Given: an integrator with initial condition 10.0 and modified previous_output=5.0
    let input = Variable::new("in".into(), Unit::Volt, 0);
    let output = Variable::new("out".into(), Unit::Volt, 1);

    let mut integrator = IntegratorBundle::new(
        "INT1".into(),
        Some(input),
        Some(output),
        1.0,
        10.0, // initial condition = 10
    );

    // Change previous_output
    integrator.previous_output = 5.0;
    assert_eq!(integrator.previous_output(), 5.0);

    // When: reset is called
    integrator.reset();

    // Then: previous_output is restored to initial condition (10.0)
    assert_eq!(integrator.previous_output(), 10.0);
}

/// [SerdeIntegrator] processing creates an integrator with both terminals
///
/// **Given** a SerdeIntegrator "INT1" from "in" to "out" with gain 2 and
/// initial condition 5
/// **When** it is processed into an element
/// **Then** the integrator carries both values and two variables were created
///
/// **Characterization**
/// - Coverage test for the serde conversion; exact value oracle.
#[test]
fn test_serde_integrator_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    let serde_integrator = crate::models::integrator::serde::SerdeIntegrator {
        name: "INT1".to_string(),
        input: "in".to_string(),
        output: "out".to_string(),
        gain: 2.0,
        initial_condition: 5.0,
    };
    let mut variables = Vec::new();
    let mut var_map = std::collections::HashMap::new();
    let element = serde_integrator.process(&mut variables, &mut var_map);
    match element {
        Element::Integrator(integrator) => {
            assert_eq!(integrator.gain(), 2.0);
            assert_eq!(integrator.initial_condition(), 5.0);
        }
        other => panic!("expected integrator, got {other:?}"),
    }
    assert_eq!(variables.len(), 2);
}

/// [IntegratorBundle] the previous values update only for in-range indices
///
/// **Given** an integrator with output at index 1 and input at index 0
/// **When** `update_previous_output` is called with a valid vector, then an
/// empty one
/// **Then** the values and history update once and are unchanged (no panic)
/// afterwards
///
/// **Mutation coverage**
/// - `src/models/integrator/mod.rs` -
///   `IntegratorBundle::update_previous_output`,
///   `IntegratorBundle::output_history`
///   (kills `<` -> `<=`/`==`/`>` on both index guards and the history
///   FnValue replacements)
#[test]
fn test_integrator_update_previous_output_bounds() {
    let mut integrator = IntegratorBundle::new(
        "INT1".into(),
        Some(Variable::new("in".into(), Unit::Volt, 0)),
        Some(Variable::new("out".into(), Unit::Volt, 1)),
        1.0,
        5.0,
    );
    integrator.update_previous_output(&[2.0, 7.5]);
    assert_eq!(integrator.previous_input(), 2.0);
    assert_eq!(integrator.previous_output(), 7.5);
    assert_eq!(integrator.output_history()[0], 7.5);

    integrator.update_previous_output(&[]);
    assert_eq!(integrator.previous_input(), 2.0);
    assert_eq!(integrator.previous_output(), 7.5);

    // Output index equal to the length is out of range (strict <).
    integrator.update_previous_output(&[9.0]);
    assert_eq!(integrator.previous_output(), 7.5);
}
