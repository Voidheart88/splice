use super::*;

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

    let sim = Simulation::new(
        // Small timestep
        vec![SimulationCommand::Tran(0.00001, 0.005, false)],
        vec![],
        Elements::from_elements(&elements),
        variables,
        vec![],
        HashMap::new(),
    );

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

    let sim = Simulation::new(
        vec![SimulationCommand::Op],
        vec![],
        Elements::from_elements(&elements),
        variables,
        vec![],
        HashMap::new(),
    );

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

    let sim = Simulation::new(
        vec![SimulationCommand::Op],
        vec![],
        Elements::from_elements(&elements),
        variables,
        vec![],
        HashMap::new(),
    );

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

    let sim = Simulation::new(
        vec![SimulationCommand::Op],
        vec![],
        Elements::from_elements(&elements),
        variables,
        vec![],
        HashMap::new(),
    );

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

    let sim = Simulation::new(
        vec![SimulationCommand::Op],
        vec![],
        Elements::from_elements(&elements),
        variables,
        vec![],
        HashMap::new(),
    );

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
/// **Given** backward-Euler companion coefficients
/// **When** the companion inductor-current formula is evaluated
/// (I_k = I_{k-1} + (dt/L) * V_k)
/// **Then** it applies Backward Euler
///
/// **Mutation coverage**
/// - `src/sim/integration/companion.rs` — `CompanionCoeffs::inductor_current`
///   (kills arithmetic mutations in the Backward Euler formula; verifies correct calculation)
///
/// **Characterization**
/// - Catches a wrong Backward-Euler inductor update; the expected value
///   is recomputed from the formula independently.
///
/// Tags: [contract,simulation,numerical]
#[test]
fn test_inductor_current_formula() {
    // Given: L = 1mH, V_L = -2V, I_{k-1} = 0.5A (the history entry), dt = 1µs
    let delta_t = 1e-6;

    // When: the companion formula is evaluated
    let current = be(delta_t).inductor_current(0.001, -2.0, &[0.5], 0.0);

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

    let sim = Simulation::new(
        vec![SimulationCommand::Op],
        vec![],
        Elements::from_elements(&elements),
        variables,
        vec![],
        HashMap::new(),
    );

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // Solve to get node voltages
    let system = simulator.assemble_constant();
    let solution: Vec<Numeric> = simulator.solver.solve(&system).expect("solve").to_vec();

    // When: update_capacitor_voltages is called
    simulator.update_capacitor_voltages(&solution, &CompanionCoeffs::dc());

    // Then: the store's capacitor state is updated - `history[0]` is the
    // most recent solved voltage
    // Capacitor is connected between node_1 (5V) and ground (0V), so ~5V
    simulator
        .store
        .capacitors
        .voltage_histories
        .iter()
        .for_each(|history| {
            let voltage = history[0];
            assert!(
                (voltage - 5.0).abs() < 0.1,
                "Capacitor voltage should be ~5V, got {}",
                voltage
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

    let sim = Simulation::new(
        vec![SimulationCommand::Op],
        vec![],
        Elements::from_elements(&elements),
        variables,
        vec![],
        HashMap::new(),
    );

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // Solve to get currents
    let system = simulator.assemble_constant();
    let solution: Vec<Numeric> = simulator.solver.solve(&system).expect("solve").to_vec();

    // When: update_inductor_currents is called
    let delta_t = 1e-6;
    simulator.update_inductor_currents(&solution, &be(delta_t));

    // Then: the store's inductor state is updated - `history[0]` is the
    // most recent solved current
    // At DC, inductor is short, so current flows and should be non-zero
    simulator
        .store
        .inductors
        .current_histories
        .iter()
        .for_each(|history| {
            let current = history[0];
            assert!(
                current.is_finite(),
                "Inductor current should be finite, got {}",
                current
            );
            assert!(
                current.abs() > 0.001,
                "Inductor current should be non-zero, got {}",
                current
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
    let commands = vec![SimulationCommand::Tran(2e-6, 20e-6, false)];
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

    let sim = Simulation::new(
        commands,
        options,
        Elements::from_elements(&[vsource, resistor, mos]),
        vec![node_in, node_g, node_d, branch],
        vec![],
        HashMap::new(),
    );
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
