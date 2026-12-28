//! DC sweep tests

use crate::models::Elements;
use std::sync::Arc;

use super::*;
use crate::sim::PreparedSimulation;

/// DC Sweep Linearity Test for Resistor
///
/// **Given** a simple resistor circuit (R=1kΩ) with DC voltage source swept from 0V to 10V in 1V steps
/// **When** DC simulation runs with Faer solver
/// **Then** current follows linear I-V relationship I = V/R within 1% tolerance
///
/// **Characterization**
/// - Catches a broken DC sweep or stamp scaling; the oracle is Ohm's law
///   (I = V/R) computed independently, with 1% relative tolerance.
///
/// Tags: [contract,simulation,numerical]
#[test]
fn test_dc_linear_resistor() {
    // Given: resistor circuit with R=1kΩ, DC sweep command from 0V to 10V
    let commands = vec![SimulationCommand::Dc(Arc::from("V1"), 0.0, 10.0, 1.0, None)];
    let options = vec![];

    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        None,
        Some(node_1.clone()),
        0.0, // DC value (will be swept)
        None,
    ));

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,   // Connect to ground
        1000.0, // 1kΩ
    ));

    let elements = vec![vsource, resistor];
    let variables = vec![branch_1, node_1];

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

    // When: DC simulation runs
    let result = simulator.run().expect("run");

    let dc_results = match &result.results[0] {
        Sim::Dc(results) => &results.steps,
        _ => panic!("Expected DC results"),
    };

    // Then: I = V/R verified for all sweep points
    dc_results.iter().for_each(|step_data| {
        let step_data = result.variables.resolve(step_data);
        // Find voltage and current values
        let mut voltage = 0.0;
        let mut current = 0.0;
        let mut found_voltage = false;
        let mut found_current = false;

        step_data.iter().for_each(|(var, val)| {
            if var.name() == Arc::from("V1#branch") {
                current = *val; // Current through voltage source
                found_current = true;
            } else if var.name() == Arc::from("1") {
                voltage = *val; // Voltage at node 1
                found_voltage = true;
            }
        });

        if !found_voltage || !found_current {
            panic!("Could not find voltage or current in DC results");
        }

        let expected_current = voltage / 1000.0;

        // Allow 1% relative error or 1µA absolute error
        // Note: Current is negative because it flows into the voltage source
        let abs_diff = (current.abs() - expected_current.abs()).abs();
        let rel_diff = abs_diff / expected_current.abs().max(1e-9);

        assert!(
            abs_diff < 1e-6 || rel_diff < 0.01,
            "DC linearity test failed at V={}V: I_measured={}A, I_expected={}A, diff={}A ({:.2}%)",
            voltage,
            current,
            expected_current,
            abs_diff,
            rel_diff * 100.0
        );
    });

    println!("✅ DC linearity test PASSED - linear I-V relationship verified");
}

/// DC Sweep Voltage Divider Test
///
/// **Given** a resistor voltage divider (R1=R2=1kΩ) with DC voltage source swept from 0V to 5V in 0.5V steps
/// **When** DC simulation runs with Faer solver
/// **Then** output voltage follows voltage division formula Vout = Vin * R2/(R1+R2) = Vin * 0.5 within 1% tolerance
///
/// **Characterization**
/// - Catches a wrong DC sweep or resistor stamp asymmetry; the oracle is
///   the voltage-divider formula V2 = V1/2, independent of internals.
///
/// Tags: [contract,simulation,numerical]
#[test]
fn test_dc_resistor_divider() {
    // Given: voltage divider with R1=R2=1kΩ, DC sweep command from 0V to 5V
    let commands = vec![SimulationCommand::Dc(Arc::from("V1"), 0.0, 5.0, 0.5, None)];
    let options = vec![];

    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let node_2 = Variable::new(Arc::from("2"), Unit::Volt, 2);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        None,
        Some(node_1.clone()),
        0.0,
        None,
    ));

    // R1 = 1kΩ, R2 = 1kΩ -> voltage divider with ratio 0.5
    let r1 = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        Some(node_2.clone()),
        1000.0,
    ));

    let r2 = Element::Resistor(ResistorBundle::new(
        Arc::from("R2"),
        Some(node_2.clone()),
        None,
        1000.0,
    ));

    let elements = vec![vsource, r1, r2];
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

    // When: DC simulation runs
    let result = simulator.run().expect("run");

    let dc_results = match &result.results[0] {
        Sim::Dc(results) => &results.steps,
        _ => panic!("Expected DC results"),
    };

    // Then: V2 = V1 * 0.5 verified for all sweep points
    dc_results.iter().for_each(|step_data| {
        let step_data = result.variables.resolve(step_data);
        let mut v1 = 0.0;
        let mut v2 = 0.0;

        step_data.iter().for_each(|(var, val)| {
            if var.name() == Arc::from("1") {
                v1 = *val;
            } else if var.name() == Arc::from("2") {
                v2 = *val;
            }
        });

        let expected_v2 = v1 * 0.5;
        let abs_diff = (v2 - expected_v2).abs();
        let rel_diff = abs_diff / expected_v2.abs().max(1e-9);

        assert!(
            abs_diff < 1e-6 || rel_diff < 0.01,
            "Voltage divider test failed at V1={}V: V2_measured={}V, V2_expected={}V, diff={}V ({:.2}%)",
            v1,
            v2,
            expected_v2,
            abs_diff,
            rel_diff * 100.0
        );
    });
}
