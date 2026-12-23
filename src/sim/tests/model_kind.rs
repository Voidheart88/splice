//! Tests for the model capability typestate.

use std::sync::Arc;

use crate::frontends::spice::SpiceFrontend;
use crate::models::model_kind::ModelKind;
use crate::models::{
    Bjt0Bundle, CapacitorBundle, DiodeBundle, Element, InductorBundle, ResistorBundle, Unit,
    Variable, VSourceBundle,
};
use crate::sim::{PreparedSimulation, Simulator, SimulatorError};
use crate::solver::FaerSolver;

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

/// Test that an incoherent classification is rejected
///
/// **Given** a capacitor, which stamps companion entries
/// **When** it is validated as `Linear` and as `LinearReactive`
/// **Then** the first is a `ModelKindMismatch` error and the second is accepted
///
/// **Characterization**
/// - Checks both sides of the validation rule: a reactive stamp rejected as
///   Linear and accepted as LinearReactive; catches a permissive or inverted check.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_validate_model_kind_rejects_missing_reactive() {
    // Given: a capacitor
    let capacitor = capacitor();

    // When: it is validated as Linear
    let rejected = Simulator::<FaerSolver>::validate_model_kind(&capacitor, ModelKind::Linear);
    // Then: the mismatch is reported
    assert!(
        matches!(rejected, Err(SimulatorError::ModelKindMismatch(_))),
        "expected a mismatch, got {rejected:?}"
    );

    // And: the correct classification is accepted
    assert!(
        Simulator::<FaerSolver>::validate_model_kind(&capacitor, ModelKind::LinearReactive)
            .is_ok()
    );
}

/// Test kind resolution fills the simulator vector
///
/// **Given** a netlist with a resistor, a capacitor and a diode
/// **When** the simulator is built
/// **Then** every element has its resolved kind
///
/// **Characterization**
/// - End-to-end parse-and-resolve check with a per-element kind vector; assumes
///   netlist element order (index 0..3), so it is coupled to frontend ordering.
///
/// Tags: [contract,pipeline,fragile]
#[test]
fn test_resolution_fills_kinds() {
    // Given: a mixed netlist
    let code = "V1 1 0 1\nR1 1 2 1k\nC1 2 0 1u\nD1 2 0 DM\n.model DM D (IS=1e-14)\n.ac dec 1 10 100\n";
    let simulation = SpiceFrontend::parse_spice_code(code).expect("parse");

    // When: the simulator is built
    let prepared = PreparedSimulation::try_from(simulation).expect("prepare");
    let simulator: Simulator<FaerSolver> = Simulator::try_from(prepared).expect("build");

    // Then: every element has its resolved kind
    assert_eq!(simulator.model_kinds.len(), simulator.elements.len());
    assert_eq!(simulator.model_kinds[0], ModelKind::Linear); // V1
    assert_eq!(simulator.model_kinds[1], ModelKind::Linear); // R1
    assert_eq!(simulator.model_kinds[2], ModelKind::LinearReactive); // C1
    assert_eq!(simulator.model_kinds[3], ModelKind::NonlinearReactive); // D1
}
