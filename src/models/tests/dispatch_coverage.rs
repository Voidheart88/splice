/// Tests for Element dispatch methods to kill missed mutants in src/models/mod.rs
///
/// These tests target specific match arms in various Element methods.
use std::sync::Arc;

use crate::models::controlled_sources::{CCCSOptions, CCVSOptions, VCCSOptions, VCVSOptions};
use crate::models::*;
use crate::sim::integration::CompanionCoeffs;
use crate::sim::options::IntegrationMethodEnum;
use crate::spot::Numeric;
use crate::spot::UT;

/// Backward Euler companion coefficients for a timestep.
fn be(delta_t: Numeric) -> CompanionCoeffs {
    CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, delta_t)
}

/// Second-order BDF companion coefficients for a timestep.
fn bdf2(delta_t: Numeric) -> CompanionCoeffs {
    CompanionCoeffs::for_method(&IntegrationMethodEnum::GearBdf { order: 2 }, delta_t)
}

/// Trapezoidal companion coefficients for a timestep.
fn tr(delta_t: Numeric) -> CompanionCoeffs {
    CompanionCoeffs::for_method(&IntegrationMethodEnum::Trapezoidal, delta_t)
}

// ============================================================================
// Unit Display Implementation Coverage
// ============================================================================

/// [Unit] Display of the volt unit
///
/// **Given** the `Unit::Volt` variant
/// **When** it is formatted with `Display`
/// **Then** the output is `"V"`
///
/// **Characterization**
/// - Display of Volt must be exactly "V".
///
/// Tags: [contract,models]
#[test]
fn test_unit_display_volt() {
    let unit = Unit::Volt;
    let display = format!("{}", unit);
    assert_eq!(display, "V");
}

/// [Unit] Display of the ampere unit
///
/// **Given** the `Unit::Ampere` variant
/// **When** it is formatted with `Display`
/// **Then** the output is `"A"`
///
/// **Characterization**
/// - Display of Ampere must be exactly "A".
///
/// Tags: [contract,models]
#[test]
fn test_unit_display_ampere() {
    let unit = Unit::Ampere;
    let display = format!("{}", unit);
    assert_eq!(display, "A");
}

/// [Unit] Display of the unitless variant
///
/// **Given** the `Unit::None` variant
/// **When** it is formatted with `Display`
/// **Then** the output is a single space
///
/// **Characterization**
/// - Display of the unitless variant is a single space (odd but documented).
///
/// Tags: [contract,models,boundary]
#[test]
fn test_unit_display_none() {
    let unit = Unit::None;
    let display = format!("{}", unit);
    assert_eq!(display, " ");
}

// ============================================================================
// get_time_variant_triples_trapezoidal() Coverage
// ============================================================================

/// [Element] Inductor contributes time-variant triples under trapezoidal integration
///
/// **Given** an inductor `L1` bridging nodes `n1` and `n2` with inductance 1e-3
/// **When** `get_time_variant_triples` is called with trapezoidal companion
///         coefficients for a 1e-6 s timestep
/// **Then** it returns `Some` triples
///
/// **Characterization**
/// - Only checks Some from dispatch, not the stamped values; catches a deleted arm.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_triples_trapezoidal_inductor() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let inductor = Element::Inductor(InductorBundle::new(
        Arc::from("L1"),
        Some(node0),
        Some(node1),
        1e-3,
    ));
    let delta_t = 1e-6;

    let triples = inductor.get_time_variant_triples(&tr(delta_t));
    assert!(triples.is_some());
}

/// [Element] Coupled inductors contribute time-variant triples under trapezoidal integration
///
/// **Given** a coupled-inductor pair `L1`/`L2` (k = 0.9) with node indices
///         (1, 2, 3, 4) and mutual inductance computed from 1e-3 H each
/// **When** `get_time_variant_triples` is called with trapezoidal companion
///         coefficients for a 1e-6 s timestep
/// **Then** it returns `Some` triples
///
/// **Characterization**
/// - Only checks Some from dispatch, not the stamped values; catches a deleted arm.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_triples_trapezoidal_coupled_inductors() {
    let mut coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 0.9);
    coupled.set_node_indices(Some(1), Some(2), Some(3), Some(4));
    coupled.calculate_mutual_inductance(1e-3, 1e-3);

    let coupled_inductors = Element::CoupledInductors(coupled);
    let delta_t = 1e-6;

    let triples = coupled_inductors.get_time_variant_triples(&tr(delta_t));
    assert!(triples.is_some());
}

/// [Element] Integrator contributes time-variant triples under trapezoidal integration
///
/// **Given** an integrator `INT1` from `vin` to `vout` with gain 1.0 and
///         initial output 0.0
/// **When** `get_time_variant_triples` is called with trapezoidal companion
///         coefficients for a 1e-6 s timestep
/// **Then** it returns `Some` triples
///
/// **Characterization**
/// - Only checks Some from dispatch, not the stamped values; catches a deleted arm.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_triples_trapezoidal_integrator() {
    let input = Variable::new(Arc::from("vin"), Unit::Volt, 1);
    let output = Variable::new(Arc::from("vout"), Unit::Volt, 2);
    let integrator = Element::Integrator(IntegratorBundle::new(
        Arc::from("INT1"),
        Some(input),
        Some(output),
        1.0,
        0.0,
    ));
    let delta_t = 1e-6;

    let triples = integrator.get_time_variant_triples(&tr(delta_t));
    assert!(triples.is_some());
}

// ============================================================================
// get_time_variant_pairs() Coverage
// ============================================================================

/// [Element] Pulsed voltage source contributes pairs under backward Euler
///
/// **Given** a pulse voltage source `V1` across `n1`/`n2` (0 V to 5 V,
///         1e-6 s rise/fall, 5e-6 s width, 10e-6 s period)
/// **When** `get_time_variant_pairs` is called with a previous value of 0.0
///         and backward Euler companion coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some from dispatch, not the pair values; catches a deleted arm.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_vsource_pulse() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let branch = Variable::new(Arc::from("Iv1"), Unit::Ampere, 3);
    let vsource_pulse = Element::VSourcePulse(
        VSourcePulseBundle::builder(Arc::from("V1"), branch)
            .nodes(Some(node0), Some(node1))
            .initial_value(0.0)
            .pulsed_value(5.0)
            .delay_time(0.0)
            .rise_time(1e-6)
            .fall_time(1e-6)
            .pulse_width(5e-6)
            .period(10e-6)
            .build(),
    );
    let delta_t = 1e-6;

    let pairs = vsource_pulse.get_time_variant_pairs(Some(&0.0), &be(delta_t));
    assert!(pairs.is_some());
}

/// [Element] Sinusoidal current source contributes pairs under backward Euler
///
/// **Given** a sine current source `I1` across `n1`/`n2` (1 A amplitude,
///         1 kHz, zero offset and phase)
/// **When** `get_time_variant_pairs` is called with a previous value of 0.0
///         and backward Euler companion coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some from dispatch, not the pair values; catches a deleted arm.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_isource_sin() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let isource_sin = Element::ISourceSin(
        ISourceSinBundle::builder(Arc::from("I1"))
            .nodes(Some(node0), Some(node1))
            .dc_offset(0.0)
            .amplitude(1.0)
            .frequency(1000.0)
            .phase(0.0)
            .build(),
    );
    let delta_t = 1e-6;

    let pairs = isource_sin.get_time_variant_pairs(Some(&0.0), &be(delta_t));
    assert!(pairs.is_some());
}

/// [Element] Step current source contributes pairs under backward Euler
///
/// **Given** a step current source `I1` across `n1`/`n2` (5 A final value,
///         zero initial value and step time)
/// **When** `get_time_variant_pairs` is called with a previous value of 0.0
///         and backward Euler companion coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some from dispatch, not the pair values; catches a deleted arm.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_isource_step() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let isource_step = Element::ISourceStep(ISourceStepBundle::new(
        Arc::from("I1"),
        Some(node0),
        Some(node1),
        5.0,
        0.0,
        0.0,
    ));
    let delta_t = 1e-6;

    let pairs = isource_step.get_time_variant_pairs(Some(&0.0), &be(delta_t));
    assert!(pairs.is_some());
}

/// [Element] Pulsed current source contributes pairs under backward Euler
///
/// **Given** a pulse current source `I1` across `n1`/`n2` (0 A to 5 A,
///         1e-6 s rise/fall, 5e-6 s width, 10e-6 s period)
/// **When** `get_time_variant_pairs` is called with a previous value of 0.0
///         and backward Euler companion coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some from dispatch, not the pair values; catches a deleted arm.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_isource_pulse() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let isource_pulse = Element::ISourcePulse(
        ISourcePulseBundle::builder(Arc::from("I1"))
            .nodes(Some(node0), Some(node1))
            .initial_value(0.0)
            .pulsed_value(5.0)
            .delay_time(0.0)
            .rise_time(1e-6)
            .fall_time(1e-6)
            .pulse_width(5e-6)
            .period(10e-6)
            .build(),
    );
    let delta_t = 1e-6;

    let pairs = isource_pulse.get_time_variant_pairs(Some(&0.0), &be(delta_t));
    assert!(pairs.is_some());
}

/// [Element] Coupled inductors contribute pairs under backward Euler
///
/// **Given** a coupled-inductor pair `L1`/`L2` (k = 0.9) with node indices
///         (1, 2, 3, 4) and mutual inductance computed from 1e-3 H each
/// **When** `get_time_variant_pairs` is called with no previous value and
///         backward Euler companion coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some from dispatch, not the pair values; catches a deleted arm.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_coupled_inductors() {
    let mut coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 0.9);
    coupled.set_node_indices(Some(1), Some(2), Some(3), Some(4));
    coupled.calculate_mutual_inductance(1e-3, 1e-3);

    let coupled_inductors = Element::CoupledInductors(coupled);
    let delta_t = 1e-6;

    let pairs = coupled_inductors.get_time_variant_pairs(None, &be(delta_t));
    assert!(pairs.is_some());
}

/// [Element] VCVS has no time-variant pairs
///
/// **Given** a VCVS `E1` with gain 10 and no node connections
/// **When** `get_time_variant_pairs` is called with backward Euler companion
///         coefficients
/// **Then** it returns `None`
///
/// **Characterization**
/// - VCVS must not contribute time-variant pairs.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_time_variant_pairs_vcvs_returns_none() {
    let branch = Variable::new(Arc::from("Ie1"), Unit::Ampere, 1);
    let vcvs = Element::VCVS(VCVSBundle::new(
        Arc::from("E1"),
        branch,
        None,
        None,
        None,
        None,
        Some(VCVSOptions { gain: 10.0 }),
    ));
    let delta_t = 1e-6;

    let pairs = vcvs.get_time_variant_pairs(None, &be(delta_t));
    assert!(pairs.is_none());
}

/// [Element] VCCS has no time-variant pairs
///
/// **Given** a VCCS `G1` with transconductance 0.5 and no node connections
/// **When** `get_time_variant_pairs` is called with backward Euler companion
///         coefficients
/// **Then** it returns `None`
///
/// **Characterization**
/// - VCCS must not contribute time-variant pairs.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_time_variant_pairs_vccs_returns_none() {
    let vccs = Element::VCCS(VCCSBundle::new(
        Arc::from("G1"),
        None,
        None,
        None,
        None,
        Some(VCCSOptions {
            transconductance: 0.5,
        }),
    ));
    let delta_t = 1e-6;

    let pairs = vccs.get_time_variant_pairs(None, &be(delta_t));
    assert!(pairs.is_none());
}

/// [Element] CCCS has no time-variant pairs
///
/// **Given** a CCCS `F1` with gain 3 and no node connections
/// **When** `get_time_variant_pairs` is called with backward Euler companion
///         coefficients
/// **Then** it returns `None`
///
/// **Characterization**
/// - CCCS must not contribute time-variant pairs.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_time_variant_pairs_cccs_returns_none() {
    let cccs = Element::CCCS(CCCSBundle::new(
        Arc::from("F1"),
        None,
        None,
        None,
        Some(CCCSOptions { gain: 3.0 }),
    ));
    let delta_t = 1e-6;

    let pairs = cccs.get_time_variant_pairs(None, &be(delta_t));
    assert!(pairs.is_none());
}

/// [Element] CCVS has no time-variant pairs
///
/// **Given** a CCVS `H1` with gain 100, a branch variable `H1#branch` and no
///         node connections
/// **When** `get_time_variant_pairs` is called with backward Euler companion
///         coefficients
/// **Then** it returns `None`
///
/// **Characterization**
/// - CCVS must not contribute time-variant pairs.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_time_variant_pairs_ccvs_returns_none() {
    let ccvs = Element::CCVS(CCVSBundle::new(
        Arc::from("H1"),
        Variable::new(Arc::from("H1#branch"), Unit::Ampere, 10),
        None,
        None,
        None,
        Some(CCVSOptions { gain: 100.0 }),
    ));
    let delta_t = 1e-6;

    let pairs = ccvs.get_time_variant_pairs(None, &be(delta_t));
    assert!(pairs.is_none());
}

// ============================================================================
// get_time_variant_pairs_bdf() Coverage
// ============================================================================

/// [Element] Sinusoidal voltage source contributes pairs under BDF2
///
/// **Given** a sine voltage source `V1` across `n1`/`n2` (5 V amplitude,
///         1 kHz, zero offset and phase)
/// **When** `get_time_variant_pairs` is called with a previous value of 0.0
///         and second-order BDF companion coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some under BDF2, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_bdf_vsource_sin() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let branch = Variable::new(Arc::from("Iv1"), Unit::Ampere, 3);
    let vsource_sin = Element::VSourceSin(
        VSourceSinBundle::builder(Arc::from("V1"), branch)
            .nodes(Some(node0), Some(node1))
            .dc_offset(0.0)
            .amplitude(5.0)
            .frequency(1000.0)
            .phase(0.0)
            .build(),
    );
    let delta_t = 1e-6;

    let pairs = vsource_sin.get_time_variant_pairs(Some(&0.0), &bdf2(delta_t));
    assert!(pairs.is_some());
}

/// [Element] Pulsed voltage source contributes pairs under BDF2
///
/// **Given** a pulse voltage source `V1` across `n1`/`n2` (0 V to 5 V,
///         1e-6 s rise/fall, 5e-6 s width, 10e-6 s period)
/// **When** `get_time_variant_pairs` is called with a previous value of 0.0
///         and second-order BDF companion coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some under BDF2, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_bdf_vsource_pulse() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let branch = Variable::new(Arc::from("Iv1"), Unit::Ampere, 3);
    let vsource_pulse = Element::VSourcePulse(
        VSourcePulseBundle::builder(Arc::from("V1"), branch)
            .nodes(Some(node0), Some(node1))
            .initial_value(0.0)
            .pulsed_value(5.0)
            .delay_time(0.0)
            .rise_time(1e-6)
            .fall_time(1e-6)
            .pulse_width(5e-6)
            .period(10e-6)
            .build(),
    );
    let delta_t = 1e-6;

    let pairs = vsource_pulse.get_time_variant_pairs(Some(&0.0), &bdf2(delta_t));
    assert!(pairs.is_some());
}

/// [Element] Sinusoidal current source contributes pairs under BDF2
///
/// **Given** a sine current source `I1` across `n1`/`n2` (1 A amplitude,
///         1 kHz, zero offset and phase)
/// **When** `get_time_variant_pairs` is called with a previous value of 0.0
///         and second-order BDF companion coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some under BDF2, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_bdf_isource_sin() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let isource_sin = Element::ISourceSin(
        ISourceSinBundle::builder(Arc::from("I1"))
            .nodes(Some(node0), Some(node1))
            .dc_offset(0.0)
            .amplitude(1.0)
            .frequency(1000.0)
            .phase(0.0)
            .build(),
    );
    let delta_t = 1e-6;

    let pairs = isource_sin.get_time_variant_pairs(Some(&0.0), &bdf2(delta_t));
    assert!(pairs.is_some());
}

/// [Element] Step current source contributes pairs under BDF2
///
/// **Given** a step current source `I1` across `n1`/`n2` (5 A final value,
///         zero initial value and step time)
/// **When** `get_time_variant_pairs` is called with a previous value of 0.0
///         and second-order BDF companion coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some under BDF2, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_bdf_isource_step() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let isource_step = Element::ISourceStep(ISourceStepBundle::new(
        Arc::from("I1"),
        Some(node0),
        Some(node1),
        5.0,
        0.0,
        0.0,
    ));
    let delta_t = 1e-6;

    let pairs = isource_step.get_time_variant_pairs(Some(&0.0), &bdf2(delta_t));
    assert!(pairs.is_some());
}

/// [Element] Pulsed current source contributes pairs under BDF2
///
/// **Given** a pulse current source `I1` across `n1`/`n2` (0 A to 5 A,
///         1e-6 s rise/fall, 5e-6 s width, 10e-6 s period)
/// **When** `get_time_variant_pairs` is called with a previous value of 0.0
///         and second-order BDF companion coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some under BDF2, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_bdf_isource_pulse() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let isource_pulse = Element::ISourcePulse(
        ISourcePulseBundle::builder(Arc::from("I1"))
            .nodes(Some(node0), Some(node1))
            .initial_value(0.0)
            .pulsed_value(5.0)
            .delay_time(0.0)
            .rise_time(1e-6)
            .fall_time(1e-6)
            .pulse_width(5e-6)
            .period(10e-6)
            .build(),
    );
    let delta_t = 1e-6;

    let pairs = isource_pulse.get_time_variant_pairs(Some(&0.0), &bdf2(delta_t));
    assert!(pairs.is_some());
}

/// [Element] Inductor contributes pairs under BDF2
///
/// **Given** an inductor `L1` bridging nodes `n1` and `n2` with inductance 1e-3
/// **When** `get_time_variant_pairs` is called with no previous value and
///         second-order BDF companion coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some under BDF2, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_bdf_inductor() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let inductor = Element::Inductor(InductorBundle::new(
        Arc::from("L1"),
        Some(node0),
        Some(node1),
        1e-3,
    ));
    let delta_t = 1e-6;

    let pairs = inductor.get_time_variant_pairs(None, &bdf2(delta_t));
    assert!(pairs.is_some());
}

/// [Element] Coupled inductors contribute pairs under BDF2
///
/// **Given** a coupled-inductor pair `L1`/`L2` (k = 0.9) with node indices
///         (1, 2, 3, 4) and mutual inductance computed from 1e-3 H each
/// **When** `get_time_variant_pairs` is called with no previous value and
///         second-order BDF companion coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some under BDF2, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_bdf_coupled_inductors() {
    let mut coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 0.9);
    coupled.set_node_indices(Some(1), Some(2), Some(3), Some(4));
    coupled.calculate_mutual_inductance(1e-3, 1e-3);

    let coupled_inductors = Element::CoupledInductors(coupled);
    let delta_t = 1e-6;

    let pairs = coupled_inductors.get_time_variant_pairs(None, &bdf2(delta_t));
    assert!(pairs.is_some());
}

/// [Element] VCVS has no time-variant pairs under BDF2
///
/// **Given** a VCVS `E1` with gain 10 and no node connections
/// **When** `get_time_variant_pairs` is called with second-order BDF
///         companion coefficients
/// **Then** it returns `None`
///
/// **Characterization**
/// - VCVS must not contribute time-variant pairs under BDF2.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_time_variant_pairs_bdf_vcvs_returns_none() {
    let branch = Variable::new(Arc::from("Ie1"), Unit::Ampere, 1);
    let vcvs = Element::VCVS(VCVSBundle::new(
        Arc::from("E1"),
        branch,
        None,
        None,
        None,
        None,
        Some(VCVSOptions { gain: 10.0 }),
    ));
    let delta_t = 1e-6;

    let pairs = vcvs.get_time_variant_pairs(None, &bdf2(delta_t));
    assert!(pairs.is_none());
}

/// [Element] VCCS has no time-variant pairs under BDF2
///
/// **Given** a VCCS `G1` with transconductance 0.5 and no node connections
/// **When** `get_time_variant_pairs` is called with second-order BDF
///         companion coefficients
/// **Then** it returns `None`
///
/// **Characterization**
/// - VCCS must not contribute time-variant pairs under BDF2.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_time_variant_pairs_bdf_vccs_returns_none() {
    let vccs = Element::VCCS(VCCSBundle::new(
        Arc::from("G1"),
        None,
        None,
        None,
        None,
        Some(VCCSOptions {
            transconductance: 0.5,
        }),
    ));
    let delta_t = 1e-6;

    let pairs = vccs.get_time_variant_pairs(None, &bdf2(delta_t));
    assert!(pairs.is_none());
}

/// [Element] CCCS has no time-variant pairs under BDF2
///
/// **Given** a CCCS `F1` with gain 3 and no node connections
/// **When** `get_time_variant_pairs` is called with second-order BDF
///         companion coefficients
/// **Then** it returns `None`
///
/// **Characterization**
/// - CCCS must not contribute time-variant pairs under BDF2.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_time_variant_pairs_bdf_cccs_returns_none() {
    let cccs = Element::CCCS(CCCSBundle::new(
        Arc::from("F1"),
        None,
        None,
        None,
        Some(CCCSOptions { gain: 3.0 }),
    ));
    let delta_t = 1e-6;

    let pairs = cccs.get_time_variant_pairs(None, &bdf2(delta_t));
    assert!(pairs.is_none());
}

/// [Element] CCVS has no time-variant pairs under BDF2
///
/// **Given** a CCVS `H1` with gain 100, a branch variable `H1#branch` and no
///         node connections
/// **When** `get_time_variant_pairs` is called with second-order BDF
///         companion coefficients
/// **Then** it returns `None`
///
/// **Characterization**
/// - CCVS must not contribute time-variant pairs under BDF2.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_time_variant_pairs_bdf_ccvs_returns_none() {
    let ccvs = Element::CCVS(CCVSBundle::new(
        Arc::from("H1"),
        Variable::new(Arc::from("H1#branch"), Unit::Ampere, 10),
        None,
        None,
        None,
        Some(CCVSOptions { gain: 100.0 }),
    ));
    let delta_t = 1e-6;

    let pairs = ccvs.get_time_variant_pairs(None, &bdf2(delta_t));
    assert!(pairs.is_none());
}

// ============================================================================
// get_time_variant_pairs_trapezoidal() Coverage
// ============================================================================

/// [Element] Capacitor contributes pairs under trapezoidal integration
///
/// **Given** a capacitor `C1` bridging nodes `n1` and `n2` with capacitance 1e-6
/// **When** `get_time_variant_pairs` is called with trapezoidal companion
///         coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some under trapezoidal, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_trapezoidal_returns_some() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let capacitor = Element::Capacitor(CapacitorBundle::new(
        Arc::from("C1"),
        Some(node0),
        Some(node1),
        1e-6,
    ));
    let delta_t = 1e-6;

    let pairs = capacitor.get_time_variant_pairs(None, &tr(delta_t));
    assert!(pairs.is_some());
}

/// [Element] Sinusoidal voltage source contributes pairs under trapezoidal integration
///
/// **Given** a sine voltage source `V1` across `n1`/`n2` (5 V amplitude,
///         1 kHz, zero offset and phase)
/// **When** `get_time_variant_pairs` is called with a previous value of 0.0
///         and trapezoidal companion coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some under trapezoidal, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_trapezoidal_vsource_sin() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let branch = Variable::new(Arc::from("Iv1"), Unit::Ampere, 3);
    let vsource_sin = Element::VSourceSin(
        VSourceSinBundle::builder(Arc::from("V1"), branch)
            .nodes(Some(node0), Some(node1))
            .dc_offset(0.0)
            .amplitude(5.0)
            .frequency(1000.0)
            .phase(0.0)
            .build(),
    );
    let delta_t = 1e-6;

    let pairs = vsource_sin.get_time_variant_pairs(Some(&0.0), &tr(delta_t));
    assert!(pairs.is_some());
}

/// [Element] Step voltage source contributes pairs under trapezoidal integration
///
/// **Given** a step voltage source `V1` across `n1`/`n2` (5 V final value,
///         zero initial value and step time)
/// **When** `get_time_variant_pairs` is called with a previous value of 0.0
///         and trapezoidal companion coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some under trapezoidal, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_trapezoidal_vsource_step() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let branch = Variable::new(Arc::from("Iv1"), Unit::Ampere, 3);
    let vsource_step = Element::VSourceStep(
        VSourceStepBundle::builder(Arc::from("V1"), branch)
            .nodes(Some(node0), Some(node1))
            .initial_value(0.0)
            .final_value(5.0)
            .step_time(0.0)
            .build(),
    );
    let delta_t = 1e-6;

    let pairs = vsource_step.get_time_variant_pairs(Some(&0.0), &tr(delta_t));
    assert!(pairs.is_some());
}

/// [Element] Pulsed voltage source contributes pairs under trapezoidal integration
///
/// **Given** a pulse voltage source `V1` across `n1`/`n2` (0 V to 5 V,
///         1e-6 s rise/fall, 5e-6 s width, 10e-6 s period)
/// **When** `get_time_variant_pairs` is called with a previous value of 0.0
///         and trapezoidal companion coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some under trapezoidal, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_trapezoidal_vsource_pulse() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let branch = Variable::new(Arc::from("Iv1"), Unit::Ampere, 3);
    let vsource_pulse = Element::VSourcePulse(
        VSourcePulseBundle::builder(Arc::from("V1"), branch)
            .nodes(Some(node0), Some(node1))
            .initial_value(0.0)
            .pulsed_value(5.0)
            .delay_time(0.0)
            .rise_time(1e-6)
            .fall_time(1e-6)
            .pulse_width(5e-6)
            .period(10e-6)
            .build(),
    );
    let delta_t = 1e-6;

    let pairs = vsource_pulse.get_time_variant_pairs(Some(&0.0), &tr(delta_t));
    assert!(pairs.is_some());
}

/// [Element] Sinusoidal current source contributes pairs under trapezoidal integration
///
/// **Given** a sine current source `I1` across `n1`/`n2` (1 A amplitude,
///         1 kHz, zero offset and phase)
/// **When** `get_time_variant_pairs` is called with a previous value of 0.0
///         and trapezoidal companion coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some under trapezoidal, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_trapezoidal_isource_sin() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let isource_sin = Element::ISourceSin(
        ISourceSinBundle::builder(Arc::from("I1"))
            .nodes(Some(node0), Some(node1))
            .dc_offset(0.0)
            .amplitude(1.0)
            .frequency(1000.0)
            .phase(0.0)
            .build(),
    );
    let delta_t = 1e-6;

    let pairs = isource_sin.get_time_variant_pairs(Some(&0.0), &tr(delta_t));
    assert!(pairs.is_some());
}

/// [Element] Step current source contributes pairs under trapezoidal integration
///
/// **Given** a step current source `I1` across `n1`/`n2` (5 A final value,
///         zero initial value and step time)
/// **When** `get_time_variant_pairs` is called with a previous value of 0.0
///         and trapezoidal companion coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some under trapezoidal, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_trapezoidal_isource_step() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let isource_step = Element::ISourceStep(ISourceStepBundle::new(
        Arc::from("I1"),
        Some(node0),
        Some(node1),
        5.0,
        0.0,
        0.0,
    ));
    let delta_t = 1e-6;

    let pairs = isource_step.get_time_variant_pairs(Some(&0.0), &tr(delta_t));
    assert!(pairs.is_some());
}

/// [Element] Pulsed current source contributes pairs under trapezoidal integration
///
/// **Given** a pulse current source `I1` across `n1`/`n2` (0 A to 5 A,
///         1e-6 s rise/fall, 5e-6 s width, 10e-6 s period)
/// **When** `get_time_variant_pairs` is called with a previous value of 0.0
///         and trapezoidal companion coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some under trapezoidal, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_trapezoidal_isource_pulse() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let isource_pulse = Element::ISourcePulse(
        ISourcePulseBundle::builder(Arc::from("I1"))
            .nodes(Some(node0), Some(node1))
            .initial_value(0.0)
            .pulsed_value(5.0)
            .delay_time(0.0)
            .rise_time(1e-6)
            .fall_time(1e-6)
            .pulse_width(5e-6)
            .period(10e-6)
            .build(),
    );
    let delta_t = 1e-6;

    let pairs = isource_pulse.get_time_variant_pairs(Some(&0.0), &tr(delta_t));
    assert!(pairs.is_some());
}

/// [Element] Capacitor contributes pairs under trapezoidal integration
///
/// **Given** a capacitor `C1` bridging nodes `n1` and `n2` with capacitance 1e-6
/// **When** `get_time_variant_pairs` is called with trapezoidal companion
///         coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some under trapezoidal, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_trapezoidal_capacitor() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let capacitor = Element::Capacitor(CapacitorBundle::new(
        Arc::from("C1"),
        Some(node0),
        Some(node1),
        1e-6,
    ));
    let delta_t = 1e-6;

    let pairs = capacitor.get_time_variant_pairs(None, &tr(delta_t));
    assert!(pairs.is_some());
}

/// [Element] Inductor contributes pairs under trapezoidal integration
///
/// **Given** an inductor `L1` bridging nodes `n1` and `n2` with inductance 1e-3
/// **When** `get_time_variant_pairs` is called with trapezoidal companion
///         coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some under trapezoidal, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_trapezoidal_inductor() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let inductor = Element::Inductor(InductorBundle::new(
        Arc::from("L1"),
        Some(node0),
        Some(node1),
        1e-3,
    ));
    let delta_t = 1e-6;

    let pairs = inductor.get_time_variant_pairs(None, &tr(delta_t));
    assert!(pairs.is_some());
}

/// [Element] Coupled inductors contribute pairs under trapezoidal integration
///
/// **Given** a coupled-inductor pair `L1`/`L2` (k = 0.9) with node indices
///         (1, 2, 3, 4) and mutual inductance computed from 1e-3 H each
/// **When** `get_time_variant_pairs` is called with no previous value and
///         trapezoidal companion coefficients
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some under trapezoidal, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_time_variant_pairs_trapezoidal_coupled_inductors() {
    let mut coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 0.9);
    coupled.set_node_indices(Some(1), Some(2), Some(3), Some(4));
    coupled.calculate_mutual_inductance(1e-3, 1e-3);

    let coupled_inductors = Element::CoupledInductors(coupled);
    let delta_t = 1e-6;

    let pairs = coupled_inductors.get_time_variant_pairs(None, &tr(delta_t));
    assert!(pairs.is_some());
}

/// [Element] VCVS has no time-variant pairs under trapezoidal integration
///
/// **Given** a VCVS `E1` with gain 10 and no node connections
/// **When** `get_time_variant_pairs` is called with trapezoidal companion
///         coefficients
/// **Then** it returns `None`
///
/// **Characterization**
/// - VCVS must not contribute pairs under trapezoidal.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_time_variant_pairs_trapezoidal_vcvs_returns_none() {
    let branch = Variable::new(Arc::from("Ie1"), Unit::Ampere, 1);
    let vcvs = Element::VCVS(VCVSBundle::new(
        Arc::from("E1"),
        branch,
        None,
        None,
        None,
        None,
        Some(VCVSOptions { gain: 10.0 }),
    ));
    let delta_t = 1e-6;

    let pairs = vcvs.get_time_variant_pairs(None, &tr(delta_t));
    assert!(pairs.is_none());
}

/// [Element] VCCS has no time-variant pairs under trapezoidal integration
///
/// **Given** a VCCS `G1` with transconductance 0.5 and no node connections
/// **When** `get_time_variant_pairs` is called with trapezoidal companion
///         coefficients
/// **Then** it returns `None`
///
/// **Characterization**
/// - VCCS must not contribute pairs under trapezoidal.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_time_variant_pairs_trapezoidal_vccs_returns_none() {
    let vccs = Element::VCCS(VCCSBundle::new(
        Arc::from("G1"),
        None,
        None,
        None,
        None,
        Some(VCCSOptions {
            transconductance: 0.5,
        }),
    ));
    let delta_t = 1e-6;

    let pairs = vccs.get_time_variant_pairs(None, &tr(delta_t));
    assert!(pairs.is_none());
}

/// [Element] CCCS has no time-variant pairs under trapezoidal integration
///
/// **Given** a CCCS `F1` with gain 3 and no node connections
/// **When** `get_time_variant_pairs` is called with trapezoidal companion
///         coefficients
/// **Then** it returns `None`
///
/// **Characterization**
/// - CCCS must not contribute pairs under trapezoidal.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_time_variant_pairs_trapezoidal_cccs_returns_none() {
    let cccs = Element::CCCS(CCCSBundle::new(
        Arc::from("F1"),
        None,
        None,
        None,
        Some(CCCSOptions { gain: 3.0 }),
    ));
    let delta_t = 1e-6;

    let pairs = cccs.get_time_variant_pairs(None, &tr(delta_t));
    assert!(pairs.is_none());
}

/// [Element] CCVS has no time-variant pairs under trapezoidal integration
///
/// **Given** a CCVS `H1` with gain 100, a branch variable `H1#branch` and no
///         node connections
/// **When** `get_time_variant_pairs` is called with trapezoidal companion
///         coefficients
/// **Then** it returns `None`
///
/// **Characterization**
/// - CCVS must not contribute pairs under trapezoidal.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_time_variant_pairs_trapezoidal_ccvs_returns_none() {
    let ccvs = Element::CCVS(CCVSBundle::new(
        Arc::from("H1"),
        Variable::new(Arc::from("H1#branch"), Unit::Ampere, 10),
        None,
        None,
        None,
        Some(CCVSOptions { gain: 100.0 }),
    ));
    let delta_t = 1e-6;

    let pairs = ccvs.get_time_variant_pairs(None, &tr(delta_t));
    assert!(pairs.is_none());
}

// ============================================================================
// get_nonlinear_triples() Coverage
// ============================================================================

/// [Element] Diode contributes nonlinear triples
///
/// **Given** a diode `D1` across `n1`/`n2` and a solution vector with 0.7 V
///         at index 2
/// **When** `get_nonlinear_triples` is called with the thermal voltage `UT`
/// **Then** it returns `Some` triples
///
/// **Characterization**
/// - Only checks Some from dispatch, not the triple values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_nonlinear_triples_diode() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let diode = Element::Diode(DiodeBundle::new(
        Arc::from("D1"),
        Some(node0),
        Some(node1),
        None,
        None, // model_name
    ));
    // x_vec needs to be sized for indices 1 and 2 (index 0 unused)
    let x_vec: Vec<Numeric> = vec![0.0, 0.0, 0.7];

    let triples = diode.get_nonlinear_triples(&x_vec, UT);
    assert!(triples.is_some());
}

/// [Element] MOSFET contributes nonlinear triples
///
/// **Given** a MOSFET `M1` with drain/gate/source on nodes 1/2/3 and a
///         solution vector with 5 V on the drain, 3 V on the gate and 0 V on
///         the source
/// **When** `get_nonlinear_triples` is called with the thermal voltage `UT`
/// **Then** it returns `Some` triples
///
/// **Characterization**
/// - Only checks Some from dispatch, not the triple values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_nonlinear_triples_mos0() {
    let drain = Variable::new(Arc::from("d"), Unit::Volt, 1);
    let gate = Variable::new(Arc::from("g"), Unit::Volt, 2);
    let source = Variable::new(Arc::from("s"), Unit::Volt, 3);
    let mos = Element::Mos0(Mos0Bundle::new(
        Arc::from("M1"),
        Some(drain),
        Some(gate),
        Some(source),
        None,
        None,
    ));
    let x_vec: Vec<Numeric> = vec![0.0, 5.0, 3.0, 0.0];

    let triples = mos.get_nonlinear_triples(&x_vec, UT);
    assert!(triples.is_some());
}

/// [Element] BJT contributes nonlinear triples
///
/// **Given** a BJT `Q1` with collector/base/emitter on nodes 1/2/3 and a
///         solution vector with 5 V on the collector, 0.7 V on the base and
///         0 V on the emitter
/// **When** `get_nonlinear_triples` is called with the thermal voltage `UT`
/// **Then** it returns `Some` triples
///
/// **Characterization**
/// - Only checks Some from dispatch, not the triple values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_nonlinear_triples_bjt1() {
    let collector = Variable::new(Arc::from("c"), Unit::Volt, 1);
    let base = Variable::new(Arc::from("b"), Unit::Volt, 2);
    let emitter = Variable::new(Arc::from("e"), Unit::Volt, 3);
    let bjt = Element::Bjt1(Bjt1Bundle::new(
        Arc::from("Q1"),
        Some(collector),
        Some(base),
        Some(emitter),
        None,
    ));
    let x_vec: Vec<Numeric> = vec![0.0, 5.0, 0.7, 0.0];

    let triples = bjt.get_nonlinear_triples(&x_vec, UT);
    assert!(triples.is_some());
}

/// [Element] VCVS has no nonlinear triples
///
/// **Given** a VCVS `E1` with gain 10 and no node connections
/// **When** `get_nonlinear_triples` is called with an empty solution vector
///         and the thermal voltage `UT`
/// **Then** it returns `None`
///
/// **Characterization**
/// - VCVS must not contribute nonlinear triples.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_nonlinear_triples_vcvs_returns_none() {
    let branch = Variable::new(Arc::from("Ie1"), Unit::Ampere, 1);
    let vcvs = Element::VCVS(VCVSBundle::new(
        Arc::from("E1"),
        branch,
        None,
        None,
        None,
        None,
        Some(VCVSOptions { gain: 10.0 }),
    ));
    let x_vec: Vec<Numeric> = vec![];

    let triples = vcvs.get_nonlinear_triples(&x_vec, UT);
    assert!(triples.is_none());
}

/// [Element] VCCS has no nonlinear triples
///
/// **Given** a VCCS `G1` with transconductance 0.5 and no node connections
/// **When** `get_nonlinear_triples` is called with an empty solution vector
///         and the thermal voltage `UT`
/// **Then** it returns `None`
///
/// **Characterization**
/// - VCCS must not contribute nonlinear triples.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_nonlinear_triples_vccs_returns_none() {
    let vccs = Element::VCCS(VCCSBundle::new(
        Arc::from("G1"),
        None,
        None,
        None,
        None,
        Some(VCCSOptions {
            transconductance: 0.5,
        }),
    ));
    let x_vec: Vec<Numeric> = vec![];

    let triples = vccs.get_nonlinear_triples(&x_vec, UT);
    assert!(triples.is_none());
}

/// [Element] CCCS has no nonlinear triples
///
/// **Given** a CCCS `F1` with gain 3 and no node connections
/// **When** `get_nonlinear_triples` is called with an empty solution vector
///         and the thermal voltage `UT`
/// **Then** it returns `None`
///
/// **Characterization**
/// - CCCS must not contribute nonlinear triples.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_nonlinear_triples_cccs_returns_none() {
    let cccs = Element::CCCS(CCCSBundle::new(
        Arc::from("F1"),
        None,
        None,
        None,
        Some(CCCSOptions { gain: 3.0 }),
    ));
    let x_vec: Vec<Numeric> = vec![];

    let triples = cccs.get_nonlinear_triples(&x_vec, UT);
    assert!(triples.is_none());
}

/// [Element] CCVS has no nonlinear triples
///
/// **Given** a CCVS `H1` with gain 100, a branch variable `H1#branch` and no
///         node connections
/// **When** `get_nonlinear_triples` is called with an empty solution vector
///         and the thermal voltage `UT`
/// **Then** it returns `None`
///
/// **Characterization**
/// - CCVS must not contribute nonlinear triples.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_nonlinear_triples_ccvs_returns_none() {
    let ccvs = Element::CCVS(CCVSBundle::new(
        Arc::from("H1"),
        Variable::new(Arc::from("H1#branch"), Unit::Ampere, 10),
        None,
        None,
        None,
        Some(CCVSOptions { gain: 100.0 }),
    ));
    let x_vec: Vec<Numeric> = vec![];

    let triples = ccvs.get_nonlinear_triples(&x_vec, UT);
    assert!(triples.is_none());
}

// ============================================================================
// get_nonlinear_pairs() Coverage
// ============================================================================

/// [Element] Diode contributes nonlinear pairs
///
/// **Given** a diode `D1` across `n1`/`n2` and a solution vector with 0.7 V
///         at index 2
/// **When** `get_nonlinear_pairs` is called
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some from dispatch, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_nonlinear_pairs_diode() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let diode = Element::Diode(DiodeBundle::new(
        Arc::from("D1"),
        Some(node0),
        Some(node1),
        None,
        None, // model_name
    ));
    // x_vec needs to be sized for indices 1 and 2 (index 0 unused)
    let x_vec: Vec<Numeric> = vec![0.0, 0.0, 0.7];

    let pairs = diode.get_nonlinear_pairs(&x_vec);
    assert!(pairs.is_some());
}

/// [Element] MOSFET contributes nonlinear pairs
///
/// **Given** a MOSFET `M1` with drain/gate/source on nodes 1/2/3 and a
///         solution vector with 5 V on the drain, 3 V on the gate and 0 V on
///         the source
/// **When** `get_nonlinear_pairs` is called
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some from dispatch, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_nonlinear_pairs_mos0() {
    let drain = Variable::new(Arc::from("d"), Unit::Volt, 1);
    let gate = Variable::new(Arc::from("g"), Unit::Volt, 2);
    let source = Variable::new(Arc::from("s"), Unit::Volt, 3);
    let mos = Element::Mos0(Mos0Bundle::new(
        Arc::from("M1"),
        Some(drain),
        Some(gate),
        Some(source),
        None,
        None,
    ));
    let x_vec: Vec<Numeric> = vec![0.0, 5.0, 3.0, 0.0];

    let pairs = mos.get_nonlinear_pairs(&x_vec);
    assert!(pairs.is_some());
}

/// [Element] BJT contributes nonlinear pairs
///
/// **Given** a BJT `Q1` with collector/base/emitter on nodes 1/2/3 and a
///         solution vector with 5 V on the collector, 0.7 V on the base and
///         0 V on the emitter
/// **When** `get_nonlinear_pairs` is called
/// **Then** it returns `Some` pairs
///
/// **Characterization**
/// - Only checks Some from dispatch, not the pair values.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_nonlinear_pairs_bjt1() {
    let collector = Variable::new(Arc::from("c"), Unit::Volt, 1);
    let base = Variable::new(Arc::from("b"), Unit::Volt, 2);
    let emitter = Variable::new(Arc::from("e"), Unit::Volt, 3);
    let bjt = Element::Bjt1(Bjt1Bundle::new(
        Arc::from("Q1"),
        Some(collector),
        Some(base),
        Some(emitter),
        None,
    ));
    let x_vec: Vec<Numeric> = vec![0.0, 5.0, 0.7, 0.0];

    let pairs = bjt.get_nonlinear_pairs(&x_vec);
    assert!(pairs.is_some());
}

/// [Element] VCVS has no nonlinear pairs
///
/// **Given** a VCVS `E1` with gain 10 and no node connections
/// **When** `get_nonlinear_pairs` is called with an empty solution vector
/// **Then** it returns `None`
///
/// **Characterization**
/// - VCVS must not contribute nonlinear pairs.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_nonlinear_pairs_vcvs_returns_none() {
    let branch = Variable::new(Arc::from("Ie1"), Unit::Ampere, 1);
    let vcvs = Element::VCVS(VCVSBundle::new(
        Arc::from("E1"),
        branch,
        None,
        None,
        None,
        None,
        Some(VCVSOptions { gain: 10.0 }),
    ));
    let x_vec: Vec<Numeric> = vec![];

    let pairs = vcvs.get_nonlinear_pairs(&x_vec);
    assert!(pairs.is_none());
}

/// [Element] VCCS has no nonlinear pairs
///
/// **Given** a VCCS `G1` with transconductance 0.5 and no node connections
/// **When** `get_nonlinear_pairs` is called with an empty solution vector
/// **Then** it returns `None`
///
/// **Characterization**
/// - VCCS must not contribute nonlinear pairs.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_nonlinear_pairs_vccs_returns_none() {
    let vccs = Element::VCCS(VCCSBundle::new(
        Arc::from("G1"),
        None,
        None,
        None,
        None,
        Some(VCCSOptions {
            transconductance: 0.5,
        }),
    ));
    let x_vec: Vec<Numeric> = vec![];

    let pairs = vccs.get_nonlinear_pairs(&x_vec);
    assert!(pairs.is_none());
}

/// [Element] CCCS has no nonlinear pairs
///
/// **Given** a CCCS `F1` with gain 3 and no node connections
/// **When** `get_nonlinear_pairs` is called with an empty solution vector
/// **Then** it returns `None`
///
/// **Characterization**
/// - CCCS must not contribute nonlinear pairs.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_nonlinear_pairs_cccs_returns_none() {
    let cccs = Element::CCCS(CCCSBundle::new(
        Arc::from("F1"),
        None,
        None,
        None,
        Some(CCCSOptions { gain: 3.0 }),
    ));
    let x_vec: Vec<Numeric> = vec![];

    let pairs = cccs.get_nonlinear_pairs(&x_vec);
    assert!(pairs.is_none());
}

/// [Element] CCVS has no nonlinear pairs
///
/// **Given** a CCVS `H1` with gain 100, a branch variable `H1#branch` and no
///         node connections
/// **When** `get_nonlinear_pairs` is called with an empty solution vector
/// **Then** it returns `None`
///
/// **Characterization**
/// - CCVS must not contribute nonlinear pairs.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_nonlinear_pairs_ccvs_returns_none() {
    let ccvs = Element::CCVS(CCVSBundle::new(
        Arc::from("H1"),
        Variable::new(Arc::from("H1#branch"), Unit::Ampere, 10),
        None,
        None,
        None,
        Some(CCVSOptions { gain: 100.0 }),
    ));
    let x_vec: Vec<Numeric> = vec![];

    let pairs = ccvs.get_nonlinear_pairs(&x_vec);
    assert!(pairs.is_none());
}

// ============================================================================
// is_nonlinear() Coverage
// ============================================================================

/// [Element] Linear elements are not nonlinear
///
/// **Given** a resistor `R1`, a capacitor `C1` and a voltage source `V1`
/// **When** `is_nonlinear` is called on each element
/// **Then** all three return `false`
///
/// **Characterization**
/// - Resistor, capacitor and voltage source must report non-nonlinear.
///
/// Tags: [contract,dispatch]
#[test]
fn test_is_nonlinear_returns_false_for_linear() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node0.clone()),
        Some(node1.clone()),
        1000.0,
    ));
    assert!(!resistor.is_nonlinear());

    let capacitor = Element::Capacitor(CapacitorBundle::new(
        Arc::from("C1"),
        Some(node0.clone()),
        Some(node1.clone()),
        1e-6,
    ));
    assert!(!capacitor.is_nonlinear());

    let branch = Variable::new(Arc::from("Iv1"), Unit::Ampere, 3);
    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch,
        Some(node0),
        Some(node1),
        5.0,
        None,
    ));
    assert!(!vsource.is_nonlinear());
}

// ============================================================================
// get_stamp_indices() Coverage
// ============================================================================

/// [Element] Capacitor declares stamp indices
///
/// **Given** a capacitor `C1` bridging nodes `n1` and `n2`
/// **When** `get_stamp_indices` is called
/// **Then** it returns `Some` indices
///
/// **Characterization**
/// - Only checks Some; the index contents are not asserted.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_stamp_indices_returns_some() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let capacitor = Element::Capacitor(CapacitorBundle::new(
        Arc::from("C1"),
        Some(node0),
        Some(node1),
        1e-6,
    ));

    let indices = capacitor.get_stamp_indices();
    assert!(indices.is_some());
}

/// [Element] Resistor stamp indices contain both terminals
///
/// **Given** a resistor `R1` bridging nodes `n1` and `n2`
/// **When** `get_stamp_indices` is called
/// **Then** it returns `Some` indices with at least two entries
///
/// **Characterization**
/// - Some with at least two index entries for a two-terminal resistor.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_stamp_indices_to_vec() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node0),
        Some(node1),
        1000.0,
    ));

    let indices = resistor.get_stamp_indices();
    assert!(indices.is_some());
    let indices = indices.expect("stamp indices");
    assert!(indices.len() >= 2);
}

// ============================================================================
// get_cplx_stamp_indices() Coverage
// ============================================================================

/// [Element] Capacitor declares complex stamp indices
///
/// **Given** a capacitor `C1` bridging nodes `n1` and `n2`
/// **When** `get_cplx_stamp_indices` is called
/// **Then** it returns `Some` indices
///
/// **Characterization**
/// - Only checks Some; the index contents are not asserted.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_cplx_stamp_indices_returns_some() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let capacitor = Element::Capacitor(CapacitorBundle::new(
        Arc::from("C1"),
        Some(node0),
        Some(node1),
        1e-6,
    ));

    let indices = capacitor.get_cplx_stamp_indices();
    assert!(indices.is_some());
}

/// [Element] Inductor complex stamp indices contain both terminals
///
/// **Given** an inductor `L1` bridging nodes `n1` and `n2`
/// **When** `get_cplx_stamp_indices` is called
/// **Then** it returns `Some` indices with at least two entries
///
/// **Characterization**
/// - Some with at least two complex index entries.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_cplx_stamp_indices_to_vec() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let inductor = Element::Inductor(InductorBundle::new(
        Arc::from("L1"),
        Some(node0),
        Some(node1),
        1e-3,
    ));

    let indices = inductor.get_cplx_stamp_indices();
    assert!(indices.is_some());
    let indices = indices.expect("stamp indices");
    assert!(indices.len() >= 2);
}

// ============================================================================
// Validation Functions Coverage
// ============================================================================

/// [Element] Coupled inductors reject a coupling factor above one
///
/// **Given** two inductors `L1`/`L2` and a coupled-inductor bundle `K1` with
///         coupling factor 1.5
/// **When** `setup_coupled_inductors` is called
/// **Then** the errors contain `"Invalid coupling factor"`
///
/// **Characterization**
/// - k=1.5 must be rejected with the documented message.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_validate_coupled_inductor_invalid_coupling() {
    let mut coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 1.5);
    coupled.set_node_indices(Some(1), Some(2), Some(3), Some(4));

    let mut elements = vec![
        Element::Inductor(InductorBundle::new(
            Arc::from("L1"),
            Some(Variable::new(Arc::from("n1"), Unit::Volt, 1)),
            Some(Variable::new(Arc::from("n2"), Unit::Volt, 2)),
            1e-3,
        )),
        Element::Inductor(InductorBundle::new(
            Arc::from("L2"),
            Some(Variable::new(Arc::from("n3"), Unit::Volt, 3)),
            Some(Variable::new(Arc::from("n4"), Unit::Volt, 4)),
            1e-3,
        )),
        Element::CoupledInductors(coupled),
    ];

    let errors = Element::setup_coupled_inductors(&mut elements);
    assert!(errors.iter().any(|e| e.contains("Invalid coupling factor")));
}

/// [Element] Coupled inductors report an inductor without nodes
///
/// **Given** an `L1` inductor with no node connections, a fully connected
///         `L2` and a coupled-inductor bundle `K1` with k = 0.9
/// **When** `setup_coupled_inductors` is called
/// **Then** the errors contain `"has no node connections"`
///
/// **Characterization**
/// - An inductor without nodes must be reported by name.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_validate_inductor_connections_no_nodes() {
    let coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 0.9);

    let mut elements = vec![
        Element::Inductor(InductorBundle::new(Arc::from("L1"), None, None, 1e-3)),
        Element::Inductor(InductorBundle::new(
            Arc::from("L2"),
            Some(Variable::new(Arc::from("n3"), Unit::Volt, 3)),
            Some(Variable::new(Arc::from("n4"), Unit::Volt, 4)),
            1e-3,
        )),
        Element::CoupledInductors(coupled),
    ];

    let errors = Element::setup_coupled_inductors(&mut elements);
    assert!(errors.iter().any(|e| e.contains("has no node connections")));
}

/// [has_valid_connections] Either node index makes a connection valid
///
/// **Given** a connection predicate that accepts a terminal when either
///         node index is `Some`
/// **When** it is called with only a first node, only a second node, and both
/// **Then** every call returns `true`
///
/// **Characterization**
/// - Defines a local copy of the predicate and tests that copy - exercises
/// - no production code, so it cannot catch a real bug.
///
/// Tags: [tautology,dispatch]
#[test]
fn test_has_valid_connections_with_one_node() {
    fn has_valid_connections(node0_idx: Option<usize>, node1_idx: Option<usize>) -> bool {
        node0_idx.is_some() || node1_idx.is_some()
    }

    assert!(has_valid_connections(Some(1), None));
    assert!(has_valid_connections(None, Some(2)));
    assert!(has_valid_connections(Some(1), Some(2)));
}

/// [has_valid_connections] No node index makes a connection invalid
///
/// **Given** a connection predicate that accepts a terminal when either
///         node index is `Some`
/// **When** it is called with no node indices
/// **Then** it returns `false`
///
/// **Characterization**
/// - Tests a locally defined copy of the predicate, not production code.
///
/// Tags: [tautology,dispatch]
#[test]
fn test_has_valid_connections_with_no_nodes() {
    fn has_valid_connections(node0_idx: Option<usize>, node1_idx: Option<usize>) -> bool {
        node0_idx.is_some() || node1_idx.is_some()
    }

    assert!(!has_valid_connections(None, None));
}

// ============================================================================
// Additional Tests for Missed Mutants - Stronger Assertions
// ============================================================================

/// [Element] Gain stamps a triple from output to input
///
/// **Given** a gain element `G1` from `vin` (index 1) to `vout` (index 2)
///         with gain 2.0
/// **When** `get_constant_triples` is called
/// **Then** the result is non-empty and its first triple has row 2 and
///         column 1
///
/// **Characterization**
/// - Some non-empty and the first triple has the expected output row/input column.
///
/// Tags: [contract,dispatch,numerical]
#[test]
fn test_get_constant_triples_gain_strong() {
    let input_var = Variable::new(Arc::from("vin"), Unit::Volt, 1);
    let output_var = Variable::new(Arc::from("vout"), Unit::Volt, 2);
    let gain = Element::Gain(GainBundle::new(
        Arc::from("G1"),
        Some(input_var),
        Some(output_var),
        2.0,
    ));

    let triples = gain.get_constant_triples();
    assert!(triples.is_some());
    let triples = triples.expect("element triples");
    // Verify non-empty result to catch mutants
    assert!(!triples.is_empty());
    let data = triples.as_slice();
    // Verify at least one triple has the expected gain relationship
    assert_eq!(data[0].0, 2);
    assert_eq!(data[0].1, 1);
}

/// [Element] Summer stamps non-empty constant triples
///
/// **Given** a summer `SUM1` with inputs `vin1`/`vin2` (indices 1, 2),
///         output `vout` (index 3) and weights [1.0, 2.0]
/// **When** `get_constant_triples` is called
/// **Then** it returns `Some` non-empty triples
///
/// **Characterization**
/// - Only checks Some non-empty; weights and indices are not asserted.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_constant_triples_summer_strong() {
    let input1 = Variable::new(Arc::from("vin1"), Unit::Volt, 1);
    let input2 = Variable::new(Arc::from("vin2"), Unit::Volt, 2);
    let output = Variable::new(Arc::from("vout"), Unit::Volt, 3);
    let summer = Element::Summer(SummerBundle::new(
        Arc::from("SUM1"),
        vec![input1, input2],
        Some(output),
        Some(vec![1.0, 2.0]),
    ));

    let triples = summer.get_constant_triples();
    assert!(triples.is_some());
    let triples = triples.expect("element triples");
    assert!(!triples.is_empty());
}

/// [Element] VCCS stamps non-empty constant triples
///
/// **Given** a VCCS `G1` with output nodes `out+`/`out-`, control nodes
///         `ctrl+`/`ctrl-` and transconductance 0.5
/// **When** `get_constant_triples` is called
/// **Then** it returns `Some` non-empty triples
///
/// **Characterization**
/// - Only checks Some non-empty; transconductance entries are not asserted.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_constant_triples_vccs_strong() {
    let pos = Variable::new(Arc::from("out+"), Unit::Ampere, 1);
    let neg = Variable::new(Arc::from("out-"), Unit::Ampere, 2);
    let ctrl_pos = Variable::new(Arc::from("ctrl+"), Unit::Volt, 3);
    let ctrl_neg = Variable::new(Arc::from("ctrl-"), Unit::Volt, 4);
    let vccs = Element::VCCS(VCCSBundle::new(
        Arc::from("G1"),
        Some(pos),
        Some(neg),
        Some(ctrl_pos),
        Some(ctrl_neg),
        Some(VCCSOptions {
            transconductance: 0.5,
        }),
    ));

    let triples = vccs.get_constant_triples();
    assert!(triples.is_some());
    let triples = triples.expect("element triples");
    assert!(!triples.is_empty());
}

/// [Element] CCCS stamps non-empty constant triples
///
/// **Given** a CCCS `F1` with output nodes `out+`/`out-`, control branch
///         `Ictrl` and gain 3.0
/// **When** `get_constant_triples` is called
/// **Then** it returns `Some` non-empty triples
///
/// **Characterization**
/// - Only checks Some non-empty; gain entries are not asserted.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_constant_triples_cccs_strong() {
    let pos = Variable::new(Arc::from("out+"), Unit::Ampere, 1);
    let neg = Variable::new(Arc::from("out-"), Unit::Ampere, 2);
    let ctrl_branch = Variable::new(Arc::from("Ictrl"), Unit::Ampere, 3);
    let cccs = Element::CCCS(CCCSBundle::new(
        Arc::from("F1"),
        Some(pos),
        Some(neg),
        Some(ctrl_branch),
        Some(CCCSOptions { gain: 3.0 }),
    ));

    let triples = cccs.get_constant_triples();
    assert!(triples.is_some());
    let triples = triples.expect("element triples");
    assert!(!triples.is_empty());
}

/// [Element] CCVS stamps non-empty constant triples
///
/// **Given** a CCVS `H1` with branch `H1#branch`, output nodes `out+`/`out-`,
///         control branch `Ictrl` and gain 100.0
/// **When** `get_constant_triples` is called
/// **Then** it returns `Some` non-empty triples
///
/// **Characterization**
/// - Only checks Some non-empty; branch entries are not asserted.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_constant_triples_ccvs_strong() {
    let pos = Variable::new(Arc::from("out+"), Unit::Volt, 1);
    let neg = Variable::new(Arc::from("out-"), Unit::Volt, 2);
    let ctrl_branch = Variable::new(Arc::from("Ictrl"), Unit::Ampere, 3);
    let branch = Variable::new(Arc::from("H1#branch"), Unit::Ampere, 4);
    let ccvs = Element::CCVS(CCVSBundle::new(
        Arc::from("H1"),
        branch,
        Some(pos),
        Some(neg),
        Some(ctrl_branch),
        Some(CCVSOptions { gain: 100.0 }),
    ));

    let triples = ccvs.get_constant_triples();
    assert!(triples.is_some());
    let triples = triples.expect("element triples");
    assert!(!triples.is_empty());
}

/// [Element] Current source stamps exact constant pairs
///
/// **Given** a DC current source `I1` of 5 A from node `n1` (index 1) to
///         `n2` (index 2)
/// **When** `get_constant_pairs` is called
/// **Then** it returns exactly two pairs: `(1, -5)` and `(2, 5)`
///
/// **Characterization**
/// - Exact two RHS pairs (1, -5) and (2, 5) with sign and magnitude checked.
///
/// Tags: [contract,dispatch,numerical]
#[test]
fn test_get_constant_pairs_isource_strong() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let isource = Element::ISource(ISourceBundle::new(
        Arc::from("I1"),
        Some(node0),
        Some(node1),
        5.0,
    ));

    let pairs = isource.get_constant_pairs();
    assert!(pairs.is_some());
    let pairs = pairs.expect("element pairs");
    assert_eq!(pairs.len(), 2);
    let data = pairs.as_slice();
    assert_eq!(data[0].0, 1);
    assert!((data[0].1 - (-5.0)).abs() < 1e-10);
    assert_eq!(data[1].0, 2);
    assert!((data[1].1 - 5.0).abs() < 1e-10);
}

/// [Element] Pulsed current source stamps two constant pairs
///
/// **Given** a pulse current source `I1` across `n1`/`n2` (2.5 A to 10 A,
///         1e-6 s rise/fall, 5e-6 s width, 10e-6 s period)
/// **When** `get_constant_pairs` is called
/// **Then** it returns exactly two pairs
///
/// **Characterization**
/// - Time-dependent sources must not emit a constant pair.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_constant_pairs_isource_pulse_strong() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let isource_pulse = Element::ISourcePulse(
        ISourcePulseBundle::builder(Arc::from("I1"))
            .nodes(Some(node0), Some(node1))
            .initial_value(2.5)
            .pulsed_value(10.0)
            .delay_time(0.0)
            .rise_time(1e-6)
            .fall_time(1e-6)
            .pulse_width(5e-6)
            .period(10e-6)
            .build(),
    );

    let pairs = isource_pulse.get_constant_pairs();
    // Time-dependent sources provide their DC/initial value through the
    // time-variant path (`pairs_at_time(None)`), never as a constant pair.
    assert!(pairs.is_none());
}

/// [Element] Inductor stamps four time-variant triples
///
/// **Given** an inductor `L1` bridging nodes `n1` and `n2` with inductance 1e-3
/// **When** `get_time_variant_triples` is called with backward Euler
///         companion coefficients
/// **Then** it returns exactly four triples
///
/// **Characterization**
/// - Exactly four time-variant triples for one inductor.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_time_variant_triples_inductor_strong() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let inductor = Element::Inductor(InductorBundle::new(
        Arc::from("L1"),
        Some(node0),
        Some(node1),
        1e-3,
    ));
    let delta_t = 1e-6;

    let triples = inductor.get_time_variant_triples(&be(delta_t));
    assert!(triples.is_some());
    let triples = triples.expect("element triples");
    assert_eq!(triples.len(), 4);
}

/// [Element] Coupled inductors stamp sixteen time-variant triples
///
/// **Given** a coupled-inductor pair `L1`/`L2` (k = 0.9) with node indices
///         (1, 2, 3, 4) and mutual inductance computed from 1e-3 H each
/// **When** `get_time_variant_triples` is called with backward Euler
///         companion coefficients
/// **Then** it returns exactly sixteen triples
///
/// **Characterization**
/// - Exactly sixteen triples for the full 2x2 coupling.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_time_variant_triples_coupled_inductors_strong() {
    let mut coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 0.9);
    coupled.set_node_indices(Some(1), Some(2), Some(3), Some(4));
    coupled.calculate_mutual_inductance(1e-3, 1e-3);

    let coupled_inductors = Element::CoupledInductors(coupled);
    let delta_t = 1e-6;

    let triples = coupled_inductors.get_time_variant_triples(&be(delta_t));
    assert!(triples.is_some());
    let triples = triples.expect("element triples");
    assert_eq!(triples.len(), 16);
}

/// [Element] Integrator stamps only its two real triples
///
/// **Given** an integrator `INT1` from `vin` (index 1) to `vout` (index 2)
///         with gain 1.0 and initial output 0.0
/// **When** `get_time_variant_triples` is called with backward Euler
///         companion coefficients
/// **Then** it returns exactly two triples (out/out and out/in), with no
///         phantom `(0, 0)` padding from the fixed triple capacity
///
/// **Characterization**
/// - Exactly two real stamps - the fixed-capacity padding must not leak
/// - phantom (0,0) entries.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_time_variant_triples_integrator_strong() {
    let input = Variable::new(Arc::from("vin"), Unit::Volt, 1);
    let output = Variable::new(Arc::from("vout"), Unit::Volt, 2);
    let integrator = Element::Integrator(IntegratorBundle::new(
        Arc::from("INT1"),
        Some(input),
        Some(output),
        1.0,
        0.0,
    ));
    let delta_t = 1e-6;

    let triples = integrator.get_time_variant_triples(&be(delta_t));
    assert!(triples.is_some());
    let triples = triples.expect("element triples");
    // Two real stamps: (out, out) and (out, in). The conversion from
    // Triples<_, 4> must not pad the unfixed capacity slots with phantom
    // (0, 0) entries.
    assert_eq!(triples.len(), 2);
}

/// [Element] Real triples convert to non-zero complex AC stamps
///
/// **Given** a resistor `R1` bridging nodes `n1` and `n2` with resistance 1000
/// **When** `get_ac_triples` is called at 1000 Hz
/// **Then** the non-empty result's first stamp has a non-zero real or
///         imaginary part
///
/// **Characterization**
/// - Some non-empty and the first AC entry is non-zero; other values unchecked.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_numeric_triples_to_complex_conversion_strong() {
    // Access the internal function through a test helper
    // Since numeric_triples_to_complex is internal, we test through get_ac_triples
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node0),
        Some(node1),
        1000.0,
    ));

    let ac_triples = resistor.get_ac_constant_triples();
    assert!(ac_triples.is_some());
    let ac_triples = ac_triples.expect("AC triples");
    assert!(!ac_triples.is_empty());
    // Verify the conversion produces non-zero complex values
    let data = ac_triples.as_slice();
    assert!(data[0].2.re != 0.0 || data[0].2.im != 0.0);
}

/// [Element] Diode yields non-empty nonlinear triples
///
/// **Given** a diode `D1` across `n1`/`n2` and a solution vector with 0.7 V
///         at index 2
/// **When** `get_nonlinear_triples` is called with the thermal voltage `UT`
/// **Then** it returns `Some` non-empty triples
///
/// **Characterization**
/// - Some non-empty; values are not checked.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_nonlinear_triples_diode_strong() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let diode = Element::Diode(DiodeBundle::new(
        Arc::from("D1"),
        Some(node0),
        Some(node1),
        None,
        None, // model_name
    ));
    let x_vec: Vec<Numeric> = vec![0.0, 0.0, 0.7];

    let triples = diode.get_nonlinear_triples(&x_vec, UT);
    assert!(triples.is_some());
    let triples = triples.expect("element triples");
    // Verify non-empty result to catch to_vec mutants
    assert!(!triples.is_empty());
}

/// [Element] Diode yields non-empty nonlinear pairs
///
/// **Given** a diode `D1` across `n1`/`n2` and a solution vector with 0.7 V
///         at index 2
/// **When** `get_nonlinear_pairs` is called
/// **Then** it returns `Some` non-empty pairs
///
/// **Characterization**
/// - Some non-empty; values are not checked.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_nonlinear_pairs_diode_strong() {
    let node0 = Variable::new(Arc::from("n1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("n2"), Unit::Volt, 2);
    let diode = Element::Diode(DiodeBundle::new(
        Arc::from("D1"),
        Some(node0),
        Some(node1),
        None,
        None, // model_name
    ));
    let x_vec: Vec<Numeric> = vec![0.0, 0.0, 0.7];

    let pairs = diode.get_nonlinear_pairs(&x_vec);
    assert!(pairs.is_some());
    let pairs = pairs.expect("element pairs");
    // Verify non-empty result to catch to_vec mutants
    assert!(!pairs.is_empty());
}

/// [Element] Coupled inductors reject a negative coupling factor
///
/// **Given** two inductors `L1`/`L2` and a coupled-inductor bundle `K1` with
///         coupling factor -0.5
/// **When** `setup_coupled_inductors` is called
/// **Then** the errors contain `"Invalid coupling factor"`
///
/// **Characterization**
/// - Negative k must be rejected with the documented message.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_validate_coupling_factor_logic() {
    // Test that invalid coupling factor (k <= 0 or k >= 1) is caught
    let mut coupled_neg = CoupledInductorsBundle::new(
        Arc::from("K1"),
        Arc::from("L1"),
        Arc::from("L2"),
        -0.5, // Invalid: k < 0
    );
    coupled_neg.set_node_indices(Some(1), Some(2), Some(3), Some(4));

    let mut elements = vec![
        Element::Inductor(InductorBundle::new(
            Arc::from("L1"),
            Some(Variable::new(Arc::from("n1"), Unit::Volt, 1)),
            Some(Variable::new(Arc::from("n2"), Unit::Volt, 2)),
            1e-3,
        )),
        Element::Inductor(InductorBundle::new(
            Arc::from("L2"),
            Some(Variable::new(Arc::from("n3"), Unit::Volt, 3)),
            Some(Variable::new(Arc::from("n4"), Unit::Volt, 4)),
            1e-3,
        )),
        Element::CoupledInductors(coupled_neg),
    ];

    let errors = Element::setup_coupled_inductors(&mut elements);
    assert!(
        errors.iter().any(|e| e.contains("Invalid coupling factor")),
        "Should report invalid coupling factor error for negative k"
    );
}

// ============================================================================
// Tests for Integrator and Controlled Sources returning None
// ============================================================================

/// [Element] Integrator has no time-variant pairs under backward Euler
///
/// **Given** an integrator `INT1` from `vin` to `vout` with gain 1.0 and
///         initial output 0.0
/// **When** `get_time_variant_pairs` is called with backward Euler companion
///         coefficients
/// **Then** it returns `None`
///
/// **Characterization**
/// - Integrator must not contribute time-variant pairs under backward Euler.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_time_variant_pairs_integrator_returns_none() {
    let input = Variable::new(Arc::from("vin"), Unit::Volt, 1);
    let output = Variable::new(Arc::from("vout"), Unit::Volt, 2);
    let integrator = Element::Integrator(IntegratorBundle::new(
        Arc::from("INT1"),
        Some(input),
        Some(output),
        1.0,
        0.0,
    ));
    let delta_t = 1e-6;

    let pairs = integrator.get_time_variant_pairs(None, &be(delta_t));
    assert!(
        pairs.is_none(),
        "Integrator should return None for get_time_variant_pairs"
    );
}

/// [Element] Integrator has no time-variant pairs under BDF2
///
/// **Given** an integrator `INT1` from `vin` to `vout` with gain 1.0 and
///         initial output 0.0
/// **When** `get_time_variant_pairs` is called with second-order BDF
///         companion coefficients
/// **Then** it returns `None`
///
/// **Characterization**
/// - Integrator must not contribute time-variant pairs under BDF2.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_time_variant_pairs_bdf_integrator_returns_none() {
    let input = Variable::new(Arc::from("vin"), Unit::Volt, 1);
    let output = Variable::new(Arc::from("vout"), Unit::Volt, 2);
    let integrator = Element::Integrator(IntegratorBundle::new(
        Arc::from("INT1"),
        Some(input),
        Some(output),
        1.0,
        0.0,
    ));
    let delta_t = 1e-6;

    let pairs = integrator.get_time_variant_pairs(None, &bdf2(delta_t));
    assert!(
        pairs.is_none(),
        "Integrator should return None for get_time_variant_pairs_bdf"
    );
}

/// [Element] Integrator has no time-variant pairs under trapezoidal integration
///
/// **Given** an integrator `INT1` from `vin` to `vout` with gain 1.0 and
///         initial output 0.0
/// **When** `get_time_variant_pairs` is called with trapezoidal companion
///         coefficients
/// **Then** it returns `None`
///
/// **Characterization**
/// - Integrator must not contribute time-variant pairs under trapezoidal.
///
/// Tags: [contract,dispatch]
#[test]
fn test_get_time_variant_pairs_trapezoidal_integrator_returns_none() {
    let input = Variable::new(Arc::from("vin"), Unit::Volt, 1);
    let output = Variable::new(Arc::from("vout"), Unit::Volt, 2);
    let integrator = Element::Integrator(IntegratorBundle::new(
        Arc::from("INT1"),
        Some(input),
        Some(output),
        1.0,
        0.0,
    ));
    let delta_t = 1e-6;

    let pairs = integrator.get_time_variant_pairs(None, &tr(delta_t));
    assert!(
        pairs.is_none(),
        "Integrator should return None for get_time_variant_pairs_trapezoidal"
    );
}

/// [Element] MOSFET yields non-empty nonlinear triples
///
/// **Given** a MOSFET `M1` with drain/gate/source on nodes 1/2/3 and a
///         solution vector with 5 V on the drain, 3 V on the gate and 0 V on
///         the source
/// **When** `get_nonlinear_triples` is called with the thermal voltage `UT`
/// **Then** it returns `Some` non-empty triples
///
/// **Characterization**
/// - Some non-empty; values are not checked.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_nonlinear_triples_mos0_strong() {
    let drain = Variable::new(Arc::from("d"), Unit::Volt, 1);
    let gate = Variable::new(Arc::from("g"), Unit::Volt, 2);
    let source = Variable::new(Arc::from("s"), Unit::Volt, 3);
    let mos = Element::Mos0(Mos0Bundle::new(
        Arc::from("M1"),
        Some(drain),
        Some(gate),
        Some(source),
        None,
        None,
    ));
    let x_vec: Vec<Numeric> = vec![0.0, 5.0, 3.0, 0.0];

    let triples = mos.get_nonlinear_triples(&x_vec, UT);
    assert!(triples.is_some());
    let triples = triples.expect("element triples");
    assert!(!triples.is_empty());
}

/// [Element] MOSFET yields non-empty nonlinear pairs
///
/// **Given** a MOSFET `M1` with drain/gate/source on nodes 1/2/3 and a
///         solution vector with 5 V on the drain, 3 V on the gate and 0 V on
///         the source
/// **When** `get_nonlinear_pairs` is called
/// **Then** it returns `Some` non-empty pairs
///
/// **Characterization**
/// - Some non-empty; values are not checked.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_nonlinear_pairs_mos0_strong() {
    let drain = Variable::new(Arc::from("d"), Unit::Volt, 1);
    let gate = Variable::new(Arc::from("g"), Unit::Volt, 2);
    let source = Variable::new(Arc::from("s"), Unit::Volt, 3);
    let mos = Element::Mos0(Mos0Bundle::new(
        Arc::from("M1"),
        Some(drain),
        Some(gate),
        Some(source),
        None,
        None,
    ));
    let x_vec: Vec<Numeric> = vec![0.0, 5.0, 3.0, 0.0];

    let pairs = mos.get_nonlinear_pairs(&x_vec);
    assert!(pairs.is_some());
    let pairs = pairs.expect("element pairs");
    assert!(!pairs.is_empty());
}

/// [Element] BJT yields non-empty nonlinear triples
///
/// **Given** a BJT `Q1` with collector/base/emitter on nodes 1/2/3 and a
///         solution vector with 5 V on the collector, 0.7 V on the base and
///         0 V on the emitter
/// **When** `get_nonlinear_triples` is called with the thermal voltage `UT`
/// **Then** it returns `Some` non-empty triples
///
/// **Characterization**
/// - Some non-empty; values are not checked.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_nonlinear_triples_bjt1_strong() {
    let collector = Variable::new(Arc::from("c"), Unit::Volt, 1);
    let base = Variable::new(Arc::from("b"), Unit::Volt, 2);
    let emitter = Variable::new(Arc::from("e"), Unit::Volt, 3);
    let bjt = Element::Bjt1(Bjt1Bundle::new(
        Arc::from("Q1"),
        Some(collector),
        Some(base),
        Some(emitter),
        None,
    ));
    let x_vec: Vec<Numeric> = vec![0.0, 5.0, 0.7, 0.0];

    let triples = bjt.get_nonlinear_triples(&x_vec, UT);
    assert!(triples.is_some());
    let triples = triples.expect("element triples");
    assert!(!triples.is_empty());
}

/// [Element] BJT yields non-empty nonlinear pairs
///
/// **Given** a BJT `Q1` with collector/base/emitter on nodes 1/2/3 and a
///         solution vector with 5 V on the collector, 0.7 V on the base and
///         0 V on the emitter
/// **When** `get_nonlinear_pairs` is called
/// **Then** it returns `Some` non-empty pairs
///
/// **Characterization**
/// - Some non-empty; values are not checked.
///
/// Tags: [contract,dispatch,fragile]
#[test]
fn test_get_nonlinear_pairs_bjt1_strong() {
    let collector = Variable::new(Arc::from("c"), Unit::Volt, 1);
    let base = Variable::new(Arc::from("b"), Unit::Volt, 2);
    let emitter = Variable::new(Arc::from("e"), Unit::Volt, 3);
    let bjt = Element::Bjt1(Bjt1Bundle::new(
        Arc::from("Q1"),
        Some(collector),
        Some(base),
        Some(emitter),
        None,
    ));
    let x_vec: Vec<Numeric> = vec![0.0, 5.0, 0.7, 0.0];

    let pairs = bjt.get_nonlinear_pairs(&x_vec);
    assert!(pairs.is_some());
    let pairs = pairs.expect("element pairs");
    assert!(!pairs.is_empty());
}

// Test for && vs || mutant in validate_and_setup_coupled_inductor
/// [Element] Both disconnected inductors are reported before setup
///
/// **Given** a coupled-inductor bundle `K1` whose `L1` and `L2` inductors
///         both have no node connections
/// **When** `setup_coupled_inductors` is called
/// **Then** at least two errors contain `"has no node connections"`, so the
///         `&&` guard never lets a half-connected pair through setup
///
/// **Characterization**
/// - Both disconnected inductors must be reported, pinning && against ||
/// - in the setup guard.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_validate_coupled_inductor_both_invalid_should_not_setup() {
    // When both inductors have invalid connections, the && should prevent setup
    // If mutant changes && to ||, it would incorrectly try to setup
    let coupled =
        CoupledInductorsBundle::new(Arc::from("K1"), Arc::from("L1"), Arc::from("L2"), 0.9);
    // Don't set node indices - both inductors will have no connections

    let mut elements = vec![
        Element::Inductor(InductorBundle::new(Arc::from("L1"), None, None, 1e-3)),
        Element::Inductor(InductorBundle::new(Arc::from("L2"), None, None, 1e-3)),
        Element::CoupledInductors(coupled),
    ];

    let errors = Element::setup_coupled_inductors(&mut elements);
    // Should have errors for both inductors having no connections
    assert!(
        errors
            .iter()
            .filter(|e| e.contains("has no node connections"))
            .count()
            >= 2,
        "Should report no node connections for both inductors, got: {:?}",
        errors
    );
}
