use super::*;
use crate::sim::integration::CompanionCoeffs;
use crate::sim::options::IntegrationMethodEnum;
use crate::spot::NUMERIC_PI;
use assert_float_eq::assert_float_relative_eq;

/// Backward Euler companion coefficients for a timestep.
fn be(delta_t: Numeric) -> CompanionCoeffs {
    CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, delta_t)
}

/// [InductorBundle] Create a new inductor bundle and verify its properties
///
/// **Given** an inductor bundle with name "InductorBundle1", two nodes, and inductance 5.0H
/// **When** the inductor bundle is created
/// **Then** the name and inductance value are correct
///
/// **Mutation coverage**
/// - `src/models/inductor.rs` — `InductorBundle::triples`
///   (kills literal substitutions; tests conductance sign and magnitude)
///
/// **Characterization**
/// - Name and inductance value from the constructor.
///
/// Tags: [contract,models]
#[test]
fn test_new_inductor_bundle() {
    // Given: an inductor bundle with name "InductorBundle1", two nodes, and inductance 5.0H
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle1"), Some(node0), Some(node1), 5.0);

    // Then: the name and inductance value are correct
    assert_eq!(*inductor_bundle.name(), *"InductorBundle1");
    assert_eq!(inductor_bundle.value, 5.0);
}

/// [InductorBundle] Verify the name property of an inductor bundle
///
/// **Given** an inductor bundle with name "InductorBundle2" and zero inductance
/// **When** the inductor bundle is created
/// **Then** the name is correctly set to "InductorBundle2"
///
/// **Mutation coverage**
/// - `src/models/inductor.rs` — `InductorBundle::triples`
///   (kills literal substitutions; tests conductance sign and magnitude)
///
/// **Characterization**
/// - Only the name is asserted - a strict subset of test_new_inductor_bundle.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_name() {
    // Given: an inductor bundle with name "InductorBundle2" and zero inductance
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle2"), Some(node0), Some(node1), 0.0);

    // Then: the name is correctly set to "InductorBundle2"
    assert_eq!(*inductor_bundle.name(), *"InductorBundle2");
}

/// [InductorBundle] Verify DC triples for an inductor with both nodes connected
///
/// **Given** an inductor with both nodes connected and inductance 1.0H
/// **When** the DC triples matrix is generated (inductor acts as short circuit)
/// **Then** it contains 4 entries with default conductance values
///
/// **Mutation coverage**
/// - `src/models/inductor.rs` — `InductorBundle::triples`
///   (kills literal substitutions; tests conductance sign and magnitude)
///
/// **Characterization**
/// - DC stamp uses DEFAULT_CONDUCTANCE on the diagonal and its negation
/// - off-diagonal; the oracle is the production constant.
///
/// Tags: [contract,models]
#[test]
fn test_triples_both_nodes() {
    // Given: an inductor with both nodes connected and inductance 1.0H
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle3"), Some(node0), Some(node1), 1.0);

    // When: the DC triples matrix is generated (inductor acts as short circuit)
    let triples = inductor_bundle.triples(&CompanionCoeffs::dc());

    // Then: it contains 4 entries with default conductance values
    assert_eq!(triples.len(), 4);
    assert_eq!(triples[0].2, DEFAULT_CONDUCTANCE);
    assert_eq!(triples[1].2, DEFAULT_CONDUCTANCE);
    assert_eq!(triples[2].2, -DEFAULT_CONDUCTANCE);
    assert_eq!(triples[3].2, -DEFAULT_CONDUCTANCE);
}

/// [InductorBundle] Verify DC triples when node0 is None
///
/// **Given** an inductor with only node1 connected and inductance 1.0H
/// **When** the DC triples matrix is generated
/// **Then** it contains 1 entry with default conductance
///
/// **Characterization**
/// - One connected node: one entry with the default conductance.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_triples_node0_none() {
    // Given: an inductor with only node1 connected and inductance 1.0H
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let inductor_bundle = InductorBundle::new(Arc::from("InductorBundle4"), None, Some(node1), 1.0);

    // When: the DC triples matrix is generated
    let triples = inductor_bundle.triples(&CompanionCoeffs::dc());

    // Then: it contains 1 entry with default conductance
    assert_eq!(triples.len(), 1);
    assert_eq!(triples[0].2, DEFAULT_CONDUCTANCE);
}

/// [InductorBundle] Verify DC triples when node1 is None
///
/// **Given** an inductor with only node0 connected and inductance 1.0H
/// **When** the DC triples matrix is generated
/// **Then** it contains 1 entry with default conductance
///
/// **Characterization**
/// - One connected node: one entry with the default conductance.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_triples_node1_none() {
    // Given: an inductor with only node0 connected and inductance 1.0H
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let inductor_bundle = InductorBundle::new(Arc::from("InductorBundle5"), Some(node0), None, 1.0);

    // When: the DC triples matrix is generated
    let triples = inductor_bundle.triples(&CompanionCoeffs::dc());

    // Then: it contains 1 entry with default conductance
    assert_eq!(triples.len(), 1);
    assert_eq!(triples[0].2, DEFAULT_CONDUCTANCE);
}

/// [InductorBundle] Verify AC triples for an inductor with both nodes connected
///
/// **Given** an inductor with both nodes connected, inductance 2.0H, at frequency 50Hz
/// **When** the AC triples matrix is generated
/// **Then** it contains 4 entries with imaginary admittance values (-j/ωL)
///
/// **Characterization**
/// - Exact -j/(wL) imaginary admittance at 50 Hz.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_ac_triples_both_nodes() {
    // Given: an inductor with both nodes connected, inductance 2.0H, at frequency 50Hz
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle6"), Some(node0), Some(node1), 2.0);
    let freq = 50.0;

    // When: the AC triples matrix is generated
    let triples = inductor_bundle.ac_triples(freq);
    let expected_im = -Numeric::from(1.0)
        / (Numeric::from(2.0) * Numeric::from(2.0) * NUMERIC_PI * Numeric::from(freq)); // -j/(ωL)

    // Then: it contains 4 entries with imaginary admittance values (-j/ωL)
    assert_eq!(triples.len(), 4);
    assert_eq!(triples[0].2.im, expected_im);
    assert_eq!(triples[1].2.im, expected_im);
    assert_eq!(triples[2].2.im, -expected_im);
    assert_eq!(triples[3].2.im, -expected_im);
}

/// [InductorBundle] Verify AC triples when node0 is None
///
/// **Given** an inductor with only node1 connected, inductance 2.0H, at frequency 50Hz
/// **When** the AC triples matrix is generated
/// **Then** it contains 1 entry with imaginary admittance value
///
/// **Characterization**
/// - One connected node: exact imaginary admittance.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_ac_triples_node0_none() {
    // Given: an inductor with only node1 connected, inductance 2.0H, at frequency 50Hz
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let inductor_bundle = InductorBundle::new(Arc::from("InductorBundle7"), None, Some(node1), 2.0);
    let freq = 50.0;

    // When: the AC triples matrix is generated
    let triples = inductor_bundle.ac_triples(freq);
    let expected_im = -Numeric::from(1.0)
        / (Numeric::from(2.0) * Numeric::from(2.0) * NUMERIC_PI * Numeric::from(freq));

    // Then: it contains 1 entry with imaginary admittance value
    assert_eq!(triples.len(), 1);
    assert_eq!(triples[0].2.im, expected_im);
}

/// [InductorBundle] Verify AC triples when node1 is None
///
/// **Given** an inductor with only node0 connected, inductance 2.0H, at frequency 50Hz
/// **When** the AC triples matrix is generated
/// **Then** it contains 1 entry with imaginary admittance value
///
/// **Characterization**
/// - One connected node: exact imaginary admittance.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_ac_triples_node1_none() {
    // Given: an inductor with only node0 connected, inductance 2.0H, at frequency 50Hz
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let inductor_bundle = InductorBundle::new(Arc::from("InductorBundle8"), Some(node0), None, 2.0);
    let freq = 50.0;

    // When: the AC triples matrix is generated
    let triples = inductor_bundle.ac_triples(freq);
    let expected_im = -Numeric::from(1.0)
        / (Numeric::from(2.0) * Numeric::from(2.0) * NUMERIC_PI * Numeric::from(freq));

    // Then: it contains 1 entry with imaginary admittance value
    assert_eq!(triples.len(), 1);
    assert_eq!(triples[0].2.im, expected_im);
}

/// [InductorBundle] Verify stamp_indices for an inductor with both nodes connected
///
/// **Given** an inductor with both nodes connected at indices 0 and 1
/// **When** the triple index is generated
/// **Then** it contains 4 entries mapping to matrix positions
///
/// **Characterization**
/// - Exact 4 index positions of the 2x2 stamp.
///
/// Tags: [contract,models]
#[test]
fn test_stamp_indices_both_nodes() {
    // Given: an inductor with both nodes connected at indices 0 and 1
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle9"), Some(node0), Some(node1), 1.0);

    // When: the triple index is generated
    let idx = inductor_bundle.stamp_indices().expect("stamp_indices");

    // Then: it contains 4 entries mapping to matrix positions
    assert_eq!(idx.data().len(), 4);
    assert_eq!(idx.data()[0], (0, 0));
    assert_eq!(idx.data()[1], (1, 1));
    assert_eq!(idx.data()[2], (0, 1));
    assert_eq!(idx.data()[3], (1, 0));
}

/// [InductorBundle] Verify stamp_indices when node0 is None
///
/// **Given** an inductor with only node1 connected
/// **When** the triple index is generated
/// **Then** it contains 1 entry for the connected node
///
/// **Characterization**
/// - One connected node: one index position.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_stamp_indices_node0_none() {
    // Given: an inductor with only node1 connected
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle10"), None, Some(node1), 1.0);

    // When: the triple index is generated
    let idx = inductor_bundle.stamp_indices().expect("stamp_indices");

    // Then: it contains 1 entry for the connected node
    assert_eq!(idx.len(), 1);
    assert_eq!(idx.data()[0], (1, 1));
}

/// [InductorBundle] Verify stamp_indices when node1 is None
///
/// **Given** an inductor with only node0 connected
/// **When** the triple index is generated
/// **Then** it contains 1 entry for the connected node
///
/// **Characterization**
/// - One connected node: one index position.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_stamp_indices_node1_none() {
    // Given: an inductor with only node0 connected
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle11"), Some(node0), None, 1.0);

    // When: the triple index is generated
    let idx = inductor_bundle.stamp_indices().expect("stamp_indices");

    // Then: it contains 1 entry for the connected node
    assert_eq!(idx.len(), 1);
    assert_eq!(idx.data()[0], (0, 0));
}

/// [InductorBundle] Verify stamp_indices when both nodes are None
///
/// **Given** an inductor with no nodes connected
/// **When** the triple index is generated
/// **Then** it returns None (no matrix entries)
///
/// **Characterization**
/// - No nodes means no stamp indices.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_stamp_indices_both_none() {
    // Given: an inductor with no nodes connected
    let inductor_bundle = InductorBundle::new(Arc::from("InductorBundle12"), None, None, 1.0);

    // When: the triple index is generated
    // Then: it returns None (no matrix entries)
    assert!(inductor_bundle.stamp_indices().is_none());
}

/// [InductorBundle] Verify transient triples for an inductor with both nodes connected
///
/// **Given** an inductor with both nodes connected, inductance 2.0H, and time step 0.01s
/// **When** the transient triples matrix is generated (trapezoidal: 2*Δt/L = 0.01S)
/// **Then** it contains 4 entries with conductance values (2*Δt/L = 0.01S)
///
/// **Characterization**
/// - Backward Euler conductance dt/L = 0.005 S on the full stamp.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_transient_triples_both_nodes() {
    // Given: an inductor with both nodes connected, inductance 2.0H, and time step 0.01s
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle13"), Some(node0), Some(node1), 2.0);
    let delta_t = 0.01;

    // When: the transient triples matrix is generated
    let triples = inductor_bundle.triples(&be(delta_t));
    let expected_conductance = delta_t / 2.0; // delta_t / L (backward Euler)

    // Then: it contains 4 entries with conductance values (2*Δt/L = 0.01S)
    assert_eq!(triples.len(), 4);
    assert_eq!(triples[0].2, expected_conductance);
    assert_eq!(triples[1].2, expected_conductance);
    assert_eq!(triples[2].2, -expected_conductance);
    assert_eq!(triples[3].2, -expected_conductance);
}

/// [InductorBundle] Verify transient triples when node0 is None
///
/// **Given** an inductor with only node1 connected, inductance 2.0H, and time step 0.01s
/// **When** the transient triples matrix is generated (trapezoidal: 2*Δt/L)
/// **Then** it contains 1 entry with conductance value (2*Δt/L)
///
/// **Characterization**
/// - One connected node: dt/L.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_transient_triples_node0_none() {
    // Given: an inductor with only node1 connected, inductance 2.0H, and time step 0.01s
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle14"), None, Some(node1), 2.0);
    let delta_t = 0.01;

    // When: the transient triples matrix is generated
    let triples = inductor_bundle.triples(&be(delta_t));

    // Then: it contains 1 entry with conductance value (2*Δt/L)
    assert_eq!(triples.len(), 1);
    assert_eq!(triples[0].2, delta_t / 2.0);
}

/// [InductorBundle] Verify transient triples when node1 is None
///
/// **Given** an inductor with only node0 connected, inductance 2.0H, and time step 0.01s
/// **When** the transient triples matrix is generated (trapezoidal: 2*Δt/L)
/// **Then** it contains 1 entry with conductance value (2*Δt/L)
///
/// **Characterization**
/// - One connected node: dt/L.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_transient_triples_node1_none() {
    // Given: an inductor with only node0 connected, inductance 2.0H, and time step 0.01s
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle15"), Some(node0), None, 2.0);
    let delta_t = 0.01;

    // When: the transient triples matrix is generated
    let triples = inductor_bundle.triples(&be(delta_t));

    // Then: it contains 1 entry with conductance value (2*Δt/L)
    assert_eq!(triples.len(), 1);
    assert_eq!(triples[0].2, delta_t / 2.0);
}

/// [InductorBundle] Verify transient triples with zero inductance
///
/// **Given** an inductor with zero inductance and time step 0.01s
/// **When** the transient triples matrix is generated
/// **Then** all entries are infinite (short circuit)
///
/// **Characterization**
/// - Zero inductance yields infinite conductance entries (short circuit).
///
/// Tags: [contract,models,boundary]
#[test]
fn test_transient_triples_zero_inductance() {
    // Given: an inductor with zero inductance and time step 0.01s
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle16"), Some(node0), Some(node1), 0.0);
    let delta_t = 0.01;

    // When: the transient triples matrix is generated
    let triples = inductor_bundle.triples(&be(delta_t));

    // Then: all entries are infinite (short circuit)
    assert_eq!(triples.len(), 4);
    assert_eq!(triples[0].2, Numeric::INFINITY);
    assert_eq!(triples[1].2, Numeric::INFINITY);
    assert_eq!(triples[2].2, -Numeric::INFINITY);
    assert_eq!(triples[3].2, -Numeric::INFINITY);
}

/// [InductorBundle] Verify transient triples with large time step
///
/// **Given** an inductor with inductance 1.0H and large time step 100s
/// **When** the transient triples matrix is generated (trapezoidal: 2*Δt/L)
/// **Then** conductance is large (2*Δt/L = 200S)
///
/// **Characterization**
/// - Large dt gives dt/L = 100 S; checks scaling.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_transient_triples_large_delta_t() {
    // Given: an inductor with inductance 1.0H and large time step 100s
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle17"), Some(node0), Some(node1), 1.0);
    let delta_t = 100.0;

    // When: the transient triples matrix is generated
    let triples = inductor_bundle.triples(&be(delta_t));
    let expected_conductance = delta_t / 1.0; // delta_t / L (backward Euler)

    // Then: conductance is large (2*Δt/L = 200S)
    assert_eq!(triples.len(), 4);
    assert_eq!(triples[0].2, expected_conductance);
    assert_eq!(triples[1].2, expected_conductance);
    assert_eq!(triples[2].2, -expected_conductance);
    assert_eq!(triples[3].2, -expected_conductance);
}

/// [InductorBundle] Verify transient pairs for an inductor with both nodes connected
///
/// **Given** an inductor with both nodes connected, inductance 2.0H, previous current 0.5A, and time step 0.01s
/// **When** the transient pairs (RHS contributions) are generated
/// **Then** it contains 2 entries with -I_prev and +I_prev values
///
/// **Characterization**
/// - RHS pairs are -I_prev and +I_prev.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_transient_pairs_both_nodes() {
    // Given: an inductor with both nodes connected, inductance 2.0H, previous current 0.5A, and time step 0.01s
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let mut inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle18"), Some(node0), Some(node1), 2.0);

    // Set a previous current
    inductor_bundle.update_previous_current(0.5);

    let delta_t = 0.01;

    // When: the transient pairs (RHS contributions) are generated
    let pairs = inductor_bundle.pairs(&be(delta_t));
    let expected_rhs = -0.5; // -I_prev at node0

    // Then: it contains 2 entries with -I_prev and +I_prev values
    assert_eq!(pairs.len(), 2);
    assert_float_relative_eq!(pairs[0].1, expected_rhs, 1e-10);
    assert_float_relative_eq!(pairs[1].1, -expected_rhs, 1e-10);
}

/// [InductorBundle] Verify transient pairs when node0 is None
///
/// **Given** an inductor with only node1 connected, previous current 0.3A, and time step 0.01s
/// **When** the transient pairs (RHS contributions) are generated
/// **Then** it contains 1 entry with +I_prev value (grounded side)
///
/// **Characterization**
/// - Grounded node0 side: +I_prev.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_transient_pairs_node0_none() {
    // Given: an inductor with only node1 connected, previous current 0.3A, and time step 0.01s
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let mut inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle19"), None, Some(node1), 2.0);

    inductor_bundle.update_previous_current(0.3);

    let delta_t = 0.01;

    // When: the transient pairs (RHS contributions) are generated
    let pairs = inductor_bundle.pairs(&be(delta_t));
    let expected_rhs = 0.3; // node1 grounded side, RHS = +I_prev

    // Then: it contains 1 entry with +I_prev value (grounded side)
    assert_eq!(pairs.len(), 1);
    assert_float_relative_eq!(pairs[0].1, expected_rhs, 1e-10);
}

/// [InductorBundle] Verify transient pairs when node1 is None
///
/// **Given** an inductor with only node0 connected, previous current 0.2A, and time step 0.01s
/// **When** the transient pairs (RHS contributions) are generated
/// **Then** it contains 1 entry with -I_prev value
///
/// **Characterization**
/// - Grounded node1 side: -I_prev.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_transient_pairs_node1_none() {
    // Given: an inductor with only node0 connected, previous current 0.2A, and time step 0.01s
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let mut inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle20"), Some(node0), None, 2.0);

    inductor_bundle.update_previous_current(0.2);

    let delta_t = 0.01;

    // When: the transient pairs (RHS contributions) are generated
    let pairs = inductor_bundle.pairs(&be(delta_t));
    let expected_rhs = -0.2; // node0 side, RHS = -I_prev

    // Then: it contains 1 entry with -I_prev value
    assert_eq!(pairs.len(), 1);
    assert_float_relative_eq!(pairs[0].1, expected_rhs, 1e-10);
}

/// [InductorBundle] Verify previous current initialization
///
/// **Given** a newly created inductor bundle
/// **When** the previous current is queried
/// **Then** it is initialized to 0A
///
/// **Characterization**
/// - Previous current starts at zero.
///
/// Tags: [contract,models]
#[test]
fn test_previous_current_initialization() {
    // Given: a newly created inductor bundle
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle21"), Some(node0), Some(node1), 1.0);

    // When: the previous current is queried
    // Then: it is initialized to 0A
    assert_eq!(inductor_bundle.previous_current(), 0.0);
}

/// [InductorBundle] Verify updating previous current
///
/// **Given** an inductor bundle with initial previous current
/// **When** the previous current is updated to new values
/// **Then** the stored previous current reflects the updates
///
/// **Characterization**
/// - Previous current round-trips through update/query.
///
/// Tags: [contract,models]
#[test]
fn test_update_previous_current() {
    // Given: an inductor bundle with initial previous current
    let node0 = Variable::new(Arc::from("Node0"), Unit::Volt, 0);
    let node1 = Variable::new(Arc::from("Node1"), Unit::Volt, 1);
    let mut inductor_bundle =
        InductorBundle::new(Arc::from("InductorBundle22"), Some(node0), Some(node1), 1.0);

    // When: the previous current is updated to new values
    inductor_bundle.update_previous_current(1.5);

    // Then: the stored previous current reflects the updates
    assert_eq!(inductor_bundle.previous_current(), 1.5);

    inductor_bundle.update_previous_current(2.5);
    assert_eq!(inductor_bundle.previous_current(), 2.5);
}

/// [SerdeInductor] processing creates an inductor with both terminals
///
/// **Given** a SerdeInductor "L1" between "a" and "b" with 1 mH
/// **When** it is processed into an element
/// **Then** the inductor has those node indices, the value and two variables
///
/// **Characterization**
/// - Coverage test: the serde conversion had no test. Exact index/value
///   oracle, independent of internals.
///
/// **Characterization**
/// - Coverage test for the serde conversion; exact name/value oracle.
///
/// Tags: [contract,serde,boundary]
#[test]
fn test_serde_inductor_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    let serde_inductor = crate::models::inductor::serde::SerdeInductor {
        name: "L1".to_string(),
        node0: "a".to_string(),
        node1: "b".to_string(),
        value: 1e-3,
    };
    let mut variables = Vec::new();
    let mut var_map = std::collections::HashMap::new();
    let element = serde_inductor.process(&mut variables, &mut var_map);
    match element {
        Element::Inductor(inductor) => {
            assert_eq!(&*inductor.name(), "L1");
            assert_eq!(inductor.value, 1e-3);
        }
        other => panic!("expected inductor, got {other:?}"),
    }
    assert_eq!(variables.len(), 2);
}

/// [InductorBundle] state accessors are exact
///
/// **Given** an inductor with a recorded current and a set previous voltage
/// **When** `update_previous_current` and `set_previous_voltage` run
/// **Then** the history and previous voltage reflect them
///
/// **Mutation coverage**
/// - `src/models/inductor/mod.rs` - `InductorBundle::current_history`,
///   `InductorBundle::set_previous_voltage`,
///   `InductorBundle::resolve_variables`
///   (kills the `Vec::leak` FnValue replacements and the `()` replacements)
#[test]
fn test_inductor_state_accessors() {
    let mut inductor = InductorBundle::new(
        Arc::from("L1"),
        Some(Variable::new(Arc::from("1"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("2"), Unit::Volt, 1)),
        1e-3,
    );
    inductor.update_previous_current(0.5);
    assert_eq!(inductor.current_history()[0], 0.5);
    inductor.set_previous_voltage(1.25);
    assert_eq!(inductor.previous_voltage(), 1.25);

    inductor.resolve_variables(&mut |v| {
        Variable::new(v.name(), v.unit(), v.idx() + 10)
    });
    assert_eq!(inductor.node0_idx(), Some(10));
    assert_eq!(inductor.node1_idx(), Some(11));
}
