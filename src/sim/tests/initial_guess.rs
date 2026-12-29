//! Initial guess generation tests

use std::sync::Arc;

use super::*;
use crate::models::Bjt0Bundle;
use crate::models::DiodeBundle;
use crate::models::Elements;
use crate::sim::PreparedSimulation;

/// Generate Initial Guess - VSource Test
///
/// **Given** a circuit with a 5V voltage source
/// **When** `generate_initial_guess()` is called
/// **Then** it returns a guess vector with node0=-5V, node1=+5V pattern
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::generate_initial_guess`
///   (kills VSource guess logic; verifies voltage polarity assignment)
///
/// **Characterization**
/// - Pins the current heuristic polarity (node1 = -5 V) and index layout; the
///   doc block claims the opposite sign, so the oracle is implementation-coupled.
///
/// Tags: [mirror,newton,fragile]
#[test]
fn test_generate_initial_guess_vsource() {
    // Given: circuit with VSource
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        None,                 // node0 is ground (None)
        Some(node_1.clone()), // node1 is "1"
        5.0,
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

    // When: generate_initial_guess is called
    let guess = simulator.generate_initial_guess();

    // Then: guess vector has correct length and VSource contribution
    assert_eq!(guess.len(), 2, "Guess vector should have 2 elements");

    // VSource sets: node0_idx = +value, node1_idx = -value
    // node0 is ground (None), so only node1 gets -5V
    // branch_1 (index 0) should get 0 (VSource doesn't set branch current guess)
    // node_1 (index 1) should get -5V (node1_idx)
    assert_eq!(guess[0], 0.0, "Branch current guess should be 0");
    assert!(
        (guess[1] - (-5.0)).abs() < 1e-10,
        "Node voltage guess should be -5V for node1, got {}",
        guess[1]
    );
}

/// Generate Initial Guess - Diode Test
///
/// **Given** a circuit with a diode
/// **When** `generate_initial_guess()` is called
/// **Then** it returns a guess vector with anode=0.2V, cathode=-0.2V pattern (DIO_GUESS/2)
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::generate_initial_guess`
///   (kills Diode guess logic; verifies DIO_GUESS distribution)
///
/// **Characterization**
/// - Asserts the anode guess equals the hardcoded 0.4 V heuristic; mirrors the
///   production constant rather than independent domain truth.
///
/// Tags: [mirror,newton]
#[test]
fn test_generate_initial_guess_diode() {
    // Given: circuit with Diode
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let node_2 = Variable::new(Arc::from("2"), Unit::Volt, 2);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        None,
        Some(node_1.clone()),
        5.0,
        None,
    ));

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        Some(node_2.clone()),
        1000.0,
    ));

    // Diode with anode at node_2, cathode at ground
    let diode = Element::Diode(DiodeBundle::new(
        Arc::from("D1"),
        Some(node_2.clone()),
        None,
        None,
        None, // model_name
    ));

    let elements = vec![vsource, resistor, diode];
    let variables = vec![branch_1, node_1, node_2];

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

    // When: generate_initial_guess is called
    let guess = simulator.generate_initial_guess();

    // Then: guess vector has correct length and Diode contribution
    assert_eq!(guess.len(), 3, "Guess vector should have 3 elements");

    // Diode with a_idx=Some(node_2), c_idx=None sets: a_idx = DIO_GUESS (0.4V)
    // DIO_GUESS = 0.4 from spot.rs
    assert!(
        (guess[2] - 0.4).abs() < 1e-10,
        "Diode anode guess should be DIO_GUESS (0.4V), got {}",
        guess[2]
    );
}

/// Generate Initial Guess - BJT Test
///
/// **Given** a circuit with a BJT transistor (no VSource to isolate BJT contribution)
/// **When** `generate_initial_guess()` is called
/// **Then** it returns a guess vector with base=0.4V, emitter=0V, collector=0V
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::generate_initial_guess`
///   (kills BJT guess logic; verifies Vbe≈0.7V assumption pattern)
///
/// **Characterization**
/// - Asserts base=0.4 V and emitter/collector=0 for the heuristic; the 0.7 V
///   claim in the doc block is not what is checked.
///
/// Tags: [mirror,newton,fragile]
#[test]
fn test_generate_initial_guess_bjt() {
    // Given: circuit with BJT only (no VSource to isolate BJT contribution)
    let node_b = Variable::new(Arc::from("b"), Unit::Volt, 0);
    let node_c = Variable::new(Arc::from("c"), Unit::Volt, 1);
    let node_e = Variable::new(Arc::from("e"), Unit::Volt, 2);

    // BJT with base, collector, emitter all connected to nodes
    let bjt = Element::Bjt0(Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(node_b.clone()),
        Some(node_c.clone()),
        Some(node_e.clone()),
        None,
        None,
    ));

    let elements = vec![bjt];
    let variables = vec![node_b, node_c, node_e];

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

    // When: generate_initial_guess is called
    let guess = simulator.generate_initial_guess();

    // Then: guess vector has correct BJT contributions
    assert_eq!(guess.len(), 3, "Guess vector should have 3 elements");

    // BJT sets: b_idx = DIO_GUESS (0.4V), e_idx = 0.0, c_idx = 0.0
    // Index mapping: 0=node_b, 1=node_c, 2=node_e
    assert!(
        (guess[0] - 0.4).abs() < 1e-10,
        "BJT base guess should be DIO_GUESS (0.4V), got {}",
        guess[0]
    );
    assert_eq!(guess[2], 0.0, "BJT emitter guess should be 0V");
    assert_eq!(guess[1], 0.0, "BJT collector guess should be 0V");
}

/// Guess VSource Value Test
///
/// **Given** a VSourceBundle with value=12V in the store
/// **When** `VSourceFamily::guess_contribution()` is called
/// **Then** it sets local_guess[node0]=+12V, local_guess[node1]=-12V
///
/// **Mutation coverage**
/// - `src/models/store.rs` — `VSourceFamily::guess_contribution`
///   (kills arithmetic negation; verifies polarity assignment)
///
/// **Characterization**
/// - Unit-level check of the sign convention (node0=+12, node1=-12); it
///   re-implements the same arithmetic as production, not an external reference.
///
/// Tags: [mirror,newton]
#[test]
fn test_guess_vsource_value() {
    // Given: a VSourceBundle with a known value, pushed into the store
    let node_0 = Variable::new(Arc::from("0"), Unit::Volt, 0);
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);

    let vsource = VSourceBundle::new(
        Arc::from("V1"),
        node_0.clone(), // Using as branch var for simplicity
        Some(node_0),
        Some(node_1),
        12.0,
        None,
    );

    // When: the store family's guess contribution is called
    let mut store = Elements::default();
    store.push_element(&Element::VSource(vsource));
    let mut local_guess = vec![0.0; 2];
    store.vsources.guess_contribution(&mut local_guess);

    // Then: local_guess has correct values
    // node0_idx (index 0) = +value = +12V
    // node1_idx (index 1) = -value = -12V
    assert!(
        (local_guess[0] - 12.0).abs() < 1e-10,
        "node0 guess should be +12V, got {}",
        local_guess[0]
    );
    assert!(
        (local_guess[1] - (-12.0)).abs() < 1e-10,
        "node1 guess should be -12V, got {}",
        local_guess[1]
    );
}

/// Guess Diode Voltage Test - Anode and Cathode
///
/// **Given** a DiodeBundle with both anode and cathode connected in the store
/// **When** `DiodeFamily::guess_contribution()` is called
/// **Then** it sets local_guess[anode]=DIO_GUESS/2, local_guess[cathode]=-DIO_GUESS/2
///
/// **Mutation coverage**
/// - `src/models/store.rs` — `DiodeFamily::guess_contribution`
///   (kills DIO_GUESS/2 arithmetic; verifies symmetric voltage split)
///
/// **Characterization**
/// - Recomputes DIO_GUESS/2 inside the test and checks both nodes; mirrors the
///   production split rather than an independent reference.
///
/// Tags: [mirror,newton]
#[test]
fn test_guess_diode_voltage_both_nodes() {
    // Given: a DiodeBundle with both anode and cathode, pushed into the store
    let node_a = Variable::new(Arc::from("a"), Unit::Volt, 0);
    let node_c = Variable::new(Arc::from("c"), Unit::Volt, 1);

    let diode = DiodeBundle::new(Arc::from("D1"), Some(node_a), Some(node_c), None, None); // model_name

    // When: the store family's guess contribution is called
    let mut store = Elements::default();
    store.push_element(&Element::Diode(diode));
    let mut local_guess = vec![0.0; 2];
    store.diodes.guess_contribution(&mut local_guess);

    // Then: local_guess has symmetric DIO_GUESS/2 values
    // DIO_GUESS = 0.4, so half = 0.2
    let half_dio_guess = 0.4 / 2.0;
    assert!(
        (local_guess[0] - half_dio_guess).abs() < 1e-10,
        "Anode guess should be DIO_GUESS/2 (0.2V), got {}",
        local_guess[0]
    );
    assert!(
        (local_guess[1] - (-half_dio_guess)).abs() < 1e-10,
        "Cathode guess should be -DIO_GUESS/2 (-0.2V), got {}",
        local_guess[1]
    );
}

/// Guess Diode Voltage Test - Anode Only
///
/// **Given** a DiodeBundle with only anode connected (cathode grounded) in the store
/// **When** `DiodeFamily::guess_contribution()` is called
/// **Then** it sets local_guess[anode]=DIO_GUESS (full value)
///
/// **Mutation coverage**
/// - `src/models/store.rs` — `DiodeFamily::guess_contribution`
///   (kills anode-only branch; verifies full DIO_GUESS assignment)
///
/// **Characterization**
/// - Checks the anode-only arm returns the full 0.4 V constant; mirrors the
///   branch's production value with no independent oracle.
///
/// Tags: [mirror,newton]
#[test]
fn test_guess_diode_voltage_anode_only() {
    // Given: a DiodeBundle with only anode connected, pushed into the store
    let node_a = Variable::new(Arc::from("a"), Unit::Volt, 0);

    let diode = DiodeBundle::new(
        Arc::from("D1"),
        Some(node_a),
        None, // cathode is ground
        None,
        None, // model_name
    );

    // When: the store family's guess contribution is called
    let mut store = Elements::default();
    store.push_element(&Element::Diode(diode));
    let mut local_guess = vec![0.0; 1];
    store.diodes.guess_contribution(&mut local_guess);

    // Then: local_guess[anode] = DIO_GUESS (full 0.4V)
    assert!(
        (local_guess[0] - 0.4).abs() < 1e-10,
        "Anode-only guess should be full DIO_GUESS (0.4V), got {}",
        local_guess[0]
    );
}

/// Guess Diode Voltage Test - Cathode Only
///
/// **Given** a DiodeBundle with only cathode connected (anode grounded) in the store
/// **When** `DiodeFamily::guess_contribution()` is called
/// **Then** it sets local_guess[cathode]=-DIO_GUESS/2
///
/// **Mutation coverage**
/// - `src/models/store.rs` — `DiodeFamily::guess_contribution`
///   (kills cathode-only branch; verifies negative half DIO_GUESS)
///
/// **Characterization**
/// - Checks the cathode-only arm returns -0.2 V; mirrors the branch's
///   production value with no independent oracle.
///
/// Tags: [mirror,newton]
#[test]
fn test_guess_diode_voltage_cathode_only() {
    // Given: a DiodeBundle with only cathode connected, pushed into the store
    let node_c = Variable::new(Arc::from("c"), Unit::Volt, 0);

    let diode = DiodeBundle::new(
        Arc::from("D1"),
        None, // anode is ground
        Some(node_c),
        None,
        None, // model_name
    );

    // When: the store family's guess contribution is called
    let mut store = Elements::default();
    store.push_element(&Element::Diode(diode));
    let mut local_guess = vec![0.0; 1];
    store.diodes.guess_contribution(&mut local_guess);

    // Then: local_guess[cathode] = -DIO_GUESS/2 = -0.2V
    assert!(
        (local_guess[0] - (-0.2)).abs() < 1e-10,
        "Cathode-only guess should be -DIO_GUESS/2 (-0.2V), got {}",
        local_guess[0]
    );
}
