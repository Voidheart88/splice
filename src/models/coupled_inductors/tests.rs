use crate::models::InductorBundle;
use crate::models::Unit;
use crate::models::coupled_inductors::CoupledInductorsBundle;
use crate::spot::Numeric;
use crate::{Element, Variable};
use num::Zero;
use std::sync::Arc;

fn create_test_inductor(
    name: &str,
    node0: Option<usize>,
    node1: Option<usize>,
    value: Numeric,
) -> Element {
    Element::Inductor(InductorBundle {
        name: Arc::from(name),
        node0: node0.map(|idx| Variable::new(Arc::from(format!("node{}", idx)), Unit::Volt, idx)),
        node1: node1.map(|idx| Variable::new(Arc::from(format!("node{}", idx)), Unit::Volt, idx)),
        value,
        previous_current: Numeric::zero(),
        previous_voltage: Numeric::zero(),
        current_history: Vec::new(),
        coupled: false,
    })
}

fn create_test_coupled(name: &str, inductor1: &str, inductor2: &str, coupling: Numeric) -> Element {
    Element::CoupledInductors(CoupledInductorsBundle::new(
        Arc::from(name),
        Arc::from(inductor1),
        Arc::from(inductor2),
        coupling,
    ))
}

/// [CoupledInductorsBundle] Create coupled inductors and verify properties
///
/// **Given** coupled inductors with name "K1", inductors "L1" and "L2", coupling factor 0.999
/// **When** the coupled inductors bundle is created
/// **Then** name, inductor references, coupling factor, and mutual inductance are correct
///
/// **Characterization**
/// - Constructor getters: name, inductor refs, coupling; mutual starts at zero.
///
/// Tags: [contract,models]
#[test]
fn test_new_coupled_inductors() {
    // Given: coupled inductors with name "K1", inductors "L1" and "L2", coupling factor 0.999
    let coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 0.999);

    // Then: name, inductor references, coupling factor, and mutual inductance are correct
    assert_eq!(coupled.name(), Arc::from("K1"));
    assert_eq!(coupled.inductor1(), Arc::from("L1"));
    assert_eq!(coupled.inductor2(), Arc::from("L2"));
    assert_eq!(coupled.coupling_factor(), 0.999);
    assert_eq!(coupled.mutual_inductance(), 0.0);
}

/// [CoupledInductorsBundle] Calculate mutual inductance from coupling factor
///
/// **Given** coupled inductors with coupling factor 0.999 and inductances 10µH and 15µH
/// **When** mutual inductance is calculated
/// **Then** M = k * sqrt(L1 * L2) is correct
///
/// **Characterization**
/// - M = k*sqrt(L1*L2) checked against an independently computed product.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_calculate_mutual_inductance() {
    // Given: coupled inductors with coupling factor 0.999 and inductances 10µH and 15µH
    let mut coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 0.999);

    // When: mutual inductance is calculated
    coupled.calculate_mutual_inductance(10e-6, 15e-6); // L1=10µH, L2=15µH

    // Then: M = k * sqrt(L1 * L2) is correct
    let product: Numeric = 10e-6 * 15e-6;
    let expected_m = 0.999 * product.sqrt();
    assert!((coupled.mutual_inductance() - expected_m).abs() < 1e-12);
}

/// [CoupledInductorsBundle] Set node indices for coupled inductors
///
/// **Given** coupled inductors with no node indices set
/// **When** node indices are set for both inductors
/// **Then** all four node indices are correctly stored
///
/// **Characterization**
/// - All four node indices are stored exactly.
///
/// Tags: [contract,models]
#[test]
fn test_set_node_indices() {
    // Given: coupled inductors with no node indices set
    let mut coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 0.999);

    // When: node indices are set for both inductors
    coupled.set_node_indices(Some(0), Some(1), Some(2), Some(3));

    // Then: all four node indices are correctly stored
    assert_eq!(coupled.node0_idx1, Some(0));
    assert_eq!(coupled.node1_idx1, Some(1));
    assert_eq!(coupled.node0_idx2, Some(2));
    assert_eq!(coupled.node1_idx2, Some(3));
}

/// [CoupledInductorsBundle] Update previous currents for coupled inductors
///
/// **Given** coupled inductors with initial zero currents
/// **When** previous currents are updated to 0.001A and 0.002A
/// **Then** the stored previous currents match the updates
///
/// **Characterization**
/// - Previous currents round-trip through the setter/getter.
///
/// Tags: [contract,models]
#[test]
fn test_update_previous_currents() {
    // Given: coupled inductors with initial zero currents
    let mut coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 0.999);

    // When: previous currents are updated to 0.001A and 0.002A
    coupled.update_previous_currents(0.001, 0.002);

    // Then: the stored previous currents match the updates
    let (current1, current2) = coupled.previous_currents();
    assert!((current1 - 0.001).abs() < 1e-12);
    assert!((current2 - 0.002).abs() < 1e-12);
}

/// [CoupledInductorsBundle] Validate coupled inductors setup with invalid coupling
///
/// **Given** a circuit with coupled inductors having invalid coupling factor 1.2 (> 1.0)
/// **When** setup_coupled_inductors is called
/// **Then** an error containing "Invalid coupling factor" is returned
///
/// **Characterization**
/// - Coupling factor > 1 must produce an explicit validation error.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_setup_coupled_inductors_validation() {
    // Given: a circuit with coupled inductors having invalid coupling factor 1.2 (> 1.0)
    let mut elements = vec![
        create_test_inductor("L1", Some(0), Some(1), 10e-6),
        create_test_inductor("L2", Some(2), Some(3), 15e-6),
        create_test_coupled("K1", "L1", "L2", 1.2), // Invalid: > 1.0
    ];

    // When: setup_coupled_inductors is called
    let errors = Element::setup_coupled_inductors(&mut elements);

    // Then: an error containing "Invalid coupling factor" is returned
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("Invalid coupling factor"));
}

/// [CoupledInductorsBundle] Validate coupled inductors setup with missing inductor
///
/// **Given** a circuit where coupled inductors reference a non-existent inductor "L3"
/// **When** setup_coupled_inductors is called
/// **Then** an error containing "not found" is returned
///
/// **Characterization**
/// - A reference to a missing inductor must be reported.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_setup_coupled_inductors_missing_inductors() {
    // Given: a circuit where coupled inductors reference a non-existent inductor "L3"
    let mut elements = vec![
        create_test_inductor("L1", Some(0), Some(1), 10e-6),
        create_test_coupled("K1", "L1", "L3", 0.999), // L3 doesn't exist
    ];

    // When: setup_coupled_inductors is called
    let errors = Element::setup_coupled_inductors(&mut elements);

    // Then: an error containing "not found" is returned
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("not found"));
}

/// [CoupledInductorsBundle] Validate coupled inductors setup with self-coupling
///
/// **Given** a circuit where an inductor is coupled to itself
/// **When** setup_coupled_inductors is called
/// **Then** an error containing "cannot be coupled to itself" is returned
///
/// **Characterization**
/// - Self-coupling must be rejected with a specific message.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_setup_coupled_inductors_self_coupling() {
    // Given: a circuit where an inductor is coupled to itself
    let mut elements = vec![
        create_test_inductor("L1", Some(0), Some(1), 10e-6),
        create_test_coupled("K1", "L1", "L1", 0.999), // Self-coupling
    ];

    // When: setup_coupled_inductors is called
    let errors = Element::setup_coupled_inductors(&mut elements);

    // Then: an error containing "cannot be coupled to itself" is returned
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("cannot be coupled to itself"));
}

/// [CoupledInductorsBundle] Validate successful coupled inductors setup
///
/// **Given** a valid circuit with two inductors and valid coupling
/// **When** setup_coupled_inductors is called
/// **Then** no errors and node indices are correctly set
///
/// **Characterization**
/// - Valid setup returns no errors and wires all node indices.
///
/// Tags: [contract,models]
#[test]
fn test_setup_coupled_inductors_successful() {
    // Given: a valid circuit with two inductors and valid coupling
    let mut elements = vec![
        create_test_inductor("L1", Some(0), Some(1), 10e-6),
        create_test_inductor("L2", Some(2), Some(3), 15e-6),
        create_test_coupled("K1", "L1", "L2", 0.999),
    ];

    // When: setup_coupled_inductors is called
    let errors = Element::setup_coupled_inductors(&mut elements);

    // Then: no errors and node indices are correctly set
    assert_eq!(errors.len(), 0);

    // Check that node indices were set
    if let Element::CoupledInductors(coupled) = &elements[2] {
        assert_eq!(coupled.node0_idx1, Some(0));
        assert_eq!(coupled.node1_idx1, Some(1));
        assert_eq!(coupled.node0_idx2, Some(2));
        assert_eq!(coupled.node1_idx2, Some(3));
    } else {
        panic!("Expected coupled inductors element");
    }
}

/// A coupled inductor pair on nodes (0,1) and (2,3) with explicit L1, L2, M.
fn coupled(l1: f64, l2: f64, mutual: f64) -> CoupledInductorsBundle {
    let mut bundle = CoupledInductorsBundle::new("K1".into(), "L1".into(), "L2".into(), 0.5);
    bundle.set_node_indices(Some(0), Some(1), Some(2), Some(3));
    bundle.l1 = l1;
    bundle.l2 = l2;
    bundle.mutual_inductance = mutual;
    bundle
}

/// [CoupledInductors] a linearly coupled pair is not flagged nonlinear
///
/// **Given** a coupled pair with current histories and previous voltages set
/// **When** `is_nonlinear` is evaluated
/// **Then** it returns false (linear magnetic coupling)
///
/// **Characterization**
/// - Linear coupled inductors must not be flagged as nonlinear.
///
/// Tags: [contract,models]
#[test]
fn test_coupled_is_nonlinear_false_for_linear() {
    let mut bundle = coupled(2e-3, 4e-3, 1e-3);
    bundle.current_history1 = vec![0.5];
    bundle.current_history2 = vec![0.3];
    bundle.update_previous_voltages(0.25, -0.1);
    assert!(!bundle.is_nonlinear());
}
