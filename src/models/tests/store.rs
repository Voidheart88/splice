//! Store tests: the per-family SoA device store.

use crate::models::{Element, Elements};
use crate::sim::integration::CompanionCoeffs;
use crate::sim::options::IntegrationMethodEnum;
use crate::spot::Numeric;

/// Resistor Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with resistors in different connection states (two
/// nodes, node0 grounded) collected into the store
/// **When** the family emits its constant triplets
/// **Then** they are exactly the bundles' `triples()`, concatenated in
/// family order.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path:
///   same entries, same per-element order.
///
/// Tags: [contract,models]
#[test]
fn resistor_store_stamps_match_bundle_stamps() {
    let deck = "\
V1 1 0 5
R1 1 2 1k
R2 2 0 2k
.op
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let store = Elements::from_elements(&simulation.elements);
    let mut triplets = Vec::new();
    store.resistors.constant_triplets(&mut triplets);

    let expected: Vec<_> = simulation
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Resistor(resistor) => Some(resistor.triples().as_slice().to_vec()),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(triplets, expected, "store stamps must match bundle stamps");
}

/// Store Collection Picks Only The Migrated Families
///
/// **Given** a mixed element slice (resistors, a diode, a source)
/// **When** the store is collected from it
/// **Then** the migrated families (resistors, diodes) enter their family
/// arrays in deck order; the source stays out.
///
/// Tags: [contract,models]
#[test]
fn store_collection_picks_only_migrated_families() {
    let deck = "\
V1 1 0 5
R1 1 2 1k
R2 2 0 2k
D1 2 0 DMOD
.model DMOD D (is=1e-14 n=1)
.op
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let store = Elements::from_elements(&simulation.elements);
    let mut triplets = Vec::new();
    store.resistors.constant_triplets(&mut triplets);
    // R1 (1 kOhm, 4 triplets) first, then R2 (2 kOhm, 1 diagonal) - deck order.
    assert_eq!(
        triplets.len(),
        5,
        "only the resistors migrate, in deck order"
    );
    assert_eq!(triplets.first().map(|(_, _, value)| *value), Some(1e-3));
    assert_eq!(triplets.last().map(|(_, _, value)| *value), Some(5e-4));

    // The diode also migrates: exactly one device, cathode grounded, so one
    // diagonal triplet and one history pair (stamp counts are value-
    // independent).
    let x_vec: Vec<Numeric> = (0..simulation.variables.len())
        .map(|idx| 0.1f64.mul_add(-(idx as f64), 0.6))
        .collect();
    let previous: Vec<Numeric> = vec![0.0; simulation.variables.len()];
    let mut diode_triplets = Vec::new();
    let mut diode_pairs = Vec::new();
    store.diodes.nonlinear_stamps(
        &x_vec,
        25.9e-3,
        &CompanionCoeffs::dc(),
        &previous,
        &mut diode_triplets,
        &mut diode_pairs,
    );
    assert_eq!(
        diode_triplets.len(),
        1,
        "the single diode enters the diode family"
    );
    assert_eq!(diode_pairs.len(), 1);
}

/// Diode Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with diodes in different connection states (two nodes,
/// cathode grounded) collected into the store
/// **When** the family and the bundles each emit their nonlinear stamps,
/// in DC and in a transient regime with junction capacitance
/// **Then** the entries are exactly equal, concatenated in family order.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path:
///   same entries, same per-element order, for both coefficient regimes.
///   The distinct node voltages catch any NodeRef index round-trip error.
///
/// Tags: [contract,models]
#[test]
fn diode_store_stamps_match_bundle_stamps() {
    let deck = "\
V1 1 0 5
R1 1 2 1k
D1 2 3 DMOD
D2 3 0 DMOD
.model DMOD D (is=1e-14 n=1 isr=1e-12 nr=2 cjo=2e-12 bv=100 ibv=1e-11)
.op
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    // Nodes 1, 2, 3 plus the V1 branch current.
    assert_eq!(simulation.variables.len(), 4);
    let store = Elements::from_elements(&simulation.elements);

    // Distinct node voltages: any NodeRef index round-trip error changes the
    // evaluated stamps.
    let x_vec: Vec<Numeric> = (0..simulation.variables.len())
        .map(|idx| 0.15f64.mul_add(idx as f64, 0.1))
        .collect();
    let previous: Vec<Numeric> = (0..simulation.variables.len())
        .map(|idx| 0.05 * idx as f64)
        .collect();
    let vt: Numeric = 25.9e-3;
    let regimes = [
        CompanionCoeffs::dc(),
        CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-6),
    ];
    regimes.iter().for_each(|coeffs| {
        let mut triplets = Vec::new();
        let mut pairs = Vec::new();
        store
            .diodes
            .nonlinear_stamps(&x_vec, vt, coeffs, &previous, &mut triplets, &mut pairs);

        let mut expected_triplets = Vec::new();
        let mut expected_pairs = Vec::new();
        simulation.elements.iter().for_each(|element| {
            if let Element::Diode(diode) = element {
                let (triple, pair) = diode.nonlinear_stamps(&x_vec, vt, coeffs, &previous);
                expected_triplets.extend_from_slice(triple.as_slice());
                expected_pairs.extend_from_slice(pair.as_slice());
            }
        });

        assert_eq!(triplets, expected_triplets, "store vs bundle triplets");
        assert_eq!(pairs, expected_pairs, "store vs bundle pairs");
    });
}
