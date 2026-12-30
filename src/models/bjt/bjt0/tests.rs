//! Unit tests for the Ebers-Moll BJT internals.

use super::*;
use crate::models::{Unit, Variable};
use std::sync::Arc;

/// Relative closeness assertion for formula values.
fn assert_close(got: Numeric, want: Numeric, what: &str) {
    assert!(
        (got - want).abs() <= 1e-12 * want.abs().max(1e-18),
        "{what}: {got} vs {want}"
    );
}

/// [Bjt0] the B-E/B-C leakage currents and conductances are exact
///
/// **Given** V=0.5, ISE=ISC=1n, NE=NC=2, VT=0.025
/// **When** the four leakage helpers are evaluated
/// **Then** they equal the textbook recombination formulas
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt0/mod.rs` - `be_leakage_current`,
///   `be_leakage_conductance`, `bc_leakage_current`,
///   `bc_leakage_conductance`
///   (kills the `/`, `*`, `-` arithmetic replacements and the FnValue
///   replacements)
///
/// **Characterization**
/// - Uses explicit values and the textbook recombination formulas as oracle,
/// - not the production helpers; catches arithmetic mutations.
///
/// Tags: [contract,models,numerical]
#[test]
fn leakage_formulas_are_exact() {
    let (v, ise, ne, vt): (f64, f64, f64, f64) = (0.5, 1e-9, 2.0, 0.025);
    let exp_v = (v / (ne * vt)).exp();
    assert_close(
        be_leakage_current(v, ise, ne, vt),
        ise * (exp_v - 1.0),
        "be current",
    );
    assert_close(
        be_leakage_conductance(v, ise, ne, vt),
        ise * exp_v / (ne * vt),
        "be conductance",
    );
    assert_close(
        bc_leakage_current(v, ise, ne, vt),
        ise * (exp_v - 1.0),
        "bc current",
    );
    assert_close(
        bc_leakage_conductance(v, ise, ne, vt),
        ise * exp_v / (ne * vt),
        "bc conductance",
    );
}

/// [Bjt0] leakage pairs are zero without ISE/ISC
///
/// **Given** ISE/ISC present and absent
/// **When** `be_leakage`/`bc_leakage` are called
/// **Then** the present case returns (current, conductance) and the absent
/// case (0, 0)
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt0/mod.rs` - `be_leakage`, `bc_leakage`
///   (kills the tuple FnValue replacements)
///
/// **Characterization**
/// - Derives expected pairs by calling the same production helpers, so it is
/// - self-referential; only the None -> (0,0) case is independently meaningful.
///
/// Tags: [mirror,models]
#[test]
fn leakage_pairs_need_options() {
    let (current, conductance) = be_leakage(0.5, Some(1e-9), 2.0, 0.025);
    assert_close(
        current,
        be_leakage_current(0.5, 1e-9, 2.0, 0.025),
        "be current",
    );
    assert_close(
        conductance,
        be_leakage_conductance(0.5, 1e-9, 2.0, 0.025),
        "be conductance",
    );
    let (current, conductance) = bc_leakage(0.5, Some(1e-9), 2.0, 0.025);
    assert_close(
        current,
        bc_leakage_current(0.5, 1e-9, 2.0, 0.025),
        "bc current",
    );
    assert_close(
        conductance,
        bc_leakage_conductance(0.5, 1e-9, 2.0, 0.025),
        "bc conductance",
    );
    assert_eq!(be_leakage(0.5, None, 2.0, 0.025), (0.0, 0.0));
    assert_eq!(bc_leakage(0.5, None, 2.0, 0.025), (0.0, 0.0));
}

/// [Bjt0] `ac_params` matches the hybrid-pi formulas exactly
///
/// **Given** IS=1e-14, BETA=100, N=1, CJE/CJC set, TF=1n at Vbe=0.6,
/// Vce=2, T=300 K
/// **When** `ac_params` is evaluated
/// **Then** gm, gpi, go, c_be and c_bc equal the hand-computed values
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt0/reactive.rs` - `Bjt0Bundle::ac_params`
///   (kills the arithmetic replacements in vt, vte, i_be, c_be and c_bc, and
///   the c_be/c_bc field deletions)
///
/// **Characterization**
/// - Hand-computed hybrid-pi values (gm, gpi, go, c_be, c_bc) from explicit
/// - device parameters; the junction helper duplicates production math.
///
/// Tags: [contract,models,numerical]
#[test]
fn ac_params_are_exact() {
    let options = Bjt0Options {
        is: 1e-14,
        beta: 100.0,
        n: 1.0,
        cje: Some(2e-12),
        vje: 0.75,
        mje: 0.33,
        cjc: Some(1e-12),
        vjc: 0.75,
        mjc: 0.33,
        tf: Some(1e-9),
        ..Bjt0Options::default()
    };
    let bjt = Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("C"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("E"), Unit::Volt, 1)),
        Some(options.clone()),
        None,
    );
    let temp = 300.0;
    let (v_be, v_ce) = (0.7, 2.0);
    let got = bjt.ac_params(v_be, v_ce, temp);

    let vt = KB * temp / ELE_CHRG;
    let vte = options.n * vt;
    let i_be = options.is * (v_be / vte).min(MAX_JUNCTION_EXPONENT).exp_m1();
    let i_c = options.beta * i_be;
    let i_b = i_be / options.beta;
    let gm = i_c / vt;
    let gpi = i_b / vt;
    let go = i_c.abs() / options.early_voltage;
    let junction = |cj0: f64, vj: f64, m: f64, fc: f64, v: f64| {
        let fc_vj = fc * vj;
        if v < fc_vj {
            cj0 / (1.0 - v / vj).powf(m)
        } else {
            let denom = (1.0 - fc).powf(m + 1.0);
            cj0 / denom * (fc.mul_add(-(1.0 + m), 1.0) + m * v / vj)
        }
    };
    let c_be = 1e-9f64.mul_add(gm, junction(2e-12, 0.75, 0.33, 0.5, v_be));
    let c_bc = junction(1e-12, 0.75, 0.33, 0.5, v_be - v_ce);

    assert_close(got.gm, gm, "gm");
    assert_close(got.gpi, gpi, "gpi");
    assert_close(got.go, go, "go");
    assert_close(got.c_be, c_be, "c_be");
    assert_close(got.c_bc, c_bc, "c_bc");
}

/// [Bjt0] the AC susceptance stamps are exact
///
/// **Given** a BJT with c_be=2p, c_bc=1p in AC mode at 1 kHz
/// **When** `ac_reactive_triples` is called
/// **Then** the entries are the accumulated jωC admittances (b=0, e=1,
/// c=2): the shared (0,0) diagonal sums both capacitances
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt0/reactive.rs` - `Bjt0Bundle::push_admittance`
///   (kills the `-` deletion on the off-diagonal entries)
///
/// **Characterization**
/// - Exact jwC stamp table including the accumulated shared diagonal;
/// - independent of the implementation's summation order.
///
/// Tags: [contract,models,numerical]
#[test]
fn ac_reactive_triples_are_exact() {
    use num::Complex;

    let mut bjt = Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("C"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("E"), Unit::Volt, 1)),
        Some(Bjt0Options::default()),
        None,
    );
    bjt.set_ac_mode(BJTACParams {
        c_be: 2e-12,
        c_bc: 1e-12,
        ..BJTACParams::default()
    });
    let omega = 2.0 * std::f64::consts::PI * 1e3;
    let s1 = Complex::new(0.0, omega * 2e-12);
    let s2 = Complex::new(0.0, omega * 1e-12);
    assert_eq!(
        bjt.ac_reactive_triples(1e3).as_slice(),
        &[
            (0, 0, s1 + s2),
            (1, 1, s1),
            (0, 1, -s1),
            (1, 0, -s1),
            (2, 2, s2),
            (0, 2, -s2),
            (2, 0, -s2),
        ]
    );
}
