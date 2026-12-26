//! Unit tests for the switch nonlinear core.

use super::*;
use crate::models::switch::SwitchOptions;
use crate::models::{Unit, Variable};

/// Switch options with the given resistances and threshold.
fn options(ron: f64, roff: f64, vt: f64, vh: f64) -> SwitchOptions {
    SwitchOptions {
        on_resistance: ron,
        off_resistance: roff,
        vt,
        vh,
    }
}

/// A voltage-controlled switch on nodes (0, 1), controlled by (2, 3).
fn sw(ron: f64, roff: f64, vt: f64, vh: f64) -> SwBundle {
    SwBundle::with_indices(
        "S1".into(),
        Some(Variable::new("n1".into(), Unit::Volt, 0)),
        Some(Variable::new("n2".into(), Unit::Volt, 1)),
        Some(Variable::new("cp".into(), Unit::Volt, 2)),
        Some(Variable::new("cn".into(), Unit::Volt, 3)),
        None,
        options(ron, roff, vt, vh),
    )
}

/// A current-controlled switch on nodes (0, 1), controlled by branch 4.
fn csw(ron: f64, roff: f64, vt: f64, vh: f64) -> CswBundle {
    let mut csw = CswBundle::with_indices(
        "W1".into(),
        Some(Variable::new("n1".into(), Unit::Volt, 0)),
        Some(Variable::new("n2".into(), Unit::Volt, 1)),
        Some("V1".into()),
        None,
        options(ron, roff, vt, vh),
    );
    csw.set_control_branch(Some(4));
    csw
}

/// The expected log-interpolated conductance in the transition band.
fn expected_transition(v: f64, gon: f64, goff: f64, v_low: f64, v_high: f64) -> f64 {
    let t = (v - v_low) / (v_high - v_low);
    t.mul_add(gon.ln() - goff.ln(), goff.ln()).exp().max(1e-15)
}

/// [Switch] AC analysis uses the conductance frozen at the operating point
///
/// **Given** a switch with VT=1 (zero control voltage is OFF) whose AC mode
/// was set from an operating point where the control voltage is ON
/// **When** `ac_triples()` is evaluated
/// **Then** the stamp carries the ON conductance, not the zero-control
/// OFF conductance the old `triples(&[])` path produced
///
/// **Mutation coverage**
/// - `src/models/switch/nonlinear.rs` - `SwBundle::ac_triples` /
///   `CswBundle::ac_triples` (kills a deleted `ac_mode` read and the
///   fallback replacement)
///
/// **Characterization**
/// - Direct stamp inspection of the frozen conductance for Sw and Csw.
///
/// Tags: [contract,model,ac]
#[test]
fn ac_triples_use_the_frozen_operating_point_conductance() {
    // Given: VT=1 -> zero control voltage evaluates OFF (1/ROFF)
    let mut sw_on = sw(2.0, 1e12, 1.0, 0.0);
    let mut csw_on = csw(2.0, 1e12, 1.0, 0.0);

    // When: the operating point linearization freezes the ON conductance
    sw_on.set_ac_mode(sw_on.ac_params(2.0));
    csw_on.set_ac_mode(csw_on.ac_params(2.0));

    // Then: the AC stamps carry GON = 1/RON on the main diagonal
    let gon = 1.0 / 2.0;
    let sw_triples = sw_on.ac_triples();
    assert_eq!(sw_triples.as_slice()[0], (0, 0, gon));
    assert_eq!(sw_triples.as_slice()[1], (0, 1, -gon));
    let csw_triples = csw_on.ac_triples();
    assert_eq!(csw_triples.as_slice()[0], (0, 0, gon));

    // And: without an extracted operating point the zero-control fallback
    // keeps the previous OFF behaviour
    let fresh = sw(2.0, 1e12, 1.0, 0.0);
    assert!(
        (fresh.ac_triples().as_slice()[0].2 - 1e-12).abs() < 1e-18,
        "fallback must keep the zero-control conductance"
    );
}

/// [Switch] voltage-controlled conductance across the regions
///
/// **Given** RON=2, ROFF=1e12, VT=1, VH=0.5, then a switch without hysteresis
/// **When** `switch_conductance` is evaluated outside, at the boundaries and
/// inside the transition band
/// **Then** it is GOFF/GON outside and the log-interpolated value inside,
/// with a sharp VT threshold when VH=0
///
/// **Mutation coverage**
/// - `src/models/switch/nonlinear.rs` - `SwBundle::switch_conductance`
///   (kills the `1/ron` replacement, the interpolation arithmetic,
///   `log_gon - log_goff` and the `vh == 0` boundary variants)
///
/// **Characterization**
/// - Catches wrong VCR conductance scaling or interpolation; the
///   expected value recomputes the log interpolation.
///
/// Tags: [contract,models,numerical]
#[test]
fn sw_conductance_regions() {
    let switch = sw(2.0, 1e12, 1.0, 0.5);
    let (gon, goff) = (0.5, 1e-12);
    assert_eq!(switch.switch_conductance(0.4), goff);
    assert_eq!(switch.switch_conductance(0.5), goff);
    assert_eq!(switch.switch_conductance(1.5), gon);
    assert_eq!(switch.switch_conductance(2.0), gon);
    // vh = 0.25 keeps the denominator 2*vh = 0.5 away from 1.0.
    let wide = sw(2.0, 1e12, 1.0, 0.25);
    let expected = expected_transition(1.0, gon, goff, 0.75, 1.25);
    let got = wide.switch_conductance(1.0);
    assert!(
        (got - expected).abs() < expected * 1e-12,
        "{got} vs {expected}"
    );

    let sharp = sw(2.0, 1e12, 1.0, 0.0);
    assert_eq!(sharp.switch_conductance(2.0), gon);
    assert_eq!(sharp.switch_conductance(1.0), goff);
}

/// [Switch] current-controlled conductance across the regions
///
/// **Given** RON=2, ROFF=1e12, VT=1, VH=0.5, then a switch without hysteresis
/// **When** `switch_conductance` is evaluated at the boundaries and inside
/// the transition band
/// **Then** it matches the same log interpolation as the voltage-controlled
/// switch, with a sharp VT threshold when VH=0
///
/// **Mutation coverage**
/// - `src/models/switch/nonlinear.rs` - `CswBundle::switch_conductance`
///   (kills the arithmetic replacements and the boundary variants)
///
/// **Characterization**
/// - Same oracle for the current-controlled switch.
///
/// Tags: [contract,models,numerical]
#[test]
fn csw_conductance_regions() {
    let switch = csw(2.0, 1e12, 1.0, 0.5);
    let (gon, goff) = (0.5, 1e-12);
    assert_eq!(switch.switch_conductance(0.4), goff);
    assert_eq!(switch.switch_conductance(2.0), gon);
    // vh = 0.25 keeps the denominator 2*vh = 0.5 away from 1.0.
    let wide = csw(2.0, 1e12, 1.0, 0.25);
    let expected = expected_transition(1.0, gon, goff, 0.75, 1.25);
    let got = wide.switch_conductance(1.0);
    assert!(
        (got - expected).abs() < expected * 1e-12,
        "{got} vs {expected}"
    );

    let sharp = csw(2.0, 1e12, 1.0, 0.0);
    assert_eq!(sharp.switch_conductance(2.0), gon);
    assert_eq!(sharp.switch_conductance(1.0), goff);
}

/// [Switch] the voltage-controlled stamps are exact
///
/// **Given** a switch on (0,1) controlled by V(2)-V(3) = 0.75 V
/// **When** `triples`, `pairs` and `nonlinear_stamps` are evaluated
/// **Then** the conductance matrix is [[g,-g],[-g,g]], the companion pairs
/// are zero and `nonlinear_stamps` returns both
///
/// **Mutation coverage**
/// - `src/models/switch/nonlinear.rs` - `SwBundle::control_voltage`,
///   `SwBundle::triples`, `SwBundle::pairs`, `SwBundle::nonlinear_stamps`
///   (kills the `-` deletion on the off-diagonals, the `v_cp - v_cn` sign and
///   the Pairs/Triples FnValue replacements)
///
/// **Characterization**
/// - Catches wrong conductance matrix signs or a broken control
///   voltage; exact stamp array.
///
/// Tags: [contract,models,numerical]
#[test]
fn sw_stamps_are_exact() {
    let switch = sw(2.0, 1e12, 1.0, 0.5);
    let x_vec = [0.0, 0.0, 1.0, 0.25]; // v_ctrl = 0.75
    let g = switch.switch_conductance(0.75);
    assert_eq!(
        switch.triples(&x_vec).as_slice(),
        &[(0, 0, g), (0, 1, -g), (1, 0, -g), (1, 1, g)]
    );
    assert_eq!(switch.pairs().as_slice(), &[(0, 0.0), (1, 0.0)]);
    let (triples, pairs) = switch.nonlinear_stamps(&x_vec, &CompanionCoeffs::dc(), &[]);
    assert_eq!(triples.as_slice(), switch.triples(&x_vec).as_slice());
    assert_eq!(pairs.as_slice(), switch.pairs().as_slice());
}

/// [Switch] the current-controlled stamps are exact
///
/// **Given** a switch on (0,1) controlled by branch current 0.75 A
/// **When** `triples`, `pairs` and `nonlinear_stamps` are evaluated
/// **Then** the conductance matrix is [[g,-g],[-g,g]], the companion pairs
/// are zero and `nonlinear_stamps` returns both
///
/// **Mutation coverage**
/// - `src/models/switch/nonlinear.rs` - `CswBundle::control_current`,
///   `CswBundle::triples`, `CswBundle::pairs`, `CswBundle::nonlinear_stamps`
///   (kills the `-` deletion on the off-diagonals and the Pairs/Triples
///   FnValue replacements)
///
/// **Characterization**
/// - Exact stamp array for the current-controlled switch.
///
/// Tags: [contract,models,numerical]
#[test]
fn csw_stamps_are_exact() {
    let switch = csw(2.0, 1e12, 1.0, 0.5);
    let x_vec = [0.0, 0.0, 0.0, 0.0, 0.75]; // branch current = 0.75
    let g = switch.switch_conductance(0.75);
    assert_eq!(
        switch.triples(&x_vec).as_slice(),
        &[(0, 0, g), (0, 1, -g), (1, 0, -g), (1, 1, g)]
    );
    assert_eq!(switch.pairs().as_slice(), &[(0, 0.0), (1, 0.0)]);
    let (triples, pairs) = switch.nonlinear_stamps(&x_vec, &CompanionCoeffs::dc(), &[]);
    assert_eq!(triples.as_slice(), switch.triples(&x_vec).as_slice());
    assert_eq!(pairs.as_slice(), switch.pairs().as_slice());
}
