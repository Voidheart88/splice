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
/// **Given** a switch with VT=1 (zero control voltage is OFF) whose control
/// is 2.0 V (ON) at the operating point
/// **When** `ac_params` extracts the ON conductance and `set_ac_mode` freezes it
/// **Then** ac_params carries GON = 1/RON and ac_mode holds the frozen value
///
/// **Characterization**
/// - Direct check of the extracted operating-point conductance for Sw and Csw.
///
/// Tags: [contract,model,ac]
#[test]
fn ac_params_and_set_ac_mode_freeze_the_operating_point_conductance() {
    // Given: VT=1 -> zero control evaluates OFF (1/ROFF), control 2.0 V is ON
    let mut sw_on = sw(2.0, 1e12, 1.0, 0.0);
    let mut csw_on = csw(2.0, 1e12, 1.0, 0.0);

    // When: the operating point linearization extracts the ON conductance
    let gon = 1.0 / 2.0;
    assert_eq!(sw_on.ac_params(2.0), gon);
    assert_eq!(csw_on.ac_params(2.0), gon);

    // Then: set_ac_mode freezes the extracted conductance
    sw_on.set_ac_mode(sw_on.ac_params(2.0));
    csw_on.set_ac_mode(csw_on.ac_params(2.0));
    assert_eq!(sw_on.ac_mode, Some(gon));
    assert_eq!(csw_on.ac_mode, Some(gon));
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
