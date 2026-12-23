/// Tests for IntegratorBundle
use super::*;
use crate::sim::options::IntegrationMethodEnum;

/// Backward Euler companion coefficients for a timestep.
fn be(delta_t: Numeric) -> CompanionCoeffs {
    CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, delta_t)
}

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

/// [IntegratorBundle] Verify stamp_indices for an integrator
///
/// **Given** an integrator with input and output connected
/// **When** stamp_indices is generated
/// **Then** it returns Some with 2 entries (output->output and output->input)
///
/// **Characterization**
/// - Count-only oracle for the stamp pattern; entry contents unchecked.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_integrator_stamp_indices() {
    use crate::models::Unit;

    // Given: an integrator with input and output connected
    let input = Variable::new("in".into(), Unit::Volt, 0);
    let output = Variable::new("out".into(), Unit::Volt, 1);

    let integrator = IntegratorBundle::new("INT1".into(), Some(input), Some(output), 1.0, 0.0);

    // When: stamp_indices is generated
    let stamp_indices = integrator.stamp_indices();

    // Then: it returns Some with 2 entries (output->output and output->input)
    assert!(stamp_indices.is_some());
    let idx = stamp_indices.expect("stamp indices");
    assert_eq!(idx.len(), 2); // output->output and output->input
}

/// [IntegratorBundle] Verify triples for an integrator with time step
///
/// **Given** an integrator with dt=0.001s, gain=1.0
/// **When** triples are generated for transient analysis
/// **Then** output->output=1 and output->input=-dt*gain
///
/// **Characterization**
/// - Catches a wrong integrator equation; exact output and -dt*gain entries.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_integrator_triples() {
    use crate::models::Unit;

    // Given: an integrator with dt=0.001s, gain=1.0
    let input = Variable::new("in".into(), Unit::Volt, 0);
    let output = Variable::new("out".into(), Unit::Volt, 1);

    let integrator = IntegratorBundle::new("INT1".into(), Some(input), Some(output), 1.0, 0.0);

    let delta_t = 0.001; // 1ms time step

    // When: triples are generated for transient analysis
    let triples = integrator.triples(&be(delta_t));

    // Then: output->output=1 and output->input=-dt*gain
    assert_eq!(triples.len(), 2);
    let data = triples.data();

    // output[n] - dt * gain * input[n] = output[n-1]
    // [output_idx, output_idx] = 1
    // [output_idx, input_idx] = -dt * gain
    assert_eq!(data[0], (1, 1, 1.0)); // output->output = 1
    assert_eq!(data[1], (1, 0, -0.001)); // output->input = -dt*gain
}

/// [IntegratorBundle] Verify triples with custom gain
///
/// **Given** an integrator with dt=0.001s, gain=2.0
/// **When** triples are generated for transient analysis
/// **Then** output->input = -dt*gain = -0.002
///
/// **Characterization**
/// - Catches gain not scaling the input coefficient; exact -dt*gain.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_integrator_triples_with_gain() {
    use crate::models::Unit;

    // Given: an integrator with dt=0.001s, gain=2.0
    let input = Variable::new("in".into(), Unit::Volt, 0);
    let output = Variable::new("out".into(), Unit::Volt, 1);

    let integrator = IntegratorBundle::new(
        "INT1".into(),
        Some(input),
        Some(output),
        2.0, // gain = 2
        0.0,
    );

    let delta_t = 0.001;

    // When: triples are generated for transient analysis
    let triples = integrator.triples(&be(delta_t));

    // Then: output->input = -dt*gain = -0.002
    let data = triples.data();
    assert_eq!(data[0], (1, 1, 1.0)); // output->output = 1
    assert_eq!(data[1], (1, 0, -0.002)); // output->input = -dt*gain = -0.001*2
}

/// [IntegratorBundle] Verify triples without time step (DC analysis)
///
/// **Given** an integrator with no time step (DC analysis)
/// **When** triples are generated
/// **Then** empty triples are returned (integrator needs dt)
///
/// **Characterization**
/// - Catches a stamp at DC analysis, where the integrator has no dt.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_integrator_triples_no_delta_t() {
    use crate::models::Unit;

    // Given: an integrator with no time step (DC analysis)
    let input = Variable::new("in".into(), Unit::Volt, 0);
    let output = Variable::new("out".into(), Unit::Volt, 1);

    let integrator = IntegratorBundle::new("INT1".into(), Some(input), Some(output), 1.0, 0.0);

    // When: triples are generated
    let triples = integrator.triples(&CompanionCoeffs::dc());

    // Then: empty triples are returned (integrator needs dt)
    assert_eq!(triples.len(), 0); // No delta_t means no triples
}

/// [IntegratorBundle] Verify triples when input is missing
///
/// **Given** an integrator with no input connected
/// **When** triples are generated with time step
/// **Then** empty triples are returned (no input to integrate)
///
/// **Characterization**
/// - Catches a stamp without an input terminal.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_integrator_triples_missing_input() {
    use crate::models::Unit;

    // Given: an integrator with no input connected
    let output = Variable::new("out".into(), Unit::Volt, 1);

    let integrator = IntegratorBundle::new(
        "INT1".into(),
        None, // No input
        Some(output),
        1.0,
        0.0,
    );

    let delta_t = 0.001;

    // When: triples are generated with time step
    let triples = integrator.triples(&be(delta_t));

    // Then: empty triples are returned (no input to integrate)
    assert_eq!(triples.len(), 0);
}

/// [IntegratorBundle] Verify triples when output is missing
///
/// **Given** an integrator with no output connected
/// **When** triples are generated with time step
/// **Then** empty triples are returned (no output equation)
///
/// **Characterization**
/// - Catches a stamp without an output equation.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_integrator_triples_missing_output() {
    use crate::models::Unit;

    // Given: an integrator with no output connected
    let input = Variable::new("in".into(), Unit::Volt, 0);

    let integrator = IntegratorBundle::new(
        "INT1".into(),
        Some(input),
        None, // No output
        1.0,
        0.0,
    );

    let delta_t = 0.001;

    // When: triples are generated with time step
    let triples = integrator.triples(&be(delta_t));

    // Then: empty triples are returned (no output equation)
    assert_eq!(triples.len(), 0);
}

/// [IntegratorBundle] Verify pairs (RHS) for an integrator
///
/// **Given** an integrator with previous_output=3.5 and initial condition 5.0
/// **When** pairs are generated from solution vector
/// **Then** RHS contains previous_output value
///
/// **Characterization**
/// - Catches a wrong RHS history term; exact previous_output entry.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_integrator_pairs() {
    use crate::models::Unit;

    // Given: an integrator with previous_output=3.5 and initial condition 5.0
    let input = Variable::new("in".into(), Unit::Volt, 0);
    let output = Variable::new("out".into(), Unit::Volt, 1);

    let mut integrator = IntegratorBundle::new(
        "INT1".into(),
        Some(input),
        Some(output),
        1.0,
        5.0, // initial condition = 5
    );

    // Simulate some integration by recording the previous output
    integrator.update_previous_output(&[0.0, 3.5]);

    // When: pairs are generated from the recorded history
    let pairs = integrator.pairs(&be(0.001));

    // Then: RHS contains previous_output value
    assert_eq!(pairs.len(), 1);
    let data = pairs.data();
    assert_eq!(data[0], (1, 3.5)); // RHS = previous_output
}

/// [IntegratorBundle] Verify pairs when output is missing
///
/// **Given** an integrator with no output connected
/// **When** pairs are generated from solution vector
/// **Then** empty pairs are returned (no output equation)
///
/// **Characterization**
/// - Catches a RHS entry without an output node.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_integrator_pairs_no_output() {
    use crate::models::Unit;

    // Given: an integrator with no output connected
    let input = Variable::new("in".into(), Unit::Volt, 0);

    let integrator = IntegratorBundle::new("INT1".into(), Some(input), None, 1.0, 0.0);

    // When: pairs are generated
    let pairs = integrator.pairs(&be(0.001));

    // Then: empty pairs are returned (no output equation)
    assert_eq!(pairs.len(), 0);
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

/// [IntegratorBundle] Verify AC triples for an integrator
///
/// **Given** an integrator with gain 2.0 at frequency 1kHz
/// **When** AC triples are generated
/// **Then** the entries encode H(jω) = gain/(jω) as V(out) - H·V(in) = 0
///
/// **Characterization**
/// - Catches a wrong H(jw) = gain/(jw) stamp; exact real/imag entries
///   against the analytic value.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_integrator_ac_triples() {
    use crate::models::Unit;

    // Given: an integrator with gain 2.0 at frequency 1kHz
    let input = Variable::new("in".into(), Unit::Volt, 0);
    let output = Variable::new("out".into(), Unit::Volt, 1);

    let integrator = IntegratorBundle::new("INT1".into(), Some(input), Some(output), 2.0, 0.0);

    let freq = 1000.0; // 1kHz

    // When: AC triples are generated
    let ac_triples = integrator.ac_triples(freq);

    // Then: V(out) has a unit diagonal and the input is scaled by -H = j·gain/ω
    assert_eq!(ac_triples.len(), 2);
    let data = ac_triples.data();
    assert_eq!((data[0].0, data[0].1), (1, 1)); // output diagonal
    assert_eq!((data[0].2.re, data[0].2.im), (1.0, 0.0));
    assert_eq!((data[1].0, data[1].1), (1, 0)); // output <- input
    assert_eq!(data[1].2.re, 0.0);
    let expected_im = 2.0 / (2.0 * std::f64::consts::PI * freq);
    assert!(
        (data[1].2.im - expected_im).abs() < 1e-12,
        "expected imag {expected_im}, got {}",
        data[1].2.im
    );
}

/// [IntegratorBundle] AC triples at DC are degenerate
///
/// **Given** an integrator at frequency 0
/// **When** AC triples are generated
/// **Then** no triples are returned (gain 1/(jω) is unbounded)
///
/// **Characterization**
/// - Catches a degenerate DC stamp where 1/(jw) is unbounded.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_integrator_ac_triples_dc_returns_empty() {
    // Given: an integrator at frequency 0
    let input = Variable::new("in".into(), Unit::Volt, 0);
    let output = Variable::new("out".into(), Unit::Volt, 1);
    let integrator = IntegratorBundle::new("INT1".into(), Some(input), Some(output), 2.0, 0.0);

    // When/Then: no triples are generated at DC
    assert!(integrator.ac_triples(0.0).is_empty());
}

/// [IntegratorBundle] Verify integration over multiple time steps
///
/// **Given** an integrator integrating constant input=1 with dt=0.1
/// **When** simulation runs for 10 steps
/// **Then** output follows ramp: 0.1, 0.2, 0.3, ... (∫1dt = t)
///
/// **Characterization**
/// - Catches a wrong per-step recurrence over ten steps; asserts the ramp
///   against the analytic integral.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_integrator_simulation_step() {
    use crate::models::Unit;

    // Simulate a simple integration: ∫ 1 dt = t
    // With dt=0.1, we expect: 0, 0.1, 0.2, 0.3, ...

    // Given: an integrator integrating constant input=1 with dt=0.1
    let input = Variable::new("in".into(), Unit::Volt, 0);
    let output = Variable::new("out".into(), Unit::Volt, 1);

    let mut integrator = IntegratorBundle::new("INT1".into(), Some(input), Some(output), 1.0, 0.0);

    let delta_t = 0.1;
    let mut expected_output = 0.0;

    // When: simulation runs for 10 steps
    (0..10).for_each(|step| {
        // Get triples for this time step
        let triples = integrator.triples(&be(delta_t));
        assert_eq!(triples.len(), 2);

        // Get pairs (RHS) - should be previous output
        let pairs = integrator.pairs(&be(delta_t));
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs.data()[0].1, expected_output);

        // Simulate solving: output = previous_output + dt * input
        // For constant input = 1: output[n] = output[n-1] + dt
        expected_output += delta_t;

        // Update previous output for next step
        integrator.update_previous_output(&[0.0, expected_output]);

        let expected = (step as Numeric + 1.0) * delta_t;
        let diff = integrator.previous_output() - expected;
        assert!(diff.abs() < 1e-10);
    });

    // Then: output follows ramp: 0.1, 0.2, 0.3, ... (∫1dt = t)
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

/// [IntegratorBundle] the trapezoidal input term is exact
///
/// **Given** gain=2, previous_input=3 and trapezoidal coefficients at
/// dt=0.002
/// **When** `trapezoidal_input_term` is evaluated
/// **Then** it is w*(dt/2)*gain*previous_input
///
/// **Mutation coverage**
/// - `src/models/integrator/mod.rs` - `IntegratorBundle::trapezoidal_input_term`
///   (kills the `*` and `/` arithmetic replacements)
#[test]
fn test_integrator_trapezoidal_input_term_exact() {
    let mut integrator = IntegratorBundle::new(
        "INT1".into(),
        Some(Variable::new("in".into(), Unit::Volt, 0)),
        Some(Variable::new("out".into(), Unit::Volt, 1)),
        2.0,
        0.0,
    );
    integrator.update_previous_output(&[3.0, 0.0]);
    assert_eq!(integrator.previous_input(), 3.0);

    let coeffs =
        CompanionCoeffs::for_method(&IntegrationMethodEnum::Trapezoidal, 0.002);
    let expected =
        coeffs.trapezoidal_weight() * (coeffs.dt() / 2.0) * 2.0 * 3.0;
    let got = integrator.trapezoidal_input_term(&coeffs);
    assert!((got - expected).abs() < 1e-15, "{got} vs {expected}");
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

/// [IntegratorBundle] trapezoidal triples and pairs are exact
///
/// **Given** gain=2, previous_input=3 and trapezoidal coefficients at
/// dt=0.001 (a0 = 2)
/// **When** `triples` and `pairs` are evaluated
/// **Then** the input coefficient is -dt/a0*gain and the pairs carry the
/// history plus the trapezoidal input term
///
/// **Mutation coverage**
/// - `src/models/integrator/reactive.rs` - `IntegratorBundle::triples`,
///   `IntegratorBundle::pairs`
///   (kills `dt/a0` arithmetic - a0 = 2 makes `/` distinct from `*`/`%` -
///   and the trapezoidal match guard)
#[test]
fn test_integrator_triples_and_pairs_trapezoidal() {
    let mut integrator = IntegratorBundle::new(
        "INT1".into(),
        Some(Variable::new("in".into(), Unit::Volt, 0)),
        Some(Variable::new("out".into(), Unit::Volt, 1)),
        2.0,
        0.0,
    );
    integrator.update_previous_output(&[3.0, 0.0]);
    let coeffs =
        CompanionCoeffs::for_method(&IntegrationMethodEnum::Trapezoidal, 0.001);

    let triples = integrator.triples(&coeffs);
    let expected_off = -coeffs.dt() / coeffs.a0() * 2.0;
    assert_eq!(triples.data()[1], (1, 0, expected_off));

    let pairs = integrator.pairs(&coeffs);
    let history = coeffs.bdf_history_current(integrator.output_history());
    let input_term =
        coeffs.trapezoidal_weight() * (coeffs.dt() / 2.0) * 2.0 * 3.0;
    assert_eq!(pairs.data(), [(1, history), (0, input_term)]);
}
