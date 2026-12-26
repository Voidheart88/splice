use crate::models::InductorBundle;
use crate::models::Unit;
use crate::models::coupled_inductors::CoupledInductorsBundle;
use crate::sim::integration::CompanionCoeffs;
use crate::sim::options::IntegrationMethodEnum;
use crate::spot::Numeric;
use crate::{Element, Variable};
use num::Complex;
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

/// [CoupledInductorsBundle] Get triple indices when no node indices are set
///
/// **Given** coupled inductors with no node indices set
/// **When** triple indices are requested
/// **Then** None is returned (no matrix entries without node indices)
///
/// **Characterization**
/// - No node indices means no stamp indices; boundary case.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_get_stamp_indices_no_indices() {
    // Given: coupled inductors with no node indices set
    let coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 0.999);

    // When: triple indices are requested
    // Then: None is returned (no matrix entries without node indices)
    assert!(coupled.get_stamp_indices().is_none());
}

/// [CoupledInductorsBundle] Get triple indices when node indices are set
///
/// **Given** coupled inductors with node indices set for both inductors
/// **When** triple indices are requested
/// **Then** Some is returned with 4 entries (limited by StampIndices<4>)
///
/// **Characterization**
/// - With indices the stamp set has the full 16 entries (2x2 blocks).
///
/// Tags: [contract,models]
#[test]
fn test_get_stamp_indices_with_indices() {
    // Given: coupled inductors with node indices set and mutual inductance calculated
    let mut coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 0.999);

    coupled.set_node_indices(Some(0), Some(1), Some(2), Some(3));
    coupled.calculate_mutual_inductance(1e-3, 1e-3);

    // When: triple indices are requested
    let indices = coupled.get_stamp_indices();

    // Then: Some is returned with 16 entries (full 2x2 coupling)
    assert!(indices.is_some());
    let idx = indices.expect("stamp indices");
    assert_eq!(idx.data().len(), 16);
}

/// [CoupledInductorsBundle] Get time variant triples without node indices
///
/// **Given** coupled inductors with no node indices set
/// **When** time variant triples are requested with delta_t
/// **Then** empty triples are returned (no entries without node indices)
///
/// **Characterization**
/// - Without indices the transient stamp is empty.
///
/// Tags: [contract,models,boundary]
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
///
/// **Characterization**
/// - Without indices the AC stamp is empty.
///
/// Tags: [contract,models,boundary]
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

/// [CoupledInductorsBundle] Verify MNA contributions for coupled inductors
///
/// **Given** coupled inductors with mutual inductance calculated and node indices set
/// **When** transient triples, AC triples, and triple indices are requested
/// **Then** all return 4 entries (limited by Triples<StampIndices<4>)
///
/// **Characterization**
/// - Checks only the entry counts (16/16/16), not values; a wrong-but-sized stamp passes.
///
/// Tags: [contract,models,fragile]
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

    // Then: full 2x2 coupling stamps are emitted (4 blocks * 4 entries)
    assert_eq!(transient_triples.len(), 16);

    // Test AC triples
    let ac_triples = coupled.get_ac_triples(1000.0);
    assert_eq!(ac_triples.len(), 16);

    // Test triple indices
    let indices = coupled.get_stamp_indices();
    assert!(indices.is_some());
    assert_eq!(indices.expect("stamp indices").len(), 16);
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

/// Relative closeness for formula values.
fn assert_close(got: f64, want: f64, what: &str) {
    assert!(
        (got - want).abs() <= 1e-12 * want.abs().max(1e-18),
        "{what}: {got} vs {want}"
    );
}

/// [CoupledInductors] the transient conductance block is exact
///
/// **Given** L1=2m, L2=4m, M=1m on nodes (0,1) and (2,3), Backward Euler
/// at dt=1ms
/// **When** `get_time_variant_triples` is evaluated
/// **Then** the 4 blocks are (dt/K)·[[L2, -M], [-M, L1]] in terminal order
///
/// **Mutation coverage**
/// - `src/models/coupled_inductors/reactive.rs` - `determinant`,
///   `conductance_matrix`, `stamp_conductance_block`
///   (kills the arithmetic replacements and the sign deletions)
///
/// **Characterization**
/// - Catches wrong coupled-inductor transient blocks; independent
///   (dt/K)*[[L2,-M],[-M,L1]] oracle with tolerance.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_coupled_transient_triples_exact() {
    let bundle = coupled(2e-3, 4e-3, 1e-3);
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-3);
    let k = 1e-3f64.mul_add(-1e-3, 2e-3 * 4e-3);
    let scale = 1e-3 / k;
    let (g11, g22, g12) = (scale * 4e-3, scale * 2e-3, -(scale * 1e-3));
    let expected = [
        (0, 0, g11),
        (0, 1, -g11),
        (1, 0, -g11),
        (1, 1, g11),
        (2, 2, g22),
        (2, 3, -g22),
        (3, 2, -g22),
        (3, 3, g22),
        (0, 2, g12),
        (0, 3, -g12),
        (1, 2, -g12),
        (1, 3, g12),
        (2, 0, g12),
        (2, 1, -g12),
        (3, 0, -g12),
        (3, 1, g12),
    ];
    let got = bundle.get_time_variant_triples(&coeffs);
    assert_eq!(got.len(), expected.len());
    got.as_slice()
        .iter()
        .zip(expected.iter())
        .for_each(|(g, w)| {
            assert_eq!((g.0, g.1), (w.0, w.1), "position");
            assert_close(g.2, w.2, "conductance");
        });
}

/// [CoupledInductors] the AC admittance block is exact
///
/// **Given** L1=2m, L2=4m, M=1m on nodes (0,1) and (2,3) at 1 kHz
/// **When** `get_ac_triples` is evaluated
/// **Then** the 4 blocks are -j/(ωK)·[[L2, -M], [-M, L1]] in terminal order
///
/// **Mutation coverage**
/// - `src/models/coupled_inductors/reactive.rs` -
///   `CoupledInductorsBundle::get_ac_triples`
///   (kills the arithmetic replacements and the sign deletions in both
///   blocks)
///
/// **Characterization**
/// - Catches wrong AC admittance blocks; independent -j/(wK) oracle.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_coupled_ac_triples_exact() {
    let bundle = coupled(2e-3, 4e-3, 1e-3);
    let freq = 1e3;
    let k = 1e-3f64.mul_add(-1e-3, 2e-3 * 4e-3);
    let omega = 2.0 * std::f64::consts::PI * freq;
    let scale = -1.0 / (omega * k);
    let y11 = Complex::new(0.0, scale * 4e-3);
    let y22 = Complex::new(0.0, scale * 2e-3);
    let y12 = Complex::new(0.0, -(scale * 1e-3));
    let expected = [
        (0, 0, y11),
        (0, 1, -y11),
        (1, 0, -y11),
        (1, 1, y11),
        (2, 2, y22),
        (2, 3, -y22),
        (3, 2, -y22),
        (3, 3, y22),
        (0, 2, y12),
        (0, 3, -y12),
        (1, 2, -y12),
        (1, 3, y12),
        (2, 0, y12),
        (2, 1, -y12),
        (3, 0, -y12),
        (3, 1, y12),
    ];
    let got = bundle.get_ac_triples(freq);
    assert_eq!(got.len(), expected.len());
    got.as_slice()
        .iter()
        .zip(expected.iter())
        .for_each(|(g, w)| {
            assert_eq!((g.0, g.1), (w.0, w.1), "position");
            assert_close(g.2.re, w.2.re, "re");
            assert_close(g.2.im, w.2.im, "im");
        });
}

/// [CoupledInductors] the RHS history currents are exact
///
/// **Given** current histories [0.5] and [0.3], previous voltages
/// (0.25, -0.1), Trapezoidal at dt=1ms
/// **When** `get_pairs` is evaluated
/// **Then** each node receives the companion current with opposite signs
///
/// **Mutation coverage**
/// - `src/models/coupled_inductors/reactive.rs` -
///   `CoupledInductorsBundle::history_currents`,
///   `CoupledInductorsBundle::get_pairs`
///   (kills the arithmetic replacements in the trapezoidal voltage terms and
///   the sign deletions)
///
/// **Characterization**
/// - Catches wrong trapezoidal history terms or signs; independent
///   companion-current formula.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_coupled_pairs_exact() {
    let mut bundle = coupled(2e-3, 4e-3, 1e-3);
    bundle.current_history1 = vec![0.5];
    bundle.current_history2 = vec![0.3];
    bundle.update_previous_voltages(0.25, -0.1);
    assert!(!bundle.is_nonlinear());

    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::Trapezoidal, 1e-3);
    let k = 1e-3f64.mul_add(-1e-3, 2e-3 * 4e-3);
    let scale = (1e-3 / 2.0) / k;
    let (g11, g22, g12) = (scale * 4e-3, scale * 2e-3, -(scale * 1e-3));
    let v1 = f64::mul_add(g12, -0.1, g11 * 0.25);
    let v2 = f64::mul_add(g22, -0.1, g12 * 0.25);
    let (i1, i2) = (v1 + 0.5, v2 + 0.3);

    let got = bundle.get_pairs(&coeffs);
    let expected = [(0, -i1), (1, i1), (2, -i2), (3, i2)];
    assert_eq!(got.len(), expected.len());
    got.as_slice()
        .iter()
        .zip(expected.iter())
        .for_each(|(g, w)| {
            assert_eq!(g.0, w.0);
            assert_close(g.1, w.1, "pair");
        });
}

/// [CoupledInductors] a partially connected pair stamps only its entries
///
/// **Given** the second inductor's negative terminal disconnected
/// **When** `get_pairs` is evaluated
/// **Then** the second history current is stamped on the remaining node
///
/// **Mutation coverage**
/// - `src/models/coupled_inductors/reactive.rs` -
///   `CoupledInductorsBundle::get_pairs`
///   (kills the single-node arm sign deletions)
///
/// **Characterization**
/// - Catches wrong single-node stamping; exact pair array.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_coupled_pairs_partial_connection() {
    let mut bundle = coupled(2e-3, 4e-3, 1e-3);
    bundle.set_node_indices(Some(0), None, Some(2), None);
    bundle.current_history1 = vec![0.5];
    bundle.current_history2 = vec![0.3];
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-3);
    let k = 1e-3f64.mul_add(-1e-3, 2e-3 * 4e-3);
    let scale = 1e-3 / k;
    let (g11, g22, g12) = (scale * 4e-3, scale * 2e-3, -(scale * 1e-3));
    let v1 = f64::mul_add(g12, 0.0, g11 * 0.0);
    let v2 = f64::mul_add(g22, 0.0, g12 * 0.0);
    let (i1, i2) = (v1 + 0.5, v2 + 0.3);
    let got = bundle.get_pairs(&coeffs);
    assert_eq!(got.as_slice(), &[(0, -i1), (2, -i2)]);
}

/// [CoupledInductors] degenerate configurations stamp nothing
///
/// **Given** a negative frequency, a zero determinant and a zero frequency
/// **When** `get_ac_triples` is evaluated
/// **Then** it returns empty triples in every case
///
/// **Mutation coverage**
/// - `src/models/coupled_inductors/reactive.rs` -
///   `CoupledInductorsBundle::get_ac_triples`
///   (kills `freq < 0` -> `==`/`<=` and both `||` -> `&&` guards)
///
/// **Characterization**
/// - Catches stamps produced for negative/zero frequency or a singular
///   coupling; guards in all companion paths.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_coupled_ac_degenerate_is_empty() {
    let bundle = coupled(2e-3, 4e-3, 1e-3);
    assert!(bundle.get_ac_triples(-1.0).is_empty());

    let singular = coupled(0.0, 4e-3, 0.0);
    assert!(singular.get_ac_triples(1e3).is_empty());
    // The companion paths guard the same non-positive determinant.
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-3);
    assert!(singular.get_time_variant_triples(&coeffs).is_empty());
    let pairs = singular.get_pairs(&coeffs);
    assert!(
        pairs.as_slice().iter().all(|(_, value)| *value == 0.0),
        "history currents must be zero: {pairs:?}"
    );

    assert!(bundle.get_ac_triples(0.0).is_empty());
}
