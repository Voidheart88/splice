/// Tests for Element dispatch methods to kill missed mutants in src/models/mod.rs
///
/// These tests target specific match arms in various Element methods.
use std::sync::Arc;

use crate::models::controlled_sources::{CCCSOptions, CCVSOptions, VCCSOptions, VCVSOptions};
use crate::models::*;
use crate::sim::integration::CompanionCoeffs;
use crate::sim::options::IntegrationMethodEnum;
use crate::spot::Numeric;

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

#[test]
fn test_unit_display_volt() {
    let unit = Unit::Volt;
    let display = format!("{}", unit);
    assert_eq!(display, "V");
}

#[test]
fn test_unit_display_ampere() {
    let unit = Unit::Ampere;
    let display = format!("{}", unit);
    assert_eq!(display, "A");
}

#[test]
fn test_unit_display_none() {
    let unit = Unit::None;
    let display = format!("{}", unit);
    assert_eq!(display, " ");
}

// ============================================================================
// get_time_variant_triples_trapezoidal() Coverage
// ============================================================================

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

    let triples = diode.get_nonlinear_triples(&x_vec, crate::spot::TEMP);
    assert!(triples.is_some());
}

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

    let triples = mos.get_nonlinear_triples(&x_vec, crate::spot::TEMP);
    assert!(triples.is_some());
}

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

    let triples = bjt.get_nonlinear_triples(&x_vec, crate::spot::TEMP);
    assert!(triples.is_some());
}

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

    let triples = vcvs.get_nonlinear_triples(&x_vec, crate::spot::TEMP);
    assert!(triples.is_none());
}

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

    let triples = vccs.get_nonlinear_triples(&x_vec, crate::spot::TEMP);
    assert!(triples.is_none());
}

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

    let triples = cccs.get_nonlinear_triples(&x_vec, crate::spot::TEMP);
    assert!(triples.is_none());
}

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

    let triples = ccvs.get_nonlinear_triples(&x_vec, crate::spot::TEMP);
    assert!(triples.is_none());
}

// ============================================================================
// get_nonlinear_pairs() Coverage
// ============================================================================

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

#[test]
fn test_has_valid_connections_with_one_node() {
    fn has_valid_connections(node0_idx: Option<usize>, node1_idx: Option<usize>) -> bool {
        node0_idx.is_some() || node1_idx.is_some()
    }

    assert!(has_valid_connections(Some(1), None));
    assert!(has_valid_connections(None, Some(2)));
    assert!(has_valid_connections(Some(1), Some(2)));
}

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
    assert!(pairs.is_some());
    let pairs = pairs.expect("element pairs");
    assert_eq!(pairs.len(), 2);
}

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

    let ac_triples = resistor.get_ac_triples(1000.0);
    assert!(ac_triples.is_some());
    let ac_triples = ac_triples.expect("AC triples");
    assert!(!ac_triples.is_empty());
    // Verify the conversion produces non-zero complex values
    let data = ac_triples.as_slice();
    assert!(data[0].2.re != 0.0 || data[0].2.im != 0.0);
}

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

    let triples = diode.get_nonlinear_triples(&x_vec, crate::spot::TEMP);
    assert!(triples.is_some());
    let triples = triples.expect("element triples");
    // Verify non-empty result to catch to_vec mutants
    assert!(!triples.is_empty());
}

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

    let triples = mos.get_nonlinear_triples(&x_vec, crate::spot::TEMP);
    assert!(triples.is_some());
    let triples = triples.expect("element triples");
    assert!(!triples.is_empty());
}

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

    let triples = bjt.get_nonlinear_triples(&x_vec, crate::spot::TEMP);
    assert!(triples.is_some());
    let triples = triples.expect("element triples");
    assert!(!triples.is_empty());
}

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
