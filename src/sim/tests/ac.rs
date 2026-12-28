//! AC analysis tests

use super::*;
use crate::models::CapacitorBundle;
use crate::models::Elements;
use crate::sim::PreparedSimulation;
use std::collections::HashMap;
use std::sync::Arc;

/// RC Low-Pass Filter AC Analysis Test
///
/// **Given** an RC low-pass filter (R=1kΩ, C=1µF, expected fc≈159.15Hz) with AC source
/// **When** AC simulation runs from 10Hz to 1000Hz with 100 linear steps using Faer solver
/// **Then** measured cutoff frequency (where |Vout/Vin| = 0.707) is within 2% of expected 159.15Hz
///
/// **Characterization**
/// - Measures the -3 dB cutoff against the analytic 1/(2*pi*R*C) = 159.15 Hz, within 2%.
///
/// Tags: [contract,simulation,numerical]
#[test]
fn test_ac_rc_cutoff_frequency() {
    // Given: RC low-pass filter with R=1kΩ, C=1µF, AC sweep command
    let commands = vec![SimulationCommand::Ac(AcSweep::new(
        10.0,
        1000.0,
        100,
        ACMode::Lin,
    ))];
    let options = vec![];

    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let node_2 = Variable::new(Arc::from("2"), Unit::Volt, 2);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        None,
        Some(node_1.clone()),
        1.0,
        Some(1.0), // AC amplitude
    ));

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

    let sim = Simulation::new(
        commands,
        options,
        Elements::from_elements(&elements),
        variables,
        vec![],
        HashMap::new(),
    );

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: AC simulation runs
    let result = simulator.run().expect("run");

    // Extract AC results
    let ac_results = match &result.results[0] {
        Sim::Ac(results) => results,
        _ => panic!("Expected AC results"),
    };

    // Then: cutoff frequency at |Vout/Vin| = 0.707 is within 2% of 159.15Hz
    let mut prev_freq = 0.0;
    let mut prev_mag = 0.0;
    let mut found_cutoff = false;

    ac_results.iter().for_each(|(freq, values)| {
        if found_cutoff {
            return;
        }
        // Find V2 (node 2) - should be the second variable after branch
        let v2_real = values[2].1.re; // node_2 is index 2 (branch=0, node1=1, node2=2)
        let v2_imag = values[2].1.im;
        let magnitude = v2_real.hypot(v2_imag);

        // Check if we crossed the 0.707 threshold
        if prev_mag > 0.707 && magnitude < 0.707 {
            // Linear interpolation to find exact cutoff frequency
            let ratio = (0.707 - prev_mag) / (magnitude - prev_mag);
            let cutoff_freq = ratio.mul_add(freq - prev_freq, prev_freq);

            println!("Measured cutoff frequency: {:.2} Hz", cutoff_freq);
            println!("Magnitude at cutoff: {:.4}", magnitude);

            // Expected: 159.15 Hz, allow 2% tolerance (reduced from 15%)
            let expected_fc = 159.15;
            let error_percent = (cutoff_freq - expected_fc).abs() / expected_fc * 100.0;

            println!("Frequency error: {:.2}%", error_percent);

            assert!(
                error_percent < 2.0,
                "AC analysis test FAILED: Cutoff frequency error {:.2}% exceeds 2% tolerance. Expected: {:.2} Hz, Measured: {:.2} Hz",
                error_percent,
                expected_fc,
                cutoff_freq
            );

            println!("✅ AC analysis test PASSED (within 2% tolerance)");

            found_cutoff = true;
            return;
        }

        prev_freq = *freq;
        prev_mag = magnitude;
    });

    assert!(
        found_cutoff,
        "Could not find cutoff frequency in AC analysis"
    );
}
