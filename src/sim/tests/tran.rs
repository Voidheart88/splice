//! Transient analysis, timestep control and reactive element tests

use std::sync::Arc;

use super::*;
use crate::frontends::create_simulation_from_spice;
use crate::models::InductorBundle;
use crate::sim::PreparedSimulation;
use crate::sim::integration::CompanionCoeffs;
use crate::sim::options::IntegrationMethodEnum;
use crate::sim::simulation_result::SimulationResults;

/// Backward Euler companion coefficients for a timestep.
fn be(delta_t: Numeric) -> CompanionCoeffs {
    CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, delta_t)
}

/// Resolve one result point and return the value of a named node.
fn node_value(results: &SimulationResults, values: &[(usize, Numeric)], name: &str) -> Numeric {
    results
        .variables
        .resolve(values)
        .iter()
        .find(|(v, _)| v.name() == Arc::from(name))
        .map_or(0.0, |(_, val)| *val)
}

/// Transient Simulation with Constant Voltage Source Test
///
/// **Given** a circuit with a constant 10V voltage source and 10Ω resistor
/// **When** TRAN (transient) simulation runs from 1.0s to 10.0s with Nalgebra solver
/// **Then** simulation produces time-series current and voltage data
///
/// **Characterization**
/// - No assertions at all: it only proves the TRAN pipeline does not
///   panic and prints the series, which nothing checks.
///
/// Tags: [tautology,simulation,fragile]
#[test]
fn run_sim_tran() {
    // Given: circuit with 10V constant source and 10Ω resistor, TRAN command
    let commands = vec![SimulationCommand::Tran(1.0, 10.0)];
    let options = vec![];

    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        Some(node_1.clone()),
        None,
        10.0,
        None,
    ));

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        10.0,
    ));

    let elements = vec![vsource, resistor];

    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands,
        options,
        elements,
        variables,
    };

    let mut simulator: Simulator<NalgebraSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: transient simulation runs
    let result = simulator.run().expect("run");

    let result = match result.results[0].clone() {
        Sim::Tran(res) => res,
        _ => unreachable!("run_sim_tran only runs Tran commands, should not get other result type"),
    };

    // Then: time-series data is produced (printed for verification)
    result.iter().for_each(|res| {
        let time = res.0;
        let curr = res.1[0].1;
        let vol = res.1[1].1;
        println!("{time}, {curr:?}, {vol:?}")
    });
}

fn assign_measurement(var: &Variable, val: Numeric, voltage: &mut Numeric, current: &mut Numeric) {
    match var.name().as_ref() {
        "1" => *voltage = val,
        "V1#branch" => *current = val,
        _ => {}
    }
}

/// Sinusoidal Voltage Source Transient Analysis Test
///
/// **Given** a circuit with a sinusoidal voltage source (DC offset 10V, amplitude 1V, frequency 1Hz) and 10Ω resistor
/// **When** TRAN (transient) simulation runs from 0.1s to 1.0s with Nalgebra solver
/// **Then** output voltage follows sinusoidal waveform V(t) = 10 + sin(2πft) at key time points
///
/// **Characterization**
/// - Catches a wrong sine waveform (offset, amplitude, phase); exact
///   expected values at five time points with tolerance.
///
/// Tags: [contract,simulation,numerical]
#[test]
fn test_vsource_sin_tran() {
    // Given: sinusoidal source with DC offset=10V, amplitude=1V, freq=1Hz, and 10Ω resistor, TRAN command
    let commands = vec![SimulationCommand::Tran(0.1, 1.0)]; // Small time step for accuracy
    let options = vec![];

    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    // Create a sinusoidal voltage source
    // V(t) = DC_offset + amplitude * sin(2π * frequency * t + phase)
    let vsource_sin = Element::VSourceSin(
        VSourceSinBundle::builder("V1".into(), branch_1.clone())
            .nodes(None, Some(node_1.clone()))
            .dc_offset(10.0)
            .amplitude(1.0)
            .frequency(1.0)
            .phase(0.0)
            .build(),
    );

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        10.0,
    ));

    let elements = vec![vsource_sin, resistor];
    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands,
        options,
        elements,
        variables,
    };

    let mut simulator: Simulator<NalgebraSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: transient simulation runs
    let result = simulator.run().expect("run");

    let tran_results = match &result.results[0] {
        Sim::Tran(results) => results,
        _ => panic!("Expected transient results"),
    };

    // Then: voltage follows sinusoidal waveform at key points (t=0, 0.25, 0.5, 0.75, 1.0s)
    let resistance = 10.0;

    // Test at t = 0s: V = DC_offset + amplitude * sin(phase) = 10.0 + 1.0 * sin(0) = 10.0V
    // Test at t = 0.25s: V = 10.0 + 1.0 * sin(π/2) = 10.0 + 1.0 = 11.0V
    // Test at t = 0.5s: V = 10.0 + 1.0 * sin(π) = 10.0 + 0.0 = 10.0V
    // Test at t = 0.75s: V = 10.0 + 1.0 * sin(3π/2) = 10.0 - 1.0 = 9.0V
    // Test at t = 1.0s: V = 10.0 + 1.0 * sin(2π) = 10.0 + 0.0 = 10.0V

    let test_points = [
        (0.0, 10.0),
        (0.25, 11.0),
        (0.5, 10.0),
        (0.75, 9.0),
        (1.0, 10.0),
    ];

    test_points.iter().for_each(|(expected_time, expected_voltage)| {
        // Find the result closest to the expected time
        if let Some(&(time, ref values)) = tran_results
            .iter()
            .min_by_key(|(t, _)| ((*t - expected_time).abs() * 1000.0) as i32)
        {
            let mut voltage = 0.0;
            let mut current = 0.0;

            result
                .variables
                .resolve(values)
                .iter()
                .for_each(|(var, val)| assign_measurement(var, *val, &mut voltage, &mut current));

            let expected_current = -expected_voltage / resistance; // Negative because current flows into source

            // Allow 5% relative error or reasonable absolute error
            let vol_diff = (voltage - expected_voltage).abs();
            let curr_diff = (current - expected_current).abs();

            let vol_rel_error = vol_diff / expected_voltage.abs().max(1e-9);
            let curr_rel_error = curr_diff / expected_current.abs().max(1e-9);

            assert!(
                vol_diff < 0.5 || vol_rel_error < 0.05,
                "Voltage test failed at t≈{}s: V_measured={}V, V_expected={}V, diff={}V ({:.2}%)",
                time,
                voltage,
                expected_voltage,
                vol_diff,
                vol_rel_error * 100.0
            );

            assert!(
                curr_diff < 0.05 || curr_rel_error < 0.05,
                "Current test failed at t≈{}s: I_measured={}A, I_expected={}A, diff={}A ({:.2}%)",
                time,
                current,
                expected_current,
                curr_diff,
                curr_rel_error * 100.0
            );
        }
    });
}

/// RC Circuit Sinusoidal Transient Analysis Test
///
/// **Given** an RC low-pass filter (R=1kΩ, C=1µF, fc≈159Hz) with sinusoidal input (10V DC + 1V AC at 100Hz)
/// **When** TRAN (transient) simulation runs with 10µs timestep for 100ms using Nalgebra solver
/// **Then** output voltage varies with time showing RC filter behavior (not constant)
///
/// **Characterization**
/// - Catches a constant or out-of-range RC output; the computed expected
///   waveform is only printed, so the oracle is a variation/range check.
///
/// Tags: [contract,simulation,numerical]
#[test]
fn test_rc_sinusoidal_tran() {
    // Given: RC low-pass filter with R=1kΩ, C=1µF, sinusoidal input at 100Hz, TRAN command
    let commands = vec![SimulationCommand::Tran(0.00001, 0.1)]; // 10µs step, 100ms total
    let options = vec![];

    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1); // Input node
    let node_2 = Variable::new(Arc::from("2"), Unit::Volt, 2); // Output node (after RC)
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    // Sinusoidal voltage source: V(t) = 10 + 1*sin(2π*100*t)
    let vsource_sin = Element::VSourceSin(
        VSourceSinBundle::builder("V1".into(), branch_1.clone())
            .nodes(None, Some(node_1.clone()))
            .dc_offset(10.0)
            .amplitude(1.0)
            .frequency(100.0)
            .phase(0.0)
            .build(),
    );

    // R = 1kΩ
    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        Some(node_2.clone()),
        1000.0,
    ));

    // C = 1µF
    let capacitor = Element::Capacitor(CapacitorBundle::new(
        Arc::from("C1"),
        Some(node_2.clone()),
        None, // to ground
        0.000_001,
    ));

    let elements = vec![vsource_sin, resistor, capacitor];
    let variables = vec![branch_1, node_1, node_2];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands,
        options,
        elements,
        variables,
    };

    let mut simulator: Simulator<NalgebraSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: transient simulation runs
    let result = simulator.run().expect("run");

    let tran_results = match &result.results[0] {
        Sim::Tran(results) => results,
        _ => panic!("Expected transient results"),
    };

    // Then: output voltage varies with time (capacitor charging behavior verified)
    let dc_offset = 10.0;
    let amplitude = 1.0;
    let frequency = 100.0;
    let r = 1000.0;
    let c = 0.000_001;
    let rc = r * c;
    let omega = Numeric::from(2.0) * NUMERIC_PI * Numeric::from(frequency);
    let omega_rc = omega * rc;

    // Attenuation factor and phase shift
    let attenuation = Numeric::from(1.0) / omega_rc.mul_add(omega_rc, 1.0).sqrt();
    let phase_shift = -omega_rc.atan();

    println!("RC circuit test:");
    println!("  R = {}Ω, C = {}F", r, c);
    println!(
        "  Cutoff frequency: {:.2} Hz",
        Numeric::from(1.0) / (Numeric::from(2.0) * NUMERIC_PI * rc)
    );
    println!("  Test frequency: {} Hz", frequency);
    println!("  Attenuation factor: {:.4}", attenuation);
    println!("  Phase shift: {:.2}°", phase_shift.to_degrees());

    // Test at t = 0.025s (1/4 period at 100Hz)
    let test_time = 0.025; // 25ms = 1/4 of 100Hz period (10ms)
    let expected_input = (amplitude as Numeric).mul_add((omega * test_time).sin(), dc_offset);
    let expected_output =
        (amplitude * attenuation).mul_add(omega.mul_add(test_time, phase_shift).sin(), dc_offset);

    // Find the result closest to the test time
    if let Some(&(time, ref values)) = tran_results
        .iter()
        .min_by_key(|(t, _)| ((*t - test_time).abs() * 1000.0) as i32)
    {
        let mut input_voltage = 0.0;
        let mut output_voltage = 0.0;
        let mut current = 0.0;
        values.iter().for_each(|(var, val)| {
            let Some(var) = result.variables.get(*var) else {
                return;
            };
            if var.name() == Arc::from("1") {
                input_voltage = *val;
            } else if var.name() == Arc::from("2") {
                output_voltage = *val;
            } else if var.name() == Arc::from("V1#branch") {
                current = *val;
            }
        });

        println!("\nAt t ≈ {}s:", time);
        println!(
            "  Input voltage:  {:.4}V (expected: {:.4}V)",
            input_voltage, expected_input
        );
        println!(
            "  Output voltage: {:.4}V (expected: {:.4}V)",
            output_voltage, expected_output
        );
        println!("  Current:        {:.6}A", current);

        // The output voltage should vary with time, but currently stays constant
        // This indicates a problem with capacitor charging in transient analysis.

        // Check if output voltage is constant (indicating the bug)
        let first_output = result
            .variables
            .resolve(&tran_results[0].1)
            .iter()
            .find(|(var, _)| var.name() == Arc::from("2"))
            .map(|(_, val)| *val)
            .unwrap_or(0.0);
        let last_output = result
            .variables
            .resolve(&tran_results.last().expect("last element").1)
            .iter()
            .find(|(var, _)| var.name() == Arc::from("2"))
            .map(|(_, val)| *val)
            .unwrap_or(0.0);

        // Also check if the output voltage is reasonable for the expected behavior
        let expected_output_min = 9.0; // Should be at least 9V (10V - 1V amplitude)
        let expected_output_max = 11.0; // Should be at most 11V (10V + 1V amplitude)

        assert!(
            (first_output - last_output).abs() > 0.1,
            "RC transient simulation failure: Output voltage is constant throughout simulation (first: {}V, last: {}V). This indicates a problem with capacitor charging in transient analysis.",
            first_output,
            last_output
        );

        assert!(
            output_voltage >= expected_output_min && output_voltage <= expected_output_max,
            "RC transient simulation failure: Output voltage {}V is outside expected range [{:.1}V, {:.1}V] for RC low-pass filter behavior.",
            output_voltage,
            expected_output_min,
            expected_output_max
        );
    } else {
        panic!("Could not find results near test time {}s", test_time);
    }
}

/// RC Circuit Constant Voltage Transient Analysis Test
///
/// **Given** an RC circuit (R=1kΩ, C=1µF, τ=1ms) with constant 10V step input
/// **When** TRAN (transient) simulation runs with 10µs timestep for 10ms using Nalgebra solver
/// **Then** capacitor charges and final output voltage approaches 10V (within 5% tolerance)
///
/// **Characterization**
/// - Catches a capacitor that never charges; final voltage within 0.5 V
///   of 10 V after ten time constants.
///
/// Tags: [contract,simulation,numerical]
#[test]
fn test_rc_constant_tran() {
    // Given: RC circuit with R=1kΩ, C=1µF, constant 10V input, TRAN command
    let commands = vec![SimulationCommand::Tran(0.00001, 0.01)]; // 10µs step, 10ms total
    let options = vec![];

    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1); // Input node
    let node_2 = Variable::new(Arc::from("2"), Unit::Volt, 2); // Output node (after RC)
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    // Constant voltage source: 10V
    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        Some(node_1.clone()),
        None,
        10.0, // constant voltage
        None,
    ));

    // R = 1kΩ
    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        Some(node_2.clone()),
        1000.0,
    ));

    // C = 1µF
    let capacitor = Element::Capacitor(CapacitorBundle::new(
        Arc::from("C1"),
        Some(node_2.clone()),
        None, // to ground
        0.000_001,
    ));

    let elements = vec![vsource, resistor, capacitor];
    let variables = vec![branch_1, node_1, node_2];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands,
        options,
        elements,
        variables,
    };

    let mut simulator: Simulator<NalgebraSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: transient simulation runs
    let result = simulator.run().expect("run");

    let tran_results = match &result.results[0] {
        Sim::Tran(results) => results,
        _ => panic!("Expected transient results"),
    };

    // Then: capacitor charges, final voltage approaches 10V after 10 time constants
    println!("RC constant voltage test:");
    println!("  R = 1kΩ, C = 1µF, τ = 1ms");
    println!("  Input: 10V constant");

    // Check initial and final conditions
    let initial_output = result
        .variables
        .resolve(&tran_results[0].1)
        .iter()
        .find(|(var, _)| var.name() == Arc::from("2"))
        .map(|(_, val)| *val)
        .unwrap_or(0.0);
    let final_output = result
        .variables
        .resolve(&tran_results.last().expect("last element").1)
        .iter()
        .find(|(var, _)| var.name() == Arc::from("2"))
        .map(|(_, val)| *val)
        .unwrap_or(0.0);

    println!("  Initial output: {}V", initial_output);
    println!("  Final output:   {}V", final_output);

    // With RC=1ms, after 10ms (10 time constants), the capacitor should be fully charged
    // Vout should be close to 10V

    assert!(
        (final_output - 10.0).abs() < 0.5,
        "RC transient simulation failure: Capacitor not charging properly. Expected final voltage close to 10V,
        got {}V. This confirms the transient capacitor simulation issue.",
        final_output
    );
}

/// RC Circuit Step Response Transient Analysis Test
///
/// **Given** an RC circuit (R=1kΩ, C=1µF, τ=1ms) with step voltage source (0V to 10V at t=0)
/// **When** TRAN (transient) simulation runs with 100µs timestep for 10ms using Nalgebra solver
/// **Then** capacitor charges from 0V to 10V (final voltage within 5% tolerance)
///
/// **Characterization**
/// - Catches wrong charging behavior; asserts initial ~0 V and final
///   ~10 V with tolerances.
///
/// Tags: [contract,simulation,numerical]
#[test]
fn test_rc_step_response() {
    // Given: RC circuit with R=1kΩ, C=1µF, step input 0V->10V, TRAN command
    let commands = vec![SimulationCommand::Tran(0.0001, 0.01)]; // 100µs step, 10ms total
    let options = vec![];

    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1); // Input node
    let node_2 = Variable::new(Arc::from("2"), Unit::Volt, 2); // Output node (after RC)
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    // Step voltage source: 0V to 10V at t=0
    let vsource = Element::VSourceStep(
        VSourceStepBundle::builder("V1".into(), branch_1.clone())
            .nodes(None, Some(node_1.clone()))
            .initial_value(0.0)
            .final_value(10.0)
            .step_time(0.0)
            .build(),
    );

    // R = 1kΩ
    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        Some(node_2.clone()),
        1000.0,
    ));

    // C = 1µF
    let capacitor = Element::Capacitor(CapacitorBundle::new(
        Arc::from("C1"),
        Some(node_2.clone()),
        None, // to ground
        0.000_001,
    ));

    let elements = vec![vsource, resistor, capacitor];
    let variables = vec![branch_1, node_1, node_2];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands,
        options,
        elements,
        variables,
    };

    let mut simulator: Simulator<NalgebraSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: transient simulation runs
    let result = simulator.run().expect("run");

    let tran_results = match &result.results[0] {
        Sim::Tran(results) => results,
        _ => panic!("Expected transient results"),
    };

    // Then: capacitor charges from 0V to 10V over time
    println!("\nRC step response test:");
    println!("  R = 1kΩ, C = 1µF, τ = 1ms");
    println!("  Input: 0V to 10V step at t=0");

    // Check initial and final conditions
    let initial_output = result
        .variables
        .resolve(&tran_results[0].1)
        .iter()
        .find(|(var, _)| var.name() == Arc::from("2"))
        .map(|(_, val)| *val)
        .unwrap_or(0.0);
    let final_output = result
        .variables
        .resolve(&tran_results.last().expect("last element").1)
        .iter()
        .find(|(var, _)| var.name() == Arc::from("2"))
        .map(|(_, val)| *val)
        .unwrap_or(0.0);

    println!("\nSummary:");
    println!("  Initial output: {}V", initial_output);
    println!("  Final output:   {}V", final_output);

    // With RC=1ms, after 10ms (10 time constants), the capacitor should be fully charged
    // Vout should be close to 10V (within 5% tolerance)
    assert!(
        (final_output - 10.0).abs() < 0.5,
        "RC step response failure: Capacitor not charging properly. Expected final voltage close to 10V, got {}V",
        final_output
    );

    // Also check that initial voltage is close to 0V
    assert!(
        initial_output < 0.001,
        "RC step response failure: Initial voltage should be close to 0V, got {}V",
        initial_output
    );
}

/// Adaptive Timestep Detection Test
///
/// **Given** adaptive timestep constants with threshold ADAPTIVE_INITIAL_TIMESTEP
/// **When** comparing small (1e-7) and large (1e-2) timesteps against threshold
/// **Then** small timestep is detected as requiring adaptive mode, large timestep is not
///
/// **Characterization**
/// - Verifies the adaptive constants' ordering only - it exercises no
///   simulation code, so it catches a changed threshold, not behavior.
///
/// Tags: [invariant,simulation,boundary]
#[test]
fn test_adaptive_timestep_detection() {
    // Given: small and large timestep values relative to ADAPTIVE_INITIAL_TIMESTEP
    let small_timestep = 1e-7; // Smaller than ADAPTIVE_INITIAL_TIMESTEP
    let large_timestep = 1e-2; // Larger than ADAPTIVE_INITIAL_TIMESTEP

    // When: comparing against threshold
    // Then: small timestep triggers adaptive mode, large does not
    assert!(small_timestep <= ADAPTIVE_INITIAL_TIMESTEP);
    assert!(large_timestep > ADAPTIVE_INITIAL_TIMESTEP);
}

// Adaptive timestep constants are documented here:
// - ADAPTIVE_MIN_TIMESTEP > 0.0
// - ADAPTIVE_MAX_TIMESTEP > ADAPTIVE_MIN_TIMESTEP
// - ADAPTIVE_INITIAL_TIMESTEP is between MIN and MAX
// - ADAPTIVE_TOLERANCE is between 0.0 and 1.0
// - ADAPTIVE_SAFETY_FACTOR is between 0.0 and 1.0
// - ADAPTIVE_MAX_GROWTH_FACTOR > 1.0
// - ADAPTIVE_MIN_GROWTH_FACTOR is between 0.0 and 1.0

/// RC Circuit BDF Integration Transient Analysis Test
///
/// **Given** an RC circuit (R=1kΩ, C=1µF, τ=1ms) with step input and BDF2 integration method
/// **When** TRAN (transient) simulation runs with 100µs timestep for 5ms using Nalgebra solver
/// **Then** capacitor charges properly: initial voltage near 0V, final voltage >9.5V after 5 time constants
///
/// **Characterization**
///   - Catches a broken BDF2 companion in transient; bounded initial and
///     final voltages.
///
/// Tags: [contract,simulation,numerical]
#[test]
fn test_rc_bdf_transient() {
    // Given: RC circuit with R=1kΩ, C=1µF, step input, BDF2 integration, TRAN command
    let commands = vec![SimulationCommand::Tran(0.0001, 0.005)]; // 100µs step, 5ms total
    let options = vec![SimulationOption::IntegrationMethod(
        IntegrationMethodEnum::GearBdf { order: 2 },
    )];

    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let node_2 = Variable::new(Arc::from("2"), Unit::Volt, 2);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSourceStep(
        VSourceStepBundle::builder("V1".into(), branch_1.clone())
            .nodes(None, Some(node_1.clone()))
            .initial_value(0.0)
            .final_value(10.0)
            .step_time(0.0)
            .build(),
    );

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        Some(node_2.clone()),
        1000.0,
    ));

    let capacitor = Element::Capacitor(CapacitorBundle::new(
        Arc::from("C1"),
        Some(node_2.clone()),
        None,
        0.000_001,
    ));

    let elements = vec![vsource, resistor, capacitor];
    let variables = vec![branch_1, node_1, node_2];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands,
        options,
        elements,
        variables,
    };

    let mut simulator: Simulator<NalgebraSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: transient simulation runs with BDF2
    let result = simulator.run().expect("run");

    let tran_results = match &result.results[0] {
        Sim::Tran(results) => results,
        _ => panic!("Expected transient results"),
    };

    // Then: BDF produces valid results, capacitor charges from near 0V to >9.5V
    let initial_output = result
        .variables
        .resolve(&tran_results[0].1)
        .iter()
        .find(|(var, _)| var.name() == Arc::from("2"))
        .map(|(_, val)| *val)
        .unwrap_or(0.0);

    let final_output = result
        .variables
        .resolve(&tran_results.last().expect("last element").1)
        .iter()
        .find(|(var, _)| var.name() == Arc::from("2"))
        .map(|(_, val)| *val)
        .unwrap_or(0.0);

    println!("BDF2 RC transient test:");
    println!("  R = 1kΩ, C = 1µF, τ = 1ms");
    println!("  Initial output: {}V", initial_output);
    println!("  Final output:   {}V", final_output);

    // After 5 time constants, capacitor should be >99% charged
    assert!(
        initial_output < 1.0,
        "Initial voltage should be near 0V, got {}V",
        initial_output
    );
    assert!(
        final_output > 9.5,
        "Final voltage should be >9.5V after 5τ, got {}V",
        final_output
    );
}

/// Inductor Current and Voltage Calculation Test
///
/// **Given** an RL circuit with known current and voltage
/// **When** OP simulation runs
/// **Then** inductor current and voltage are calculated correctly
///
/// **Characterization**
/// - Weak oracle: only asserts the node voltage is finite, which any
///   non-panicking solve satisfies.
///
/// Tags: [invariant,simulation,fragile]
#[test]
fn test_inductor_current_voltage_calculation() {
    // Given: RL circuit (inductor acts as short circuit at DC)
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        Some(node_1.clone()),
        None,
        10.0,
        None,
    ));

    // Inductor (short circuit at DC)
    let inductor = Element::Inductor(InductorBundle::new(
        Arc::from("L1"),
        Some(node_1.clone()),
        None,
        0.001, // 1mH
    ));

    let elements = vec![vsource, inductor];
    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![],
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: OP simulation runs
    let result = simulator.run().expect("run");

    // Then: simulation completes and produces valid results
    match &result.results[0] {
        Sim::Op(items) => {
            // Verify simulation produced results for node 1
            let v1 = result
                .variables
                .resolve(items)
                .iter()
                .find(|(v, _)| v.name() == Arc::from("1"))
                .map(|(_, val)| *val)
                .unwrap_or(0.0);

            // Node voltage should be finite
            assert!(
                v1.is_finite(),
                "Node 1 voltage should be finite, got {}",
                v1
            );
        }
        _ => panic!("Expected OP result"),
    }
}

/// Coupled Inductors Update Test
///
/// **Given** a circuit with coupled inductors (transformer)
/// **When** OP simulation runs
/// **Then** coupled inductor behavior is correctly modeled
///
/// **Characterization**
/// - Catches a wrong coupled-inductor DC stamp; secondary voltage ~0 V.
///
/// Tags: [contract,simulation,numerical]
#[test]
fn test_coupled_inductors_update() {
    // Given: transformer with series resistance and load resistor
    // (ideal inductors directly across an ideal source are singular at DC)
    let netlist = r#"
V1 in 0 10
Rs in p 1
L1 p 0 1m
L2 s 0 1m
K1 L1 L2 0.99
Rload s 0 100
.op
"#;
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("conversion");

    // When: OP simulation runs
    let result = simulator.run().expect("run");

    // Then: simulation completes and the shorted secondary is at 0V (DC)
    match &result.results[0] {
        Sim::Op(items) => {
            let secondary = result
                .variables
                .resolve(items)
                .into_iter()
                .find(|(var, _)| var.name().as_ref() == "s")
                .map(|(_, value)| value);
            assert!(
                secondary.is_none_or(|v| v.abs() < 1e-6),
                "secondary voltage should be ~0V at DC, got {secondary:?}"
            );
        }
        _ => panic!("Expected OP result"),
    }
}

/// Capacitor Voltage Update Test
///
/// **Given** an RC circuit in transient simulation
/// **When** transient simulation runs with capacitor
/// **Then** capacitor voltages are updated correctly over time
///
/// **Characterization**
/// - Catches a capacitor not charging; asserts monotone increase and >9 V.
///
/// Tags: [contract,simulation,numerical]
#[test]
fn test_capacitor_voltage_update() {
    // Given: RC circuit with step input
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let node_2 = Variable::new(Arc::from("2"), Unit::Volt, 2);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSourceStep(
        VSourceStepBundle::builder("V1".into(), branch_1.clone())
            .nodes(None, Some(node_1.clone()))
            .initial_value(0.0)
            .final_value(10.0)
            .step_time(0.0)
            .build(),
    );

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        Some(node_2.clone()),
        1000.0,
    ));

    let capacitor = Element::Capacitor(CapacitorBundle::new(
        Arc::from("C1"),
        Some(node_2.clone()),
        None,
        0.000_001,
    ));

    let elements = vec![vsource, resistor, capacitor];
    let variables = vec![branch_1, node_1, node_2];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Tran(0.0001, 0.005)],
        options: vec![],
        elements,
        variables,
    };

    let mut simulator: Simulator<NalgebraSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: transient simulation runs
    let result = simulator.run().expect("run");

    // Then: capacitor voltage changes over time
    match &result.results[0] {
        Sim::Tran(items) => {
            let get_v2 =
                |time_idx: usize| -> Numeric { node_value(&result, &items[time_idx].1, "2") };

            let initial_v = get_v2(0);
            let final_v = get_v2(items.len() - 1);

            // Capacitor should charge from initial to final voltage
            assert!(
                final_v > initial_v,
                "Capacitor voltage should increase: initial={}, final={}",
                initial_v,
                final_v
            );
            assert!(
                final_v > 9.0,
                "Final capacitor voltage {} should be >9V",
                final_v
            );
        }
        _ => panic!("Expected Tran result"),
    }
}

/// Timestep Adjustment Test
///
/// **Given** a transient simulation with adaptive timestep
/// **When** simulation runs with circuit requiring timestep adjustment
/// **Then** timestep is adjusted appropriately and simulation completes
///
/// **Characterization**
/// - Weak oracle: is_ok plus multiple time points; no timestep values
///   are asserted.
///
/// Tags: [invariant,simulation,fragile]
#[test]
fn test_timestep_adjustment() {
    // Given: RC circuit for transient simulation
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let node_2 = Variable::new(Arc::from("2"), Unit::Volt, 2);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSourceStep(
        VSourceStepBundle::builder("V1".into(), branch_1.clone())
            .nodes(None, Some(node_1.clone()))
            .initial_value(0.0)
            .final_value(10.0)
            .step_time(0.0)
            .build(),
    );

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        Some(node_2.clone()),
        1000.0,
    ));

    let capacitor = Element::Capacitor(CapacitorBundle::new(
        Arc::from("C1"),
        Some(node_2.clone()),
        None,
        0.000_001,
    ));

    let elements = vec![vsource, resistor, capacitor];
    let variables = vec![branch_1, node_1, node_2];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Tran(0.00001, 0.005)], // Small timestep
        options: vec![],
        elements,
        variables,
    };

    let mut simulator: Simulator<NalgebraSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: transient simulation runs
    let result = simulator.run();

    // Then: simulation completes with timestep adjustment
    assert!(
        result.is_ok(),
        "Timestep adjustment test failed: simulation should complete"
    );

    let result = result.expect("tran run");
    match &result.results[0] {
        Sim::Tran(items) => {
            // Should have multiple time points
            assert!(
                items.len() > 1,
                "Transient should produce multiple time points, got {}",
                items.len()
            );
        }
        _ => panic!("Expected Tran result"),
    }
}

// ============================================================================
// MUTATION COVERAGE TESTS - Targeting missed mutants in src/sim/mod.rs
// ============================================================================

/// Adjust Timestep - Increases on Fast Convergence Test
///
/// **Given** a transient simulation where solution changes slowly (fast convergence)
/// **When** `adjust_timestep()` is called with small error estimate
/// **Then** it returns a larger timestep (up to ADAPTIVE_MAX_GROWTH_FACTOR × current)
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::adjust_timestep`
///   (kills error_ratio calculation and growth factor limit; verifies timestep increase)
///
/// **Characterization**
/// - Catches a missing growth or a wrong cap; asserts increase and the
///   ADAPTIVE_MAX_GROWTH_FACTOR bound.
///
/// Tags: [contract,simulation,boundary]
#[test]
fn test_adjust_timestep_increases_on_fast_convergence() {
    // Given: simulator with two similar solution vectors (small change = fast convergence)
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        Some(node_1.clone()),
        None,
        10.0,
        None,
    ));

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        1000.0,
    ));

    let elements = vec![vsource, resistor];
    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![],
        elements,
        variables,
    };

    let simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // Two nearly identical solution vectors (small change)
    let x_prev = vec![10.0, 10.001]; // Very small change
    let x_current = vec![10.0, 10.001];
    let current_timestep = 1e-6;

    // When: adjust_timestep is called with small error
    let new_timestep = simulator.adjust_timestep(&x_prev, &x_current, current_timestep);

    // Then: timestep should increase (error is small, so error_ratio > 1)
    // Maximum growth is ADAPTIVE_MAX_GROWTH_FACTOR = 2.0
    assert!(
        new_timestep > current_timestep,
        "Timestep should increase on fast convergence: {} -> {}",
        current_timestep,
        new_timestep
    );
    assert!(
        new_timestep <= current_timestep * ADAPTIVE_MAX_GROWTH_FACTOR,
        "Timestep growth should be limited to {}x: {} -> {}",
        ADAPTIVE_MAX_GROWTH_FACTOR,
        current_timestep,
        new_timestep
    );
}

/// Adjust Timestep - Decreases on Slow Convergence Test
///
/// **Given** a transient simulation where solution changes rapidly (slow convergence)
/// **When** `adjust_timestep()` is called with large error estimate
/// **Then** it returns a smaller timestep (down to ADAPTIVE_MIN_GROWTH_FACTOR × current)
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::adjust_timestep`
///   (kills error_ratio calculation and min growth factor limit; verifies timestep decrease)
///
/// **Characterization**
/// - Catches a missing shrink; asserts decrease and the minimum bound.
///
/// Tags: [contract,simulation,boundary]
#[test]
fn test_adjust_timestep_decreases_on_slow_convergence() {
    // Given: simulator with two very different solution vectors (large change = slow convergence)
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        Some(node_1.clone()),
        None,
        10.0,
        None,
    ));

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        1000.0,
    ));

    let elements = vec![vsource, resistor];
    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![],
        elements,
        variables,
    };

    let simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // Two very different solution vectors (large change)
    let x_prev = vec![0.0, 0.0];
    let x_current = vec![10.0, 10.0]; // Large change
    let current_timestep = 1e-3;

    // When: adjust_timestep is called with large error
    let new_timestep = simulator.adjust_timestep(&x_prev, &x_current, current_timestep);

    // Then: timestep should decrease (error is large, so error_ratio < 1)
    // Minimum is ADAPTIVE_MIN_TIMESTEP = 1e-9
    assert!(
        new_timestep < current_timestep,
        "Timestep should decrease on slow convergence: {} -> {}",
        current_timestep,
        new_timestep
    );
    assert!(
        new_timestep >= ADAPTIVE_MIN_TIMESTEP,
        "Timestep should not go below minimum {}: got {}",
        ADAPTIVE_MIN_TIMESTEP,
        new_timestep
    );
}

/// Adjust Timestep - Clamped to Minimum Test
///
/// **Given** a transient simulation with extremely large error estimate
/// **When** `adjust_timestep()` is called
/// **Then** it returns ADAPTIVE_MIN_TIMESTEP (clamped, not below)
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::adjust_timestep`
///   (kills timestep clamping logic; verifies minimum bound)
///
/// **Characterization**
/// - Catches a missing lower clamp; exact equality with the minimum.
///
/// Tags: [contract,simulation,boundary]
#[test]
fn test_adjust_timestep_clamped_to_minimum() {
    // Given: simulator with extreme solution change
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        Some(node_1.clone()),
        None,
        10.0,
        None,
    ));

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        1000.0,
    ));

    let elements = vec![vsource, resistor];
    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![],
        elements,
        variables,
    };

    let simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // Extreme change
    let x_prev = vec![0.0, 0.0];
    let x_current = vec![1000.0, 1000.0];
    let current_timestep = ADAPTIVE_MIN_TIMESTEP; // Already at minimum

    // When: adjust_timestep is called
    let new_timestep = simulator.adjust_timestep(&x_prev, &x_current, current_timestep);

    // Then: timestep should be clamped to minimum
    assert_eq!(
        new_timestep, ADAPTIVE_MIN_TIMESTEP,
        "Timestep should be clamped to minimum {}",
        ADAPTIVE_MIN_TIMESTEP
    );
}

/// Adjust Timestep - Clamped to Maximum Test
///
/// **Given** a transient simulation with extremely small error estimate
/// **When** `adjust_timestep()` is called
/// **Then** it returns ADAPTIVE_MAX_TIMESTEP (clamped, not above)
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::adjust_timestep`
///   (kills timestep clamping logic; verifies maximum bound)
///
/// **Characterization**
/// - Catches a missing upper clamp; exact equality with the maximum.
///
/// Tags: [contract,simulation,boundary]
#[test]
fn test_adjust_timestep_clamped_to_maximum() {
    // Given: simulator with nearly identical solutions
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        Some(node_1.clone()),
        None,
        10.0,
        None,
    ));

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        1000.0,
    ));

    let elements = vec![vsource, resistor];
    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![],
        elements,
        variables,
    };

    let simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // Nearly identical solutions
    let x_prev = vec![10.0, 10.0];
    let x_current = vec![10.0, 10.0];
    let current_timestep = ADAPTIVE_MAX_TIMESTEP; // Already at maximum

    // When: adjust_timestep is called
    let new_timestep = simulator.adjust_timestep(&x_prev, &x_current, current_timestep);

    // Then: timestep should be clamped to maximum
    assert_eq!(
        new_timestep, ADAPTIVE_MAX_TIMESTEP,
        "Timestep should be clamped to maximum {}",
        ADAPTIVE_MAX_TIMESTEP
    );
}

// ============================================================================
// FAST MUTATION COVERAGE TESTS - Targeting timeout/slow mutants in sim/mod.rs
// ============================================================================

/// Inductor Current - Correct Formula Test
///
/// **Given** an inductor with known previous current and voltage
/// **When** `inductor_current()` is called
/// **Then** it applies Backward Euler: I_k = I_{k-1} + (dt/L) * V_k
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::inductor_current`
///   (kills arithmetic mutations in Backward Euler formula; verifies correct calculation)
///
/// **Characterization**
/// - Catches a wrong Backward-Euler inductor update; the expected value
///   is recomputed from the formula independently.
///
/// Tags: [contract,simulation,numerical]
#[test]
fn test_inductor_current_formula() {
    // Given: inductor with known parameters
    let node_0 = Variable::new(Arc::from("0"), Unit::Volt, 0);
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);

    let mut ind = InductorBundle::new(
        Arc::from("L1"),
        Some(node_0),
        Some(node_1),
        0.001, // L = 1mH
    );
    ind.update_previous_current(0.5); // I_{k-1} = 0.5A

    let x_vec = vec![0.0, 2.0]; // V_node0=0, V_node1=2, so V_L = -2V
    let delta_t = 1e-6; // dt = 1µs

    // When: inductor_current is called
    let current = Simulator::<FaerSolver>::inductor_current(&ind, &x_vec, &be(delta_t));

    // Then: I_k = 0.5 + (1e-6 / 0.001) * (-2) = 0.5 - 0.002 = 0.498
    let expected: Numeric = (delta_t / 0.001).mul_add(0.0 - 2.0, 0.5);
    assert!(
        (current - expected).abs() < 1e-10,
        "Inductor current should be {}, got {}",
        expected,
        current
    );
}

/// Update Capacitor Voltages - Stores Voltage Test
///
/// **Given** a capacitor in a circuit with known node voltages
/// **When** `update_capacitor_voltages()` is called after solve
/// **Then** capacitor's previous_voltage is updated correctly
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::update_capacitor_voltages`
///   (kills function replacement, voltage calculation; verifies capacitor state update)
///
/// **Characterization**
/// - Catches a capacitor state that is not stored after solve; ~5 V
///   within 0.1 V.
///
/// Tags: [contract,simulation,numerical]
#[test]
fn test_update_capacitor_voltages_stores() {
    // Given: capacitor circuit
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        Some(node_1.clone()),
        None,
        5.0,
        None,
    ));

    let capacitor = Element::Capacitor(CapacitorBundle::new(
        Arc::from("C1"),
        Some(node_1.clone()),
        None,
        1e-6,
    ));

    let elements = vec![vsource, capacitor];
    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![],
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // Solve to get node voltages
    let system = simulator.assemble_constant();
    let solution: Vec<Numeric> = simulator.solver.solve(&system).expect("solve").to_vec();

    // When: update_capacitor_voltages is called
    simulator.update_capacitor_voltages(&solution, &CompanionCoeffs::dc());

    // Then: capacitor's previous_voltage should be updated
    // Capacitor is connected between node_1 (5V) and ground (0V), so ~5V
    simulator
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Capacitor(cap) => Some(cap),
            _ => None,
        })
        .for_each(|cap| {
            assert!(
                (cap.previous_voltage() - 5.0).abs() < 0.1,
                "Capacitor voltage should be ~5V, got {}",
                cap.previous_voltage()
            );
        });
}

/// Update Inductor Currents - Stores Current Test
///
/// **Given** an inductor in a circuit with known solution
/// **When** `update_inductor_currents()` is called after solve
/// **Then** inductor's previous_current is updated correctly
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::update_inductor_currents`
///   (kills function replacement, current calculation; verifies inductor state update)
///
/// **Characterization**
/// - Catches an inductor current that is not stored; only finite and
///   non-zero are asserted.
///
/// Tags: [contract,simulation,numerical]
#[test]
fn test_update_inductor_currents_stores() {
    // Given: inductor circuit (DC, inductor is short)
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        Some(node_1.clone()),
        None,
        10.0,
        None,
    ));

    let inductor = Element::Inductor(InductorBundle::new(
        Arc::from("L1"),
        Some(node_1.clone()),
        None,
        0.001,
    ));

    let elements = vec![vsource, inductor];
    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![],
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // Solve to get currents
    let system = simulator.assemble_constant();
    let solution: Vec<Numeric> = simulator.solver.solve(&system).expect("solve").to_vec();

    // When: update_inductor_currents is called
    let delta_t = 1e-6;
    simulator.update_inductor_currents(&solution, &be(delta_t));

    // Then: inductor's previous_current should be updated
    // At DC, inductor is short, so current flows and should be non-zero
    simulator
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Inductor(ind) => Some(ind),
            _ => None,
        })
        .for_each(|ind| {
            assert!(
                ind.previous_current().is_finite(),
                "Inductor current should be finite, got {}",
                ind.previous_current()
            );
            assert!(
                ind.previous_current().abs() > 0.001,
                "Inductor current should be non-zero, got {}",
                ind.previous_current()
            );
        });
}

/// TOX Capacitance Transient Test
///
/// **Given** a MOSFET in cutoff with TOX=100 nm driven through RG=1 MΩ
/// **When** a 0->1 V step runs with fixed 2 us steps (Backward Euler)
/// **Then** the measured RC time constant matches `RG * Cox * W * L`
///
/// The gate capacitance is the only capacitance on the gate node, so each
/// step follows the exact Backward-Euler recurrence
/// `1 - v[n+1] = (1 - v[n]) / (1 + h/tau)`.
///
/// **Characterization**
/// - Catches a wrong Cox scaling; the oracle is the exact
///   Backward-Euler recurrence of tau = RG*Cox*W*L.
///
/// Tags: [contract,simulation,numerical]
#[test]
fn test_tox_gate_capacitance_sets_the_transient_time_constant() {
    use crate::models::Mos0Bundle;
    use crate::models::mosfet::Mos0Options;

    // Given: a gate-oxide MOSFET in cutoff, driven through RG
    let commands = vec![SimulationCommand::Tran(2e-6, 20e-6)];
    let options = vec![];
    let node_in = Variable::new(Arc::from("in"), Unit::Volt, 0);
    let node_g = Variable::new(Arc::from("g"), Unit::Volt, 1);
    let node_d = Variable::new(Arc::from("d"), Unit::Volt, 2);
    let branch = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 3);

    let vsource = Element::VSourceStep(
        VSourceStepBundle::builder(Arc::from("V1"), branch.clone())
            .nodes(Some(node_in.clone()), None)
            .initial_value(0.0)
            .final_value(1.0)
            .step_time(0.0)
            .build(),
    );
    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("RG"),
        Some(node_in.clone()),
        Some(node_g.clone()),
        1e6,
    ));
    let mos = Element::Mos0(Mos0Bundle::new(
        Arc::from("M1"),
        Some(node_g.clone()),
        Some(node_d.clone()),
        None,
        None,
        Some(Mos0Options {
            tox: Some(1e-7),
            width: 100e-6,
            length: 100e-6,
            vt0: 5.0,
            kp: 1e-3,
            ..Mos0Options::default()
        }),
    ));

    let sim = Simulation {
        subcircuits: vec![],
        commands,
        options,
        elements: vec![vsource, resistor, mos],
        variables: vec![node_in, node_g, node_d, branch],
        models: HashMap::new(),
    };
    let mut simulator: Simulator<NalgebraSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: the transient runs
    let result = simulator.run().expect("run");
    let Sim::Tran(points) = &result.results[0] else {
        panic!("Expected transient results");
    };

    // Then: consecutive samples follow the Backward-Euler recurrence of
    // tau = RG * Cox * W * L (the input is 1 V after the first step)
    let tau = 1e6 * (crate::spot::EPS_OX / 1e-7 * 100e-6 * 100e-6);
    let gate = |values: &[(usize, Numeric)]| -> Numeric {
        result
            .variables
            .resolve(values)
            .iter()
            .find(|(var, _)| var.name() == Arc::from("g"))
            .map(|(_, val)| *val)
            .unwrap_or_default()
    };
    let measured: Vec<Numeric> = points
        .windows(2)
        .filter_map(|pair| {
            let h = pair[1].0 - pair[0].0;
            let remaining = 1.0 - gate(&pair[0].1);
            let q = (1.0 - gate(&pair[1].1)) / remaining;
            // Only where the signal is well above the Newton tolerance
            // (abstol = 1e-6 V on the step): late windows are dominated by it.
            (h > 0.0 && q > 0.0 && q < 1.0 && remaining > 0.1).then(|| h * q / (1.0 - q))
        })
        .collect();
    assert!(!measured.is_empty(), "no measurable points");
    let mean = measured.iter().sum::<Numeric>() / measured.len() as Numeric;
    assert!(
        (mean - tau).abs() < 0.02 * tau,
        "measured tau {mean} vs analytic {tau}"
    );
}
