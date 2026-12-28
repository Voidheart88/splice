//! Unit tests for the autotune analysis helpers.

use super::*;
use crate::models::diode::DiodeOptions;
use crate::models::mosfet::{Mos0Bundle, Mos0Options};
use crate::models::{
    CapacitorBundle, DiodeBundle, Element, Elements, InductorBundle, ResistorBundle, Unit, Variable,
};
use std::sync::Arc;

/// A node variable.
fn node(name: &str) -> Variable {
    Variable::new(Arc::from(name), Unit::Volt, 0)
}

/// An empty time-constant analysis.
fn empty_analysis() -> TimeConstantAnalysis {
    TimeConstantAnalysis {
        min_time_constant: None,
        max_time_constant: None,
        has_rc_circuits: false,
        has_rl_circuits: false,
    }
}

/// Circuit characteristics around a time-constant analysis.
fn characteristics(time_constants: TimeConstantAnalysis) -> CircuitCharacteristics {
    CircuitCharacteristics {
        time_constants,
        has_nonlinear_elements: false,
        has_capacitors: false,
        has_inductors: false,
        has_diodes: false,
        has_mosfets: false,
    }
}

/// [autotune] element analysis collects every supported family
///
/// **Given** a circuit with a 2 Ohm resistor, 3 F capacitor, 6 H inductor,
/// a diode and a MOSFET
/// **When** `analyze_circuit_elements` is called
/// **Then** every flag is set and the RC/RL time constants are 6 and 3
///
/// **Mutation coverage**
/// - `src/sim/autotune.rs` - `analyze_circuit_elements`
///   (kills the Element match-arm deletions and `delete !` on the
///   resistor-emptiness guard)
///
/// **Characterization**
/// - All element-family flags set; RC=6 and RL=3 checked exactly, including min/max.
///
/// Tags: [contract,simulation,numerical]
#[test]
fn element_analysis_sets_every_flag() {
    let elements = [
        Element::Resistor(ResistorBundle::new(
            Arc::from("R1"),
            Some(node("1")),
            Some(node("2")),
            2.0,
        )),
        Element::Capacitor(CapacitorBundle::new(
            Arc::from("C1"),
            Some(node("2")),
            None,
            3.0,
        )),
        Element::Inductor(InductorBundle::new(
            Arc::from("L1"),
            Some(node("1")),
            Some(node("2")),
            6.0,
        )),
        Element::Diode(DiodeBundle::new(
            Arc::from("D1"),
            Some(node("1")),
            None,
            Some(DiodeOptions::default()),
            None,
        )),
        Element::Mos0(Mos0Bundle::new(
            Arc::from("M1"),
            Some(node("1")),
            Some(node("2")),
            None,
            None,
            Some(Mos0Options::default()),
        )),
    ];
    // Slice 3c: autotune reads the store, so the test builds one from the
    // elements (push_element keeps the deck order the families expect).
    let mut store = Elements::default();
    elements
        .iter()
        .for_each(|element| store.push_element(element));
    let analysis = analyze_circuit_elements(&store);
    assert!(analysis.has_capacitors);
    assert!(analysis.has_inductors);
    assert!(analysis.has_diodes);
    assert!(analysis.has_mosfets);
    assert!(analysis.has_nonlinear_elements);
    assert!(analysis.time_constants.has_rc_circuits);
    assert!(analysis.time_constants.has_rl_circuits);
    // RC = 2*3 = 6, RL = 6/2 = 3
    assert_eq!(analysis.time_constants.min_time_constant, Some(3.0));
    assert_eq!(analysis.time_constants.max_time_constant, Some(6.0));
}

/// [autotune] RC and RL time constants use r*c and l/r
///
/// **Given** R=2, C=3 and R=4, L=8
/// **When** the RC and RL helpers run
/// **Then** the time constants are 6 and 2 and both flags are set
///
/// **Mutation coverage**
/// - `src/sim/autotune.rs` - `analyze_rc_time_constants`,
///   `analyze_rl_time_constants`
///   (kills the `*` and `/` arithmetic replacements)
///
/// **Characterization**
/// - RC uses r*c and RL uses l/r with exact expected values.
///
/// Tags: [contract,simulation,numerical]
#[test]
fn time_constants_use_product_and_ratio() {
    let mut rc = empty_analysis();
    analyze_rc_time_constants(&[2.0], &[3.0], &mut rc);
    assert!(rc.has_rc_circuits);
    assert_eq!(rc.min_time_constant, Some(6.0));
    assert_eq!(rc.max_time_constant, Some(6.0));

    let mut rl = empty_analysis();
    analyze_rl_time_constants(&[4.0], &[8.0], &mut rl);
    assert!(rl.has_rl_circuits);
    assert_eq!(rl.min_time_constant, Some(2.0));
    assert_eq!(rl.max_time_constant, Some(2.0));
}

/// [autotune] out-of-range time constants are filtered
///
/// **Given** time constants 1e-16, 1.0 and 1e4
/// **When** `update_time_constants` runs
/// **Then** only 1.0 is kept as both minimum and maximum
///
/// **Mutation coverage**
/// - `src/sim/autotune.rs` - `update_time_constants`
///   (kills the `>` and `<` comparison replacements on the bounds)
///
/// **Characterization**
/// - Out-of-range constants (1e-16, 1e4) are filtered, leaving 1.0 as both bounds.
///
/// Tags: [contract,simulation,boundary]
#[test]
fn update_time_constants_filters_bounds() {
    let mut analysis = empty_analysis();
    update_time_constants(&mut analysis, &[1e-16, 1.0, 1e4]);
    assert_eq!(analysis.min_time_constant, Some(1.0));
    assert_eq!(analysis.max_time_constant, Some(1.0));
}

/// [autotune] integration method suggestion follows the circuit
///
/// **Given** nonlinear, LC, capacitive-only, inductive-only and empty
/// circuits
/// **When** `suggest_integration_method` is called
/// **Then** nonlinear and inductive-only circuits get Backward Euler, and
/// any capacitive circuit gets Trapezoidal
///
/// **Mutation coverage**
/// - `src/sim/autotune.rs` - `suggest_integration_method`
///   (kills `&&` -> `||` on the LC check: inductive-only must stay
///   Backward Euler)
///
/// **Characterization**
/// - Five combinations pin the LC/inductive-only decision table.
///
/// Tags: [contract,simulation]
#[test]
fn integration_method_follows_circuit() {
    assert_eq!(
        suggest_integration_method(true, false, false),
        IntegrationMethodEnum::BackwardEuler
    );
    assert_eq!(
        suggest_integration_method(false, true, true),
        IntegrationMethodEnum::Trapezoidal
    );
    assert_eq!(
        suggest_integration_method(false, true, false),
        IntegrationMethodEnum::Trapezoidal
    );
    assert_eq!(
        suggest_integration_method(false, false, true),
        IntegrationMethodEnum::BackwardEuler
    );
    assert_eq!(
        suggest_integration_method(false, false, false),
        IntegrationMethodEnum::BackwardEuler
    );
}

/// [autotune] suggested timestep derives from the smallest time constant
///
/// **Given** a minimum time constant of 2e-6 s, then one of 1e-9 s
/// **When** `suggest_optimal_timestep` is called
/// **Then** it returns min/divisor, clamped to the 1e-12..1e-6 bounds
///
/// **Mutation coverage**
/// - `src/sim/autotune.rs` - `suggest_optimal_timestep`
///   (kills the `None` FnValue replacement and the `/` arithmetic
///   replacements)
///
/// **Characterization**
/// - Timestep is min/divisor, and a tiny constant clamps to the 1e-12 floor.
///
/// Tags: [contract,simulation,numerical]
#[test]
fn suggested_timestep_uses_min_time_constant() {
    let mut analysis = empty_analysis();
    analysis.min_time_constant = Some(2e-6);
    assert_eq!(
        suggest_optimal_timestep(&characteristics(analysis)),
        Some(2e-6 / AUTOTUNE_TIMESTEP_DIVISOR)
    );

    let mut tiny = empty_analysis();
    tiny.min_time_constant = Some(1e-11);
    assert_eq!(
        suggest_optimal_timestep(&characteristics(tiny)),
        Some(1e-12)
    );
}
