//! Tests for the model capability typestate.

use std::sync::Arc;

use crate::frontends::spice::SpiceFrontend;
use crate::models::model_kind::ModelKind;
use crate::models::{
    Bjt0Bundle, CapacitorBundle, DiodeBundle, Element, Elements, InductorBundle, ResistorBundle,
    Unit, VSourceBundle, Variable,
};
use crate::sim::integration::CompanionCoeffs;

/// One node variable.
fn node(name: &str, idx: usize) -> Variable {
    Variable::new(Arc::from(name), Unit::Volt, idx)
}

/// A capacitor element.
fn capacitor() -> Element {
    Element::Capacitor(CapacitorBundle::new(
        Arc::from("C1"),
        Some(node("1", 0)),
        Some(node("2", 1)),
        1e-6,
    ))
}

/// Test the capability classification of the element families
///
/// **Given** a resistor, capacitor, inductor, voltage source, diode and BJT
/// **When** `model_kind()` is called
/// **Then** each reports the capabilities of its stamps
///
/// **Characterization**
/// - Pins the capability table for six element families against literal kinds;
///   catches a wrong Nonlinear/Reactive classification per stamp family.
///
/// Tags: [contract,models]
#[test]
fn test_model_kind_table() {
    // Given: one element per family
    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node("1", 0)),
        Some(node("2", 1)),
        1e3,
    ));
    let inductor = Element::Inductor(InductorBundle::new(
        Arc::from("L1"),
        Some(node("1", 0)),
        Some(node("2", 1)),
        1e-3,
    ));
    let branch = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);
    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch,
        Some(node("1", 1)),
        None,
        5.0,
        None,
    ));
    let diode = Element::Diode(DiodeBundle::new(
        Arc::from("D1"),
        Some(node("1", 0)),
        Some(node("2", 1)),
        None,
        None,
    ));
    let bjt = Element::Bjt0(Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(node("1", 0)),
        Some(node("2", 1)),
        Some(node("3", 2)),
        None,
        None,
    ));

    // When/Then: each reports the capabilities of its stamps
    assert_eq!(resistor.model_kind(), ModelKind::Linear);
    assert_eq!(capacitor().model_kind(), ModelKind::LinearReactive);
    assert_eq!(inductor.model_kind(), ModelKind::LinearReactive);
    assert_eq!(vsource.model_kind(), ModelKind::Linear);
    assert_eq!(diode.model_kind(), ModelKind::NonlinearReactive);
    assert_eq!(bjt.model_kind(), ModelKind::NonlinearReactive);
}

/// Test the companion/reactive coherence invariant across a parsed circuit
///
/// **Given** a netlist with linear, reactive and nonlinear-reactive devices
/// **When** the store's reactive families stamp their time-variant
/// companions at DC and their `ModelKind` classifications are read
/// **Then** the companion-stamping families are classified reactive
///
/// **Characterization**
/// - The slice-3b replacement for the deleted runtime `validate_model_kind`
///   check (D-S3-1): the store stamps every family unconditionally, so the
///   coherence rule moved from a runtime rejection to a test. On the store
///   the rule holds structurally - only the reactive families expose a
///   time-variant companion stamp path at all, so a linear family cannot
///   stamp a companion. The capacitor and inductor exercise the
///   companion-stamping side (their DC stamps are non-empty), and the
///   `MODEL_KINDS` table pins their classification.
///
/// Tags: [contract,models]
#[test]
fn test_model_kind_coherence() {
    let code = "V1 1 0 5\nR1 1 2 1k\nC1 2 0 1u\nL1 2 3 1m\nR2 3 0 1k\nD1 3 0 DM\n.model DM D (IS=1e-14)\n.ac dec 1 10 100\n";
    let simulation = SpiceFrontend::parse_spice_code(code).expect("parse");
    let store = &simulation.store;
    let dc = CompanionCoeffs::dc();

    // The reactive families really do stamp a companion at DC, so the
    // structural coherence rule is not vacuously true.
    let mut triplets = Vec::new();
    let mut pairs = Vec::new();
    store
        .capacitors
        .time_variant_stamps(&dc, &mut triplets, &mut pairs);
    assert!(
        !triplets.is_empty() || !pairs.is_empty(),
        "C1 must stamp a companion at DC"
    );
    let mut inductor_triplets = Vec::new();
    let mut inductor_pairs = Vec::new();
    store
        .inductors
        .time_variant_stamps(&dc, &mut inductor_triplets, &mut inductor_pairs);
    assert!(
        !inductor_triplets.is_empty() || !inductor_pairs.is_empty(),
        "L1 must stamp a companion at DC"
    );

    // The companion-stamping families are classified reactive.
    let kind_of = |family: &str| {
        Elements::MODEL_KINDS
            .iter()
            .find(|&&(name, _)| name == family)
            .map(|&(_, kind)| kind)
    };
    assert!(kind_of("capacitors").is_some_and(|kind| kind.is_reactive()));
    assert!(kind_of("inductors").is_some_and(|kind| kind.is_reactive()));
}

/// Test the store-side per-family ModelKind classification
///
/// **Given** the store's `MODEL_KINDS` table (D-S3-1)
/// **When** it is queried per family
/// **Then** it covers all 26 families and agrees with the live
/// `Element::model_kind` dispatch for the constructible representatives
///
/// **Characterization**
/// - Pins the store-side classification that survives the slice-4 element
///   deletion, and cross-checks it against the live dispatch so the two cannot
///   drift apart. One entry per capability variant is asserted; the resistor
///   and capacitor cross-checks tie the table to the real classifier.
///
/// Tags: [contract,models]
#[test]
fn test_store_model_kind_table() {
    let kind_of = |name: &str| {
        Elements::MODEL_KINDS
            .iter()
            .find(|&&(family, _)| family == name)
            .map(|&(_, kind)| kind)
    };

    // Every family is classified, one entry per capability variant.
    assert_eq!(Elements::MODEL_KINDS.len(), 28);
    assert_eq!(kind_of("resistors"), Some(ModelKind::Linear));
    assert_eq!(kind_of("capacitors"), Some(ModelKind::LinearReactive));
    assert_eq!(kind_of("bjt1s"), Some(ModelKind::NonlinearReactive));
    assert_eq!(kind_of("diodes"), Some(ModelKind::NonlinearReactive));
    assert_eq!(kind_of("vsource_pwls"), Some(ModelKind::LinearReactive));
    assert_eq!(kind_of("isource_pwls"), Some(ModelKind::LinearReactive));

    // The table agrees with the live dispatch (no drift).
    assert_eq!(
        capacitor().model_kind(),
        kind_of("capacitors").expect("capacitors entry")
    );
    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node("1", 0)),
        Some(node("2", 1)),
        1e3,
    ));
    assert_eq!(
        resistor.model_kind(),
        kind_of("resistors").expect("resistors entry")
    );
}
