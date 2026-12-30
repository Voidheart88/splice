//! Unit tests for the diode's nonlinear contributions.

use super::*;

/// [Diode] the conductance stamp is symmetric with negated off-diagonals
///
/// **Given** terminals (0, 1) and conductance 2.0
/// **When** `conductance_triples` is called
/// **Then** it returns [[2, -2], [-2, 2]]
///
/// **Mutation coverage**
/// - `src/models/diode/nonlinear.rs` - `conductance_triples`
///   (kills the `-` deletions on the off-diagonal entries)
///
/// **Characterization**
/// - Asserts the 2x2 conductance stamp is symmetric with negated off-diagonals.
///
/// Tags: [invariant,models]
#[test]
fn conductance_triples_are_symmetric() {
    assert_eq!(
        conductance_triples(0, 1, 2.0).as_slice(),
        &[(0, 0, 2.0), (1, 1, 2.0), (0, 1, -2.0), (1, 0, -2.0)]
    );
}

/// [Diode] breakdown current is exact below the knee
///
/// **Given** BV=5, IBV=1m, N*VT=0.05 and Vd = -4.9, -5 (knee), -5.1
/// **When** `breakdown_current` is evaluated
/// **Then** it is zero at and above the knee and
/// `-IBV*(exp(0.1/0.05)-1)` below it
///
/// **Mutation coverage**
/// - `src/models/diode/nonlinear.rs` - `breakdown_current`
///   (kills both `-` deletions; the `<` -> `<=` variant is equivalent
///   because the `-1` offset makes the knee current exactly zero)
///
/// **Characterization**
/// - Checks zero at/above the knee and the exponential below it against a hand
/// - formula; boundary values -4.9, -5.0 and -5.1.
///
/// Tags: [contract,models,numerical]
#[test]
fn breakdown_current_exact() {
    assert_eq!(breakdown_current(-4.9, 5.0, 1e-3, 0.05), 0.0);
    assert_eq!(breakdown_current(-5.0, 5.0, 1e-3, 0.05), 0.0);
    let expected = -1e-3 * (0.1f64 / 0.05).exp_m1();
    let got = breakdown_current(-5.1, 5.0, 1e-3, 0.05);
    assert!(
        (got - expected).abs() < expected.abs() * 1e-12,
        "{got} vs {expected}"
    );
}

/// [Diode] breakdown conductance is exact below the knee
///
/// **Given** BV=5, IBV=1m, N*VT=0.05 and Vd = -5 (knee), -5.1
/// **When** `breakdown_conductance` is evaluated
/// **Then** it is zero at the knee and `IBV/(N*VT)*exp(0.1/0.05)` below it
///
/// **Mutation coverage**
/// - `src/models/diode/nonlinear.rs` - `breakdown_conductance`
///   (kills `<` -> `<=` (no `-1` offset here), the `-` deletion, `+` -> `-`/`*`
///   on the argument, `/` -> `*`, `/` -> `%` and `*` -> `+` on the prefactor)
///
/// **Characterization**
/// - Checks zero at the knee and IBV/(N*VT)*exp(...) below it; independent formula.
///
/// Tags: [contract,models,numerical]
#[test]
fn breakdown_conductance_exact() {
    assert_eq!(breakdown_conductance(-5.0, 5.0, 1e-3, 0.05), 0.0);
    let expected = (1e-3 / 0.05) * (0.1f64 / 0.05).exp();
    let got = breakdown_conductance(-5.1, 5.0, 1e-3, 0.05);
    assert!(
        (got - expected).abs() < expected * 1e-12,
        "{got} vs {expected}"
    );
}

/// [Diode] recombination current is exact
///
/// **Given** Vd=0.1, ISR=1n, NR=2, VT=0.025
/// **When** `recombination_current` is evaluated
/// **Then** it equals `ISR*(exp(Vd/(NR*VT))-1)`
///
/// **Mutation coverage**
/// - `src/models/diode/nonlinear.rs` - `recombination_current`
///   (kills the `/`, `*` and `-` arithmetic replacements and the FnValue
///   replacement)
///
/// **Characterization**
/// - Compares against ISR*(exp(Vd/(NR*VT))-1) with explicit inputs.
///
/// Tags: [contract,models,numerical]
#[test]
fn recombination_current_exact() {
    let (v, isr, nr, vt): (f64, f64, f64, f64) = (0.1, 1e-9, 2.0, 0.025);
    let expected = isr * (v / (nr * vt)).exp_m1();
    let got = recombination_current(v, isr, nr, vt);
    assert!(
        (got - expected).abs() < expected * 1e-12,
        "{got} vs {expected}"
    );
}

/// [Diode] recombination conductance is exact
///
/// **Given** Vd=0.1, ISR=1n, NR=2, VT=0.025
/// **When** `recombination_conductance` is evaluated
/// **Then** it equals `ISR*exp(Vd/(NR*VT))/(NR*VT)`
///
/// **Mutation coverage**
/// - `src/models/diode/nonlinear.rs` - `recombination_conductance`
///   (kills the `/` and `*` arithmetic replacements and the FnValue
///   replacement)
///
/// **Characterization**
/// - Compares against the derivative formula with explicit inputs.
///
/// Tags: [contract,models,numerical]
#[test]
fn recombination_conductance_exact() {
    let (v, isr, nr, vt): (f64, f64, f64, f64) = (0.1, 1e-9, 2.0, 0.025);
    let expected = (isr * (v / (nr * vt)).exp()) / (nr * vt);
    let got = recombination_conductance(v, isr, nr, vt);
    assert!(
        (got - expected).abs() < expected * 1e-12,
        "{got} vs {expected}"
    );
}

/// [Diode] IKF high-injection rolloff matches ngspice formula (hand-derived)
///
/// **Given** i=1mA, g=0.1S, IKF=1mA
/// **When** `apply_ikf` is evaluated
/// **Then** sqrt_ikx=1, denom=4, i_out=0.5mA, g_out=0.0375S
#[test]
fn ikf_rolloff_matches_ngspice_formula() {
    let (i_out, g_out) = apply_ikf(1e-3, 0.1, 1e-3);
    assert!((i_out - 0.0005).abs() <= 1e-15);
    assert!((g_out - 0.0375).abs() <= 1e-15);
    let (i0, g0) = apply_ikf(1e-20, 0.1, 1e-3);
    assert!((i0 - 1e-20).abs() <= 1e-30);
    assert!((g0 - 0.1).abs() <= 1e-15);
}

/// [Diode] RS fold satisfies KCL and Thevenin equivalent (hand-derived)
///
/// g_rs*(vd_int-v_ext)+I_d(vd_int)=0, geq=g_rs*gd/(g_rs+gd), ieq=I_d-geq*v_ext.
#[test]
fn rs_fold_satisfies_kcl_and_thevenin_equivalent() {
    let opts = DiodeOptions {
        is: 1e-14,
        n: 1.0,
        rs: Some(10.0),
        ..Default::default()
    };
    let vt = 25.85e-3;
    let v_ext = 0.735_282_6;
    let (ieq, geq, vd_int) = rs_fold(&opts, v_ext, 0.6, vt);
    let (i_d, g_d) = evaluate(&opts, vd_int, vt);
    let g_rs: Numeric = 0.1;
    assert!(g_rs.mul_add(vd_int - v_ext, i_d).abs() < 1e-9);
    let geq_expected = (g_rs * g_d) / (g_rs + g_d);
    assert!((geq - geq_expected).abs() < 1e-12);
    assert!((geq.mul_add(v_ext, ieq) - i_d).abs() < 1e-12);
    assert!(vd_int < v_ext);
    assert!(i_d > 0.0);
}
