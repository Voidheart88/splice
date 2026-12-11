use crate::models::coupled_inductors::CoupledInductorsBundle;
use crate::sim::integration::CompanionCoeffs;
use crate::sim::options::IntegrationMethodEnum;
use crate::spot::Numeric;
use crate::{Element, Variable};
use num::Zero;
use std::sync::Arc;

/// Backward Euler companion coefficients for a timestep.
fn be(delta_t: Numeric) -> CompanionCoeffs {
    CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, delta_t)
}

fn create_test_inductor(
    name: &str,
    node0: Option<usize>,
    node1: Option<usize>,
    value: Numeric,
) -> Element {
    Element::Inductor(crate::models::InductorBundle {
        name: Arc::from(name),
        node0: node0.map(|idx| {
            Variable::new(
                Arc::from(format!("node{}", idx)),
                crate::models::Unit::Volt,
                idx,
            )
        }),
        node1: node1.map(|idx| {
            Variable::new(
                Arc::from(format!("node{}", idx)),
                crate::models::Unit::Volt,
                idx,
            )
        }),
        value,
        previous_current: Numeric::zero(),
        previous_voltage: Numeric::zero(),
        current_history: Vec::new(),
    })
}

fn create_test_coupled(name: &str, inductor1: &str, inductor2: &str, coupling: Numeric) -> Element {
    Element::CoupledInductors(CoupledInductorsBundle {
        name: Arc::from(name),
        inductor1: Arc::from(inductor1),
        inductor2: Arc::from(inductor2),
        coupling_factor: coupling,
        mutual_inductance: 0.0,
        node0_idx1: None,
        node1_idx1: None,
        node0_idx2: None,
        node1_idx2: None,
        previous_current1: Numeric::zero(),
        previous_current2: Numeric::zero(),
    })
}

/// [CoupledInductorsBundle] Create coupled inductors and verify properties
///
/// **Given** coupled inductors with name "K1", inductors "L1" and "L2", coupling factor 0.999
/// **When** the coupled inductors bundle is created
/// **Then** name, inductor references, coupling factor, and mutual inductance are correct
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
#[test]
fn test_calculate_mutual_inductance() {
    // Given: coupled inductors with coupling factor 0.999 and inductances 10µH and 15µH
    let mut coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 0.999);

    // When: mutual inductance is calculated
    coupled.calculate_mutual_inductance(10e-6, 15e-6); // L1=10µH, L2=15µH

    // Then: M = k * sqrt(L1 * L2) is correct
    let product: crate::spot::Numeric = 10e-6 * 15e-6;
    let expected_m = 0.999 * product.sqrt();
    assert!((coupled.mutual_inductance() - expected_m).abs() < 1e-12);
}

/// [CoupledInductorsBundle] Set node indices for coupled inductors
///
/// **Given** coupled inductors with no node indices set
/// **When** node indices are set for both inductors
/// **Then** all four node indices are correctly stored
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

/// [CoupledInductorsBundle] Get triple indices when no node indices are set
///
/// **Given** coupled inductors with no node indices set
/// **When** triple indices are requested
/// **Then** None is returned (no matrix entries without node indices)
#[test]
fn test_get_triple_indices_no_indices() {
    // Given: coupled inductors with no node indices set
    let coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 0.999);

    // When: triple indices are requested
    // Then: None is returned (no matrix entries without node indices)
    assert!(coupled.get_triple_indices().is_none());
}

/// [CoupledInductorsBundle] Get triple indices when node indices are set
///
/// **Given** coupled inductors with node indices set for both inductors
/// **When** triple indices are requested
/// **Then** Some is returned with 4 entries (limited by TripleIdx<4>)
#[test]
fn test_get_triple_indices_with_indices() {
    // Given: coupled inductors with node indices set for both inductors
    let mut coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 0.999);

    coupled.set_node_indices(Some(0), Some(1), Some(2), Some(3));

    // When: triple indices are requested
    let indices = coupled.get_triple_indices();

    // Then: Some is returned with 4 entries (limited by TripleIdx<4>)
    assert!(indices.is_some());
    let idx = indices.unwrap();
    assert_eq!(idx.data().len(), 4); // 4 combinations of nodes (limited by TripleIdx<4>)
}

/// [CoupledInductorsBundle] Get time variant triples without node indices
///
/// **Given** coupled inductors with no node indices set
/// **When** time variant triples are requested with delta_t
/// **Then** empty triples are returned (no entries without node indices)
#[test]
fn test_get_time_variant_triples_no_indices() {
    // Given: coupled inductors with no node indices set
    let coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 0.999);

    // When: time variant triples are requested with delta_t
    let triples = coupled.get_time_variant_triples(&be(1e-6));

    // Then: empty triples are returned (no entries without node indices)
    assert_eq!(triples.len(), 0);
}

/// [CoupledInductorsBundle] Get AC triples without node indices
///
/// **Given** coupled inductors with no node indices set
/// **When** AC triples are requested at 1kHz
/// **Then** empty triples are returned (no entries without node indices)
#[test]
fn test_get_ac_triples_no_indices() {
    // Given: coupled inductors with no node indices set
    let coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 0.999);

    // When: AC triples are requested at 1kHz
    let triples = coupled.get_ac_triples(1000.0);

    // Then: empty triples are returned (no entries without node indices)
    assert_eq!(triples.len(), 0);
}

/// [CoupledInductorsBundle] Validate coupled inductors setup with invalid coupling
///
/// **Given** a circuit with coupled inductors having invalid coupling factor 1.2 (> 1.0)
/// **When** setup_coupled_inductors is called
/// **Then** an error containing "Invalid coupling factor" is returned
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

/// [CoupledInductorsBundle] Verify MNA contributions for coupled inductors
///
/// **Given** coupled inductors with mutual inductance calculated and node indices set
/// **When** transient triples, AC triples, and triple indices are requested
/// **Then** all return 4 entries (limited by Triples<TripleIdx<4>)
#[test]
fn test_coupled_inductors_mna_contributions() {
    // Given: coupled inductors with mutual inductance calculated and node indices set
    let mut coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 0.999);

    // Set up mutual inductance
    coupled.calculate_mutual_inductance(10e-6, 15e-6);
    coupled.set_node_indices(Some(0), Some(1), Some(2), Some(3));

    // When: transient triples, AC triples, and triple indices are requested
    let transient_triples = coupled.get_time_variant_triples(&be(1e-6));

    // Then: all return 4 entries (limited by Triples<TripleIdx<4>)
    assert_eq!(transient_triples.len(), 4); // Should have 4 entries (limited by Triples<Numeric, 4>)

    // Test AC triples
    let ac_triples = coupled.get_ac_triples(1000.0);
    assert_eq!(ac_triples.len(), 4); // Should have 4 entries (limited by Triples<ComplexNumeric, 4>)

    // Test triple indices
    let indices = coupled.get_triple_indices();
    assert!(indices.is_some());
    assert_eq!(indices.unwrap().len(), 4); // Should have 4 entries (limited by TripleIdx<4>)
}
