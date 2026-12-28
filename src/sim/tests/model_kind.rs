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
/// **When** every element's DC stamp contributions and classification are read
/// **Then** no element stamps a companion (time/frequency-dependent)
/// contribution unless its `ModelKind` is reactive
///
/// **Characterization**
/// - The slice-3b replacement for the deleted runtime `validate_model_kind`
///   check (D-S3-1): the store stamps every family unconditionally, so the
///   coherence rule moved from a runtime rejection to a test. The invariant is
///   the guard - a family that stamps a companion must be classified reactive,
///   or an analysis would silently drop its contribution. The capacitor and
///   inductor exercise the companion-stamping side; the source, resistors and
///   diode the non-companion side.
///
/// Tags: [contract,models]
#[test]
fn test_model_kind_coherence() {
    let code = "V1 1 0 5\nR1 1 2 1k\nC1 2 0 1u\nL1 2 3 1m\nR2 3 0 1k\nD1 3 0 DM\n.model DM D (IS=1e-14)\n.ac dec 1 10 100\n";
    let simulation = SpiceFrontend::parse_spice_code(code).expect("parse");
    let dc = CompanionCoeffs::dc();

    // No element may stamp a companion contribution without being reactive.
    simulation.elements.iter().for_each(|element| {
        let stamps_companion = element.get_time_variant_stamps(None, &dc).is_some();
        assert!(
            !stamps_companion || element.model_kind().is_reactive(),
            "{} stamps a companion but is classified {:?}",
            element.name(),
            element.model_kind()
        );
    });

    // The reactive devices really do stamp a companion at DC, so the invariant
    // above is not vacuously true.
    let stamping = simulation
        .elements
        .iter()
        .filter(|element| element.get_time_variant_stamps(None, &dc).is_some())
        .count();
    assert!(stamping >= 2, "expected C1 and L1 to stamp a companion");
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
    assert_eq!(Elements::MODEL_KINDS.len(), 26);
    assert_eq!(kind_of("resistors"), Some(ModelKind::Linear));
    assert_eq!(kind_of("capacitors"), Some(ModelKind::LinearReactive));
    assert_eq!(kind_of("bjt1s"), Some(ModelKind::Nonlinear));
    assert_eq!(kind_of("diodes"), Some(ModelKind::NonlinearReactive));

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
