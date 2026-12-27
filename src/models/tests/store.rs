//! Store tests: the per-family SoA device store.

use crate::models::{Element, Elements};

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
/// **Then** only the resistors enter the store, in deck order.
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
}
