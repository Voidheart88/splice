//! Unit tests for the Gummel-Poon BJT internals.

use super::*;
use crate::models::bjt::bjt1::nonlinear::{
    base_conductance, eval_dispatch, evaluate, frozen_base_resistance, junction_record,
    nonlinear_stamps_for, resistive_wrap,
};
use crate::models::bjt::bjt1::reactive::{
    Bjt1AcMode, bjt1_ac_condensed_triplets, bjt1_ac_reactive_triplets,
};
use crate::models::bjt::{BJTACParams, hybrid_pi_triples, junction_capacitance};
use crate::models::{Unit, Variable};
use crate::sim::integration::CompanionCoeffs;
use crate::sim::options::IntegrationMethodEnum;
use crate::spot::ComplexNumeric;
use num::Complex;
use std::sync::Arc;

/// A BJT1 with base=3, collector=5, emitter=7 connected (distinct,
/// non-trivial indices so constant-substitution mutants are visible).
fn bjt1() -> Bjt1Bundle {
    Bjt1Bundle::new(
        Arc::from("Q1"),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 3)),
        Some(Variable::new(Arc::from("C"), Unit::Volt, 5)),
        Some(Variable::new(Arc::from("E"), Unit::Volt, 7)),
        None,
        None,
    )
}

/// [Bjt1] terminal indices are exact
///
/// **Given** a BJT1 with base=3, collector=5, emitter=7
/// **When** `b_idx` and `c_idx` are queried
/// **Then** they return exactly (3, 5, 7) - not a constant substitute
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt1/mod.rs` - `Bjt1Bundle::b_idx`, `Bjt1Bundle::c_idx`
///   (kills the `Some(0)`/`Some(1)` FnValue replacements)
///
/// **Characterization**
/// - Catches constant terminal index returns; exact (0, 2, 1) oracle
///   and a fast fail for the hanging mutants.
///
/// Tags: [contract,models,boundary]
#[test]
fn terminal_indices_are_exact() {
    let bjt = bjt1();
    assert_eq!(bjt.b_idx(), Some(3));
    assert_eq!(bjt.c_idx(), Some(5));
    assert_eq!(bjt.e_idx(), Some(7));
}

/// [Bjt1] AC mode round-trips
///
/// **Given** a BJT1 without AC parameters
/// **When** AC parameters are set and then cleared
/// **Then** `is_in_ac_mode` is false, true, false
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt1/reactive.rs` - `Bjt1Bundle::set_ac_mode`,
///   `Bjt1Bundle::clear_ac_mode`, `Bjt1Bundle::is_in_ac_mode`
///   (kills the `true`/`false`/`()` FnValue replacements)
///
/// **Characterization**
/// - Catches a broken AC-mode toggle; asserts the full false/true/false
///   cycle.
///
/// Tags: [contract,models,boundary]
#[test]
fn ac_mode_round_trips() {
    let mut bjt = bjt1();
    assert!(!bjt.is_in_ac_mode());
    bjt.set_ac_mode(BJTACParams::default());
    assert!(bjt.is_in_ac_mode());
    bjt.clear_ac_mode();
    assert!(!bjt.is_in_ac_mode());
}

/// [Bjt1] AC parameters combine the Gummel-Poon derivatives
///
/// **Given** a BJT1 at v_be=0.3, v_bc=-0.2, vt=0.025
/// **When** `ac_params` is evaluated
/// **Then** gm/gpi are the sums of the two junction derivatives and go is
/// the positive output conductance `-dI_c/dv_bc` (matching the terminal
/// Jacobian's collector diagonal and `BJTACParams::go` in Bjt0)
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt1/reactive.rs` - `Bjt1Bundle::ac_params`, `bjt1_ac_params`
///   (kills `+` -> `-`/`*` on both sums, the gm field deletion and the `go`
///   sign flip; the `* sign` -> `/ sign` variants are equivalent because
///   sign is ±1)
///
/// **Characterization**
/// - Catches wrong derivative combination signs, but derives the expected
///   values by calling the same production `evaluate` - the oracle is
///   implementation-coupled apart from the distinct-derivative guard.
///
/// Tags: [mirror,models,numerical]
#[test]
fn ac_params_combines_derivatives() {
    let bjt = bjt1();
    let (v_be, v_bc, vt) = (0.3, -0.2, 0.025);
    let gp = bjt.evaluate(v_be, v_bc, vt);
    let got = bjt.ac_params(v_be, v_bc, vt);
    assert_eq!(got.gm, gp.d_ic_dvbe + gp.d_ic_dvbc);
    assert_eq!(got.gpi, gp.d_ib_dvbe + gp.d_ib_dvbc);
    assert_eq!(got.go, -gp.d_ic_dvbc);
    assert_ne!(
        gp.d_ic_dvbe, gp.d_ic_dvbc,
        "the bias must make the two derivatives distinct, or the sum mutants are not distinguished"
    );
}

/// [Bjt1] TR reverse transit time drives B-C diffusion capacitance
///
/// **Given** a Bjt1 with CJE/CJC/TF/TR stated at a forward-active bias
/// **When** `ac_params` is evaluated
/// **Then** C_be = depletion(CJE, VJE, MJE, Vbe) + TF*d(I_f)/dVbe and
/// C_bc = depletion(CJC, VJC, MJC, Vbc) + TR*d(I_r)/dVbc (the forward/
/// reverse transport conductances from the GP evaluation), so TR is the
/// B-C diffusion-capacitance driver symmetric to TF
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt1/reactive.rs` - `bjt1_ac_params` (kills the TR
///   omission / wrong-derivative wiring on the B-C diffusion term)
/// - `src/models/bjt/bjt1/nonlinear.rs` - `evaluate`, `evaluate_neutral`
///   (kills wrong `d_ire_dvbc` / `d_ife_dvbe` transport conductances)
///
/// **Characterization**
/// - Hand-derived from ngspice GP diffusion charge: Qbe_diff = TF*If,
///   Qbc_diff = TR*Ir => Cbe_diff = TF*dIf/dVbe, Cbc_diff = TR*dIr/dVbc.
///   The transport conductances are taken from the production evaluation
///   (the same formula under test for the Jacobian) and the depletion
///   formula is the shared `junction_capacitance`.
///
/// Tags: [mirror,models,numerical]
#[test]
fn reverse_transit_time_adds_bc_diffusion_capacitance() {
    let mut options = bc546_like();
    options.cje = Some(1.35e-14);
    options.vje = 1.072;
    options.mje = 0.376;
    options.cjc = Some(4.28e-14);
    options.vjc = 0.672;
    options.mjc = 0.332;
    options.tf = Some(5.088e-10);
    options.tr = Some(2.0e-8);
    let bjt = Bjt1Bundle::new(
        Arc::from("Q1"),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("C"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("E"), Unit::Volt, 2)),
        Some(options.clone()),
        None,
    );
    // Saturation bias: both junctions forward so reverse transport is active
    // and TR diffusion is observable on C_bc.
    let (v_be, v_bc, vt) = (0.72, 0.55, 0.025);
    let gp = bjt.evaluate(v_be, v_bc, vt);
    let got = bjt.ac_params(v_be, v_bc, vt);
    let c_be_expected = options.tf.unwrap().mul_add(
        gp.d_ife_dvbe,
        junction_capacitance(options.cje, options.vje, options.mje, options.fc, v_be),
    );
    let c_bc_expected = options.tr.unwrap().mul_add(
        gp.d_ire_dvbc,
        junction_capacitance(options.cjc, options.vjc, options.mjc, options.fc, v_bc),
    );
    assert!(
        (got.c_be - c_be_expected).abs() <= 1e-18 * c_be_expected.abs().max(1e-30),
        "c_be: {} vs {c_be_expected}",
        got.c_be
    );
    assert!(
        (got.c_bc - c_bc_expected).abs() <= 1e-18 * c_bc_expected.abs().max(1e-30),
        "c_bc: {} vs {c_bc_expected}",
        got.c_bc
    );
    assert!(
        gp.d_ire_dvbc > 0.0,
        "reverse transport conductance must be positive"
    );
    let depletion_bc =
        junction_capacitance(options.cjc, options.vjc, options.mjc, options.fc, v_bc);
    assert!(
        got.c_bc > depletion_bc,
        "TR diffusion must add to B-C capacitance: {} vs depletion {depletion_bc}",
        got.c_bc
    );
}

/// [Bjt1] the leakage diode pair is exact
///
/// **Given** v=0.5, IS leak=1n, emission=2, VT=0.025, and no leak parameter
/// **When** `leakage` is called
/// **Then** it returns (IS*(e^10 - 1), IS*e^10/0.05), and (0, 0) without IS
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt1/mod.rs` - `leakage`
///   (kills the `/`, `*` and `-` arithmetic replacements)
///
/// **Characterization**
/// - Catches wrong leakage exponential or conductance; independent
///   formula oracle with a moderate exponent.
///
/// Tags: [contract,models,numerical]
#[test]
fn leakage_pair_is_exact() {
    let (v, is_leak, emission, vt): (f64, f64, f64, f64) = (0.1, 1e-9, 2.0, 0.025);
    let exp_v = (v / (emission * vt)).exp();
    let (current, conductance) = leakage(v, Some(is_leak), emission, vt);
    assert!(f64::mul_add(is_leak, -(exp_v - 1.0), current).abs() < 1e-12 * is_leak * exp_v);
    assert!((conductance - is_leak * exp_v / (emission * vt)).abs() < 1e-9 * is_leak * exp_v);
    assert_eq!(leakage(v, None, emission, vt), (0.0, 0.0));
}

/// [Bjt1] the GP-neutral evaluation is exactly the reduced EM form
///
/// **Given** the ngspice-aligned default options (infinite Early
/// voltages, absent knee currents and leakage) and a grid over the two
/// normalized junction voltages
/// **When** the Gummel-Poon evaluation runs
/// **Then** every returned field is bit-identical to the hand-derived
/// Ebers-Moll transport expressions in the full chain's operation order -
/// q1 = 1/(1-0-0) = 1, q2 = 0 and qb = 1*(1+1)*0.5 = 1 in exact IEEE
/// arithmetic, so the charge chain drops out of the arithmetic, not just
/// approximately
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt1/nonlinear.rs` - `evaluate`
///   (kills q-chain mutations that change GP-neutral results, e.g. a
///   folded `qb` that is not exactly 1 or reordered transport products)
///
/// **Characterization**
/// - The 2026-12-29 GP surface migration premise: with the neutral
///   defaults the Gummel-Poon chain degenerates exactly, which is what
///   makes a GP-lite fast path result-neutral by construction. The
///   expected values mirror the production expressions term by term
///   (`i_cc = is*(e_be - e_bc)` with qb = 1, the leakage zeros added in
///   the same positions) so bit equality is meaningful.
///
/// Tags: [invariant,models,numerical]
#[test]
fn gp_neutral_evaluation_is_exactly_the_reduced_em_form() {
    let options = Bjt1Options::default();
    assert!(options.va.is_infinite() && options.var.is_infinite());
    let vt = 0.025;
    let v_be_grid = [-2.0, -0.6, 0.0, 0.3, 0.65, 0.9];
    let v_bc_grid = [-5.0, -2.3, -0.4, 0.0, 0.5, 0.75];

    v_be_grid.into_iter().for_each(|v_be| {
        v_bc_grid.into_iter().for_each(|v_bc| {
            let gp = bjt1().evaluate(v_be, v_bc, vt);

            // The reduced EM form in the full chain's operation order.
            let vt_f = options.n * vt;
            let vt_r = options.nr * vt;
            let e_be = Numeric::exp((v_be / vt_f).min(MAX_JUNCTION_EXPONENT));
            let e_bc = Numeric::exp((v_bc / vt_r).min(MAX_JUNCTION_EXPONENT));
            let i_cc = options.is * (e_be - e_bc);
            let i_be = options.is / options.beta * (e_be - 1.0);
            let i_bc = options.is / options.br * (e_bc - 1.0);
            let g_be = options.is / options.beta * e_be / vt_f;
            let g_bc = options.is / options.br * e_bc / vt_r;
            let d_icc_dvbe = options.is * (e_be / vt_f);
            let d_icc_dvbc = options.is * (-e_bc / vt_r);

            assert_eq!(gp.i_b, i_be + i_bc + 0.0 + 0.0, "i_b at ({v_be}, {v_bc})");
            assert_eq!(gp.i_c, i_cc - i_bc - 0.0, "i_c at ({v_be}, {v_bc})");
            assert_eq!(gp.d_ib_dvbe, g_be + 0.0, "d_ib/dvbe at ({v_be}, {v_bc})");
            assert_eq!(gp.d_ib_dvbc, g_bc + 0.0, "d_ib/dvbc at ({v_be}, {v_bc})");
            assert_eq!(gp.d_ic_dvbe, d_icc_dvbe, "d_ic/dvbe at ({v_be}, {v_bc})");
            assert_eq!(
                gp.d_ic_dvbc,
                d_icc_dvbc - g_bc - 0.0,
                "d_ic/dvbc at ({v_be}, {v_bc})"
            );
        });
    });
}

/// [Bjt1] the GP-lite fast path is bit-identical to the full chain
///
/// **Given** GP-neutral options (the ngspice-aligned defaults) and a grid
/// over the two normalized junction voltages, plus a stated-GP instance
/// (finite Early voltage, knee current, leakage)
/// **When** the reduced evaluation runs against the full Gummel-Poon
/// chain
/// **Then** the two are bit-identical on every neutral grid point, and
/// the neutrality gate rejects the stated instance
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt1/nonlinear.rs` - `evaluate_neutral` (kills
///   arithmetic mutations in the reduced chain) and `gp_neutral` (kills
///   filter removals and constant returns, which would either dispatch
///   stated-GP instances to the reduced chain or never take the fast
///   path)
///
/// **Characterization**
/// - The 2026-12-29 GP-lite fast path: `terminal_record` dispatches
///   neutral instances to the reduced evaluation, so the Newton hot loop
///   skips the q-chain and the leakage calls. Result-neutral by
///   construction - this pin is what makes that claim checkable.
///
/// Tags: [invariant,models,numerical]
#[test]
fn gp_lite_fast_path_is_bit_identical_to_the_full_chain() {
    let neutral = Bjt1Options::default();
    assert!(nonlinear::gp_neutral(&neutral));
    let stated = Bjt1Options {
        va: 105.0,
        ikf: Some(0.42),
        ise: Some(3.279e-14),
        ..Bjt1Options::default()
    };
    assert!(!nonlinear::gp_neutral(&stated));

    let vt = 0.025;
    let v_be_grid = [-2.0, -0.6, 0.0, 0.3, 0.65, 0.9];
    let v_bc_grid = [-5.0, -2.3, -0.4, 0.0, 0.5, 0.75];

    v_be_grid.into_iter().for_each(|v_be| {
        v_bc_grid.into_iter().for_each(|v_bc| {
            let fast = nonlinear::evaluate_neutral(&neutral, v_be, v_bc, vt);
            let full = bjt1().evaluate(v_be, v_bc, vt);
            assert_eq!(fast.i_b, full.i_b, "i_b at ({v_be}, {v_bc})");
            assert_eq!(fast.i_c, full.i_c, "i_c at ({v_be}, {v_bc})");
            assert_eq!(
                fast.d_ib_dvbe, full.d_ib_dvbe,
                "d_ib/dvbe at ({v_be}, {v_bc})"
            );
            assert_eq!(
                fast.d_ib_dvbc, full.d_ib_dvbc,
                "d_ib/dvbc at ({v_be}, {v_bc})"
            );
            assert_eq!(
                fast.d_ic_dvbe, full.d_ic_dvbe,
                "d_ic/dvbe at ({v_be}, {v_bc})"
            );
            assert_eq!(
                fast.d_ic_dvbc, full.d_ic_dvbc,
                "d_ic/dvbc at ({v_be}, {v_bc})"
            );
        });
    });
}

/// [Bjt1] `terminal_model` matches the Gummel-Poon derivatives exactly
///
/// **Given** a BJT1 with b=3, c=5, e=7 at (1.2, 5.0, 0.2) V and a previous
/// iterate with a different base voltage, so pnjlim clamps
/// **When** `terminal_model` is evaluated
/// **Then** the currents are (i_b, i_c, -(i_b+i_c)), the Jacobian is the
/// documented derivative matrix and the terminal voltages are returned
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt1/mod.rs` - `Bjt1Bundle::terminal_model`
///   (kills the `-`/`*` arithmetic replacements on the junction voltages and
///   the Jacobian assembly; `* sign` -> `/ sign` is equivalent since sign is
///   ±1)
///
/// **Characterization**
/// - Catches wrong junction limiting or Jacobian assembly; expected
///   values reuse production evaluate for the derivatives.
///
/// Tags: [mirror,models,numerical]
#[test]
fn terminal_model_matches_derivatives() {
    let bjt = bjt1();
    let vt = 0.025;
    let x_vec = [0.0, 0.0, 0.0, 1.2, 0.0, -0.3, 0.0, 0.2];
    let previous = [0.0, 0.0, 0.0, 0.4, 0.0, -0.3, 0.0, 0.2];
    let (currents, jac, voltages) = bjt.terminal_model(&x_vec, &previous, vt);
    assert_eq!(voltages, [1.2, -0.3, 0.2]);

    let is = bjt.value.is;
    let v_be = pnjlim(1.2 - 0.2, 0.4 - 0.2, bjt.value.n * vt, is);
    let v_bc = pnjlim(1.2 - (-0.3), 0.4 - (-0.3), bjt.value.nr * vt, is);
    let gp = bjt.evaluate(v_be, v_bc, vt);

    assert_eq!(currents, [gp.i_b, gp.i_c, -(gp.i_b + gp.i_c)]);
    assert_eq!(
        jac[0],
        [gp.d_ib_dvbe + gp.d_ib_dvbc, -gp.d_ib_dvbc, -gp.d_ib_dvbe]
    );
    assert_eq!(
        jac[1],
        [gp.d_ic_dvbe + gp.d_ic_dvbc, -gp.d_ic_dvbc, -gp.d_ic_dvbe]
    );
    assert_eq!(
        jac[2],
        [
            -(gp.d_ib_dvbe + gp.d_ib_dvbc + gp.d_ic_dvbe + gp.d_ic_dvbc),
            gp.d_ib_dvbc + gp.d_ic_dvbc,
            gp.d_ib_dvbe + gp.d_ic_dvbe,
        ]
    );
}

/// A BJT1 with fully parameterized Gummel-Poon options.
fn parameterized_bjt1() -> Bjt1Bundle {
    Bjt1Bundle::new(
        Arc::from("Q1"),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 3)),
        Some(Variable::new(Arc::from("C"), Unit::Volt, 5)),
        Some(Variable::new(Arc::from("E"), Unit::Volt, 7)),
        Some(Bjt1Options {
            n: 1.0,
            nr: 2.0,
            beta: 100.0,
            br: 2.0,
            va: 50.0,
            var: 80.0,
            ikf: Some(1e-15),
            ikr: Some(2e-15),
            ise: Some(1e-9),
            ne: 1.5,
            isc: Some(2e-9),
            nc: 2.0,
            ..Bjt1Options::default()
        }),
        None,
    )
}

/// [Bjt1] `evaluate` matches the Gummel-Poon equations exactly
///
/// **Given** a BJT1 with N=1, NR=2, BF=100, BR=2, VA=50, VAR=80, IKF/IKR set
/// at v_be=0.5, v_bc=-0.3, vt=0.025
/// **When** `evaluate` is called
/// **Then** every current and derivative equals the hand-derived
/// Gummel-Poon value
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt1/nonlinear.rs` - `Bjt1Bundle::evaluate`
///   (kills the arithmetic replacements in the base charge, its derivatives,
///   the transport current and the terminal currents)
///
/// **Characterization**
/// - Catches wrong Gummel-Poon terms; the equations are re-derived in
///   the test, so it mirrors production math rather than a SPICE oracle.
///
/// Tags: [mirror,models,numerical]
#[test]
fn evaluate_matches_gummel_poon() {
    let bjt = parameterized_bjt1();
    let o = &bjt.value;
    let (v_be, v_bc, vt) = (0.1, -0.3, 0.025);

    let vt_f = o.n * vt;
    let vt_r = o.nr * vt;
    let e_be = (v_be / vt_f).min(MAX_JUNCTION_EXPONENT).exp();
    let e_bc = (v_bc / vt_r).min(MAX_JUNCTION_EXPONENT).exp();
    let q1 = 1.0 / (1.0 - v_bc / o.va - v_be / o.var).max(NUMERIC_EPSILON);
    let ikf = o.ikf.expect("IKF");
    let ikr = o.ikr.expect("IKR");
    let q2 = (o.is / ikf).mul_add(e_be - 1.0, (o.is / ikr) * (e_bc - 1.0));
    let sqrt_term = 4.0f64.mul_add(q2, 1.0).max(1.0).sqrt();
    let qb = q1 * (sqrt_term + 1.0) * 0.5;
    let dq1_dvbe = q1 * q1 / o.var;
    let dq1_dvbc = q1 * q1 / o.va;
    let dq2_dvbe = o.is / ikf * e_be / vt_f;
    let dq2_dvbc = o.is / ikr * e_bc / vt_r;
    let dqb_dvbe = ((sqrt_term + 1.0) * 0.5).mul_add(dq1_dvbe, q1 / sqrt_term * dq2_dvbe);
    let dqb_dvbc = ((sqrt_term + 1.0) * 0.5).mul_add(dq1_dvbc, q1 / sqrt_term * dq2_dvbc);
    let e_diff = e_be - e_bc;
    let i_cc = o.is / qb * e_diff;
    let d_icc_dvbe = o.is * (e_diff / (qb * qb)).mul_add(-dqb_dvbe, e_be / vt_f / qb);
    let d_icc_dvbc = o.is * (e_diff / (qb * qb)).mul_add(-dqb_dvbc, -e_bc / vt_r / qb);
    let i_be = o.is / o.beta * (e_be - 1.0);
    let i_bc = o.is / o.br * (e_bc - 1.0);
    let g_be = o.is / o.beta * e_be / vt_f;
    let g_bc = o.is / o.br * e_bc / vt_r;
    let ise = o.ise.expect("ISE");
    let isc = o.isc.expect("ISC");
    let i_le_be = ise * (v_be / (o.ne * vt)).exp_m1();
    let g_le_be = ise * (v_be / (o.ne * vt)).exp() / (o.ne * vt);
    let i_le_bc = isc * (v_bc / (o.nc * vt)).exp_m1();
    let g_le_bc = isc * (v_bc / (o.nc * vt)).exp() / (o.nc * vt);

    let got = bjt.evaluate(v_be, v_bc, vt);
    let close = |got: f64, want: f64, what: &str| {
        assert!(
            (got - want).abs() <= 1e-9 * want.abs().max(1e-18),
            "{what}: {got} vs {want}"
        )
    };
    close(got.i_b, i_be + i_bc + i_le_be + i_le_bc, "i_b");
    close(got.i_c, i_cc - i_bc - i_le_bc, "i_c");
    close(got.d_ib_dvbe, g_be + g_le_be, "d_ib_dvbe");
    close(got.d_ib_dvbc, g_bc + g_le_bc, "d_ib_dvbc");
    close(got.d_ic_dvbe, d_icc_dvbe, "d_ic_dvbe");
    close(got.d_ic_dvbc, d_icc_dvbc - g_bc - g_le_bc, "d_ic_dvbc");
}

/// The BC546B-like Gummel-Poon options with the full series-resistance
/// set (the vendor card's RB/IRB/RBM/RE/RC).
fn bc546_like() -> Bjt1Options {
    Bjt1Options {
        is: 1.822e-14,
        beta: 230.0,
        va: 105.0,
        ikf: Some(0.42),
        ise: Some(3.279e-14),
        ne: 1.906,
        br: 4.0,
        var: 2.5,
        ikr: Some(0.03),
        isc: Some(6.728e-15),
        nc: 1.242,
        rb: Some(250.0),
        irb: Some(1e-5),
        rbm: Some(40.0),
        re: Some(0.585),
        rc: Some(70.0),
        ..Bjt1Options::default()
    }
}

/// [Bjt1] the series-resistance wrap is self-consistent
///
/// **Given** BC546B-like options (RB=250 with IRB/RBM roll-off, RE=0.585,
/// RC=70) at forward-active biases
/// **When** the terminal evaluation runs through the resistive wrap
/// **Then** the returned currents satisfy the drop equations exactly - the
/// internal junction voltages reconstructed from the returned currents
/// with the base resistance frozen at the solution (`base_conductance` of
/// the re-evaluation, approached by fixed-point since it depends on the
/// currents) re-evaluate to the same currents within the inner-solve
/// tolerance
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt1/nonlinear.rs` - `resistive_wrap` (kills sign
///   flips and dropped resistance terms in the inner solve, and the
///   convergence loop)
///
/// **Characterization**
/// - The 2026-12-29 series-resistance work: ngspice stamps RB/RE/RC as
///   conductances between external and internal (prime) nodes; splice
///   eliminates them algebraically, so the terminal currents must close
///   the drop equations at the converged internal point.
///
/// Tags: [invariant,models,numerical]
#[test]
fn series_resistance_wrap_is_self_consistent() {
    let options = bc546_like();
    let bjt = Bjt1Bundle::new(
        Arc::from("Q1"),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("C"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("E"), Unit::Volt, 2)),
        Some(options.clone()),
        None,
    );
    let vt = 0.025;
    let re = options.re.expect("re");
    let rc = options.rc.expect("rc");
    [
        (0.8, 1.5, 0.0),
        (0.75, 3.0, 0.0),
        (0.7, 5.0, 0.0),
        (0.65, 2.0, 0.3),
    ]
    .into_iter()
    .for_each(|(vb, vc, ve)| {
        let x = [vb, vc, ve];
        let (currents, _, v) = bjt.terminal_model(&x, &x, vt);
        let v_be_ext = v[0] - v[2];
        let v_bc_ext = v[0] - v[1];
        let (i_b, i_c) = (currents[0], currents[1]);
        // The wrap freezes the base resistance at the external start
        // point (ngspice's per-outer-iterate freeze), so the drop
        // equations close exactly with rb0 = frozen_base_resistance of
        // the external-point evaluation - the same value the wrap and
        // the condensation use.
        let recheck = {
            let gp0 = bjt.evaluate(v_be_ext, v_bc_ext, vt);
            let rb0 = frozen_base_resistance(&options, &gp0);
            let v_be_int = (-re).mul_add(i_b + i_c, (-rb0).mul_add(i_b, v_be_ext));
            let v_bc_int = i_c.mul_add(rc, (-rb0).mul_add(i_b, v_bc_ext));
            bjt.evaluate(v_be_int, v_bc_int, vt)
        };
        let close = |got: f64, want: f64, what: &str| {
            assert!(
                (got - want).abs() <= 1e-6 * want.abs().max(1e-12),
                "{what} at ({vb}, {vc}, {ve}): {got} vs {want}"
            );
        };
        close(currents[0], recheck.i_b, "i_b closure");
        close(currents[1], recheck.i_c, "i_c closure");
    });
}

/// [Bjt1] the resistive terminal Jacobian matches numerical differentiation
///
/// **Given** (a) constant-RB options (no IRB, RBM defaults to RB) and (b)
/// BC546B-like options with the IRB/RBM roll-off, at forward-active biases
/// **When** the stamped terminal Jacobian is compared against central
/// finite differences of the terminal currents through the same wrap
/// **Then** every entry of both cases agrees tightly: in (a) the end-to-end
/// stamped path is the map (the base resistance is constant, so the map
/// is smooth); in (b) the finite differences hold the base resistance at
/// the center's frozen value - the stamp is the exact derivative of the
/// frozen-resistance map, which is what production freezes per call
/// (ngspice likewise drops d(RB)/dv from its stamp, so the end-to-end map
/// of a modulated RB is not differentiable at FD scale and is pinned by
/// the self-consistency test instead)
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt1/nonlinear.rs` - `solve3`, the condensation in
///   `resistive_wrap`, `base_conductance`, `frozen_base_resistance` (kills
///   arithmetic, sign and pivot mutations that survive the current-level
///   pins)
///
/// **Characterization**
/// - The implicit-function derivative of the eliminated internal-node
///   network; the finite differences run through the same wrap, so the
///   inner solve's tolerance is shared by both sides.
///
/// Tags: [mirror,models,numerical]
#[test]
fn resistive_jacobian_matches_numerical_differentiation() {
    let vt = 0.025;
    let h = 1e-6;
    let biases = [(0.8, 1.5, 0.0), (0.75, 3.0, 0.0), (0.7, 5.0, 0.0)];
    // (a) constant RB: end-to-end stamped path, tight tolerance.
    let constant_rb = Bjt1Options {
        is: 1.822e-14,
        beta: 230.0,
        va: 105.0,
        ikf: Some(0.42),
        ise: Some(3.279e-14),
        ne: 1.906,
        br: 4.0,
        var: 2.5,
        ikr: Some(0.03),
        isc: Some(6.728e-15),
        nc: 1.242,
        rb: Some(250.0),
        re: Some(0.585),
        rc: Some(70.0),
        ..Bjt1Options::default()
    };
    let bjt = Bjt1Bundle::new(
        Arc::from("Q1"),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("C"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("E"), Unit::Volt, 2)),
        Some(constant_rb),
        None,
    );
    biases.into_iter().for_each(|(vb, vc, ve)| {
        let x = [vb, vc, ve];
        let (_, jac, _) = bjt.terminal_model(&x, &x, vt);
        let column = |slot: usize| {
            let mut plus = x;
            plus[slot] += h;
            let mut minus = x;
            minus[slot] -= h;
            let (i_plus, _, _) = bjt.terminal_model(&plus, &x, vt);
            let (i_minus, _, _) = bjt.terminal_model(&minus, &x, vt);
            [
                (i_plus[0] - i_minus[0]) / (2.0 * h),
                (i_plus[1] - i_minus[1]) / (2.0 * h),
                (i_plus[2] - i_minus[2]) / (2.0 * h),
            ]
        };
        (0..3).for_each(|col| {
            let fd = column(col);
            (0..3).for_each(|row| {
                let label = format!("constant-rb jac[{row}][{col}] at ({vb}, {vc}, {ve})");
                assert_real_close(jac[row][col], fd[row], 1e-5, &label);
            });
        });
    });
    // (b) modulated RB: the frozen-resistance map, tight tolerance - the
    // finite differences hold the base resistance at the center value, so
    // they differentiate exactly the map the stamp differentiates.
    let modulated_rb = bc546_like();
    let currents_at = |x: [Numeric; 3], rb_frozen: Numeric| {
        let (v_be_ext, v_bc_ext) = (x[0] - x[2], x[0] - x[1]);
        let gp0 = eval_dispatch(&modulated_rb, v_be_ext, v_bc_ext, vt);
        let (gp, _, _, _) = resistive_wrap(&modulated_rb, v_be_ext, v_bc_ext, vt, gp0, rb_frozen);
        [gp.i_b, gp.i_c, -(gp.i_b + gp.i_c)]
    };
    biases.into_iter().for_each(|(vb, vc, ve)| {
        let x = [vb, vc, ve];
        let (v_be_ext, v_bc_ext) = (x[0] - x[2], x[0] - x[1]);
        let gp0 = eval_dispatch(&modulated_rb, v_be_ext, v_bc_ext, vt);
        let rb_frozen = frozen_base_resistance(&modulated_rb, &gp0);
        let (_, jac, _, _) = resistive_wrap(&modulated_rb, v_be_ext, v_bc_ext, vt, gp0, rb_frozen);
        let fd = |slot: usize| {
            let mut plus = x;
            plus[slot] += h;
            let mut minus = x;
            minus[slot] -= h;
            let (i_plus, i_minus) = (currents_at(plus, rb_frozen), currents_at(minus, rb_frozen));
            [
                (i_plus[0] - i_minus[0]) / (2.0 * h),
                (i_plus[1] - i_minus[1]) / (2.0 * h),
                (i_plus[2] - i_minus[2]) / (2.0 * h),
            ]
        };
        (0..3).for_each(|col| {
            let fd = fd(col);
            (0..3).for_each(|row| {
                let label = format!("modulated-rb jac[{row}][{col}] at ({vb}, {vc}, {ve})");
                assert_real_close(jac[row][col], fd[row], 1e-5, &label);
            });
        });
    });
}

/// [Bjt1] the base resistance follows ngspice's formulas
///
/// **Given** RB=250 with RBM=40 (a) without IRB at qb=2 and (b) with
/// IRB=1e-5 at the BC546-like base current
/// **When** the base conductance is evaluated
/// **Then** (a) is the charge-modulated resistance 40 + 210/qb and (b) is
/// the SPICE2 tan roll-off with the exact source constants
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt1/nonlinear.rs` - `base_conductance` (kills the
///   formula-structure and constant mutations)
///
/// **Characterization**
/// - Mirrors the ngspice `bjtload.c` expressions term by term; the
///   constants 14.59025 / 2.4317 are copied from the source and validated
///   end-to-end by the BC546B vendor comparison.
///
/// Tags: [contract,models,numerical]
#[test]
fn base_resistance_follows_ngspice_formulas() {
    let charge_modulated = Bjt1Options {
        rb: Some(250.0),
        rbm: Some(40.0),
        ..Bjt1Options::default()
    };
    let gx = base_conductance(&charge_modulated, 2.0, 1e-3).expect("conductance");
    assert!((gx - 1.0 / (40.0 + 210.0 / 2.0)).abs() <= 1e-12 * gx);

    let rolled_off = Bjt1Options {
        rb: Some(250.0),
        rbm: Some(40.0),
        irb: Some(1e-5),
        ..Bjt1Options::default()
    };
    let i_b: f64 = 2.4e-3;
    let arg1: f64 = (i_b / 1e-5).max(1e-9);
    let arg2: f64 = (-1.0 + 14.59025f64.mul_add(arg1, 1.0).sqrt()) / 2.4317 / arg1.sqrt();
    let tan_arg2: f64 = arg2.tan();
    let resistance: f64 = 40.0 + 3.0 * 210.0 * (tan_arg2 - arg2) / arg2 / tan_arg2 / tan_arg2;
    let gx_rolled = base_conductance(&rolled_off, 1.0, i_b).expect("conductance");
    assert!((gx_rolled - 1.0 / resistance).abs() <= 1e-12 * gx_rolled);

    // No RB stated: no base resistance, the intrinsic base merges.
    assert!(base_conductance(&Bjt1Options::default(), 1.0, 1e-3).is_none());
}

/// [Bjt1] zero-valued resistances mean no resistances
///
/// **Given** options with RB/RE/RC stated as 0
/// **When** the terminal evaluation runs
/// **Then** the stamps are bit-identical to the unstated case - the
/// resistive wrap is gated on strictly positive resistances
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt1/nonlinear.rs` - `has_resistances` (kills the
///   `> 0` -> `>= 0` boundary mutations, which would route zero-resistance
///   devices through the wrap)
///
/// **Characterization**
/// - ngspice treats RC/RE/RB 0 as no series resistance; the wrap's
///   algebra degenerates to it, but the direct path is cheaper and
///   bit-stable.
///
/// Tags: [invariant,models]
#[test]
fn zero_resistances_are_no_resistances() {
    let explicit_zero = Bjt1Options {
        rb: Some(0.0),
        re: Some(0.0),
        rc: Some(0.0),
        ..Bjt1Options::default()
    };
    let absent = Bjt1Options::default();
    let x = [0.75, 2.0, 0.0];
    let previous = [0.0, 0.0, 0.0];
    let bjt_zero = Bjt1Bundle::new(
        Arc::from("Q1"),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("C"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("E"), Unit::Volt, 2)),
        Some(explicit_zero),
        None,
    );
    let bjt_absent = Bjt1Bundle::new(
        Arc::from("Q2"),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("C"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("E"), Unit::Volt, 2)),
        Some(absent),
        None,
    );
    let (currents_zero, jac_zero, _) = bjt_zero.terminal_model(&x, &previous, 0.025);
    let (currents_absent, jac_absent, _) = bjt_absent.terminal_model(&x, &previous, 0.025);
    assert_eq!(currents_zero, currents_absent);
    assert_eq!(jac_zero, jac_absent);
}

/// Asserts a stamped real entry agrees with its oracle within `tol`.
fn assert_real_close(got: Numeric, want: Numeric, tol: Numeric, label: &str) {
    assert!(
        (got - want).abs() <= tol * want.abs().max(1e-12),
        "{label}: {got} vs {want}"
    );
}

/// Asserts a stamped complex entry agrees with its oracle within `tol`.
fn assert_complex_close(got: ComplexNumeric, want: ComplexNumeric, tol: Numeric, label: &str) {
    assert!(
        (got - want).norm() <= tol * want.norm().max(1e-12),
        "{label}: {got} vs {want}"
    );
}

/// Dense 3x3 real solve with partial pivoting (independent test oracle).
fn dense_solve3_real(m: &[[Numeric; 3]; 3], rhs: &[Numeric; 3]) -> [Numeric; 3] {
    let mut a = *m;
    let mut b = *rhs;
    (0..3).for_each(|col| {
        let pivot = (col..3).fold(col, |best, row| {
            if a[row][col].abs() > a[best][col].abs() {
                row
            } else {
                best
            }
        });
        a.swap(pivot, col);
        b.swap(pivot, col);
        (col + 1..3).for_each(|row| {
            let neg_factor = -(a[row][col] / a[col][col]);
            (col..3).for_each(|k| a[row][k] = neg_factor.mul_add(a[col][k], a[row][k]));
            b[row] = neg_factor.mul_add(b[col], b[row]);
        });
    });
    let mut x = [0.0; 3];
    (0..3).rev().for_each(|row| {
        x[row] = (b[row] - (row + 1..3).map(|k| a[row][k] * x[k]).sum::<Numeric>()) / a[row][row];
    });
    x
}

/// Dense 3x3 complex solve with partial pivoting (independent test oracle).
fn dense_solve3_complex(
    m: &[[ComplexNumeric; 3]; 3],
    rhs: &[ComplexNumeric; 3],
) -> [ComplexNumeric; 3] {
    let mut a = *m;
    let mut b = *rhs;
    (0..3).for_each(|col| {
        let pivot = (col..3).fold(col, |best, row| {
            if a[row][col].norm_sqr() > a[best][col].norm_sqr() {
                row
            } else {
                best
            }
        });
        a.swap(pivot, col);
        b.swap(pivot, col);
        (col + 1..3).for_each(|row| {
            let factor = a[row][col] / a[col][col];
            (col..3).for_each(|k| a[row][k] -= factor * a[col][k]);
            b[row] -= factor * b[col];
        });
    });
    let zero = Complex::new(0.0, 0.0);
    let mut x = [zero; 3];
    (0..3).rev().for_each(|row| {
        let rest: ComplexNumeric = (row + 1..3).map(|k| a[row][k] * x[k]).sum();
        x[row] = (b[row] - rest) / a[row][row];
    });
    x
}

/// Collects complex triplets into a 3x3 matrix keyed by slot indices.
fn matrix_from_complex_triplets(
    triples: &[(usize, usize, ComplexNumeric)],
) -> [[ComplexNumeric; 3]; 3] {
    let zero = Complex::new(0.0, 0.0);
    let mut m = [[zero; 3]; 3];
    triples.iter().for_each(|&(row, col, value)| {
        m[row][col] += value;
    });
    m
}

/// [Bjt1] the condensed AC admittance equals the direct network
///
/// **Given** a resistive Bjt1 small-signal model with distinct hand-picked
/// `gm`, `gpi`, `go`, `c_be`, `c_bc` and `R_t = [107.9, 70, 0.585]` at 1 MHz
/// **When** `bjt1_ac_condensed_triplets` is compared against a direct nodal
/// solve of the 6-node network (external terminals joined to the intrinsic
/// hybrid-π core by RB/RC/RE) driven by all three basis excitations
/// **Then** every entry of the 3x3 condensed admittance matches the physical
/// terminal currents; grounded terminals drop the right row/column, and
/// zero resistances give the uncondensed `hybrid_pi_triples` +
/// `bjt1_ac_reactive_triplets` sum
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt1/reactive.rs` - `bjt1_ac_condensed_triplets`,
///   `solve3_complex`, `bjt1_ac_params`'s `go` sign (kills `Y_int` entry,
///   pivot, column-scaling and row/column drop mutations)
/// - `src/models/store.rs` - `stamp_patterns` (the complex pattern must
///   include the Bjt1 terminal cross product)
///
/// **Characterization**
/// - Independent dense solve of the direct network with external Dirichlet
///   boundaries; the hybrid-π branch equations are written out by hand,
///   not reused from production.
///
/// Tags: [mirror,models,numerical]
#[test]
fn ac_condensation_matches_direct_network() {
    let p = BJTACParams {
        gm: 0.2,
        gpi: 0.0012,
        go: 6.05e-5,
        c_be: 1.026e-10,
        c_bc: 1.864e-14,
        c_cs: 0.0,
    };
    let r_t = [107.9, 70.0, 0.585];
    let freq = 1e6;
    let omega = 2.0 * NUMERIC_PI * freq;
    let y_be = Complex::new(0.0, omega * p.c_be);
    let y_bc = Complex::new(0.0, omega * p.c_bc);
    let z = Complex::new(0.0, 0.0);
    let one = Complex::new(1.0, 0.0);
    let real = |v: Numeric| Complex::new(v, 0.0);
    // Intrinsic nodal admittance from the branch equations
    // i_b = (gpi + y_be)(v_b - v_e) + y_bc(v_b - v_c),
    // i_c = gm(v_b - v_e) + go(v_c - v_e) - y_bc(v_b - v_c),
    // i_e = -(i_b + i_c).
    let y_int = [
        [real(p.gpi) + y_be + y_bc, -y_bc, -real(p.gpi) - y_be],
        [real(p.gm) - y_bc, real(p.go) + y_bc, -real(p.gm + p.go)],
        [
            -real(p.gpi + p.gm) - y_be,
            -real(p.go),
            real(p.gpi + p.gm + p.go) + y_be,
        ],
    ];
    let mut a = [[z; 3]; 3];
    (0..3).for_each(|row| {
        (0..3).for_each(|col| {
            a[row][col] = y_int[row][col] + if row == col { one / real(r_t[row]) } else { z };
        });
    });
    let mode = Bjt1AcMode {
        params: p,
        r_t,
        c_bc_external: 0.0,
        excess_phase_td: 0.0,
    };
    let stamps = bjt1_ac_condensed_triplets(Some(0), Some(1), Some(2), &mode, freq);
    let y_term = matrix_from_complex_triplets(stamps.as_slice());
    let basis = [[one, z, z], [z, one, z], [z, z, one]];
    basis.into_iter().enumerate().for_each(|(col, excitation)| {
        let rhs = std::array::from_fn(|row| one / real(r_t[row]) * excitation[row]);
        let v_int = dense_solve3_complex(&a, &rhs);
        let i_ext: [ComplexNumeric; 3] =
            std::array::from_fn(|row| (excitation[row] - v_int[row]) / real(r_t[row]));
        (0..3).for_each(|row| {
            let stamp = (0..3)
                .map(|k| y_term[row][k] * excitation[k])
                .sum::<ComplexNumeric>();
            assert!(
                (stamp - i_ext[row]).norm() <= 1e-9 * i_ext[row].norm().max(1e-12),
                "condensed AC row {row}, excitation {col}: {stamp} vs direct {i_ext:?}"
            );
        });
    });

    // Grounded emitter: only the (b, c) block is stamped.
    let ground_e = bjt1_ac_condensed_triplets(Some(0), Some(1), None, &mode, freq);
    assert_eq!(ground_e.as_slice().len(), 4);
    ground_e.as_slice().iter().for_each(|&(row, col, value)| {
        assert!((value - y_term[row][col]).norm() <= 1e-12 * value.norm().max(1e-12));
    });

    // Zero resistances: the condensation degenerates to the R-free split.
    let free = Bjt1AcMode {
        params: p,
        r_t: [0.0; 3],
        c_bc_external: 0.0,
        excess_phase_td: 0.0,
    };
    let free_stamps = bjt1_ac_condensed_triplets(Some(0), Some(1), Some(2), &free, freq);
    let mut free_split: Vec<(usize, usize, ComplexNumeric)> =
        hybrid_pi_triples(Some(0), Some(1), Some(2), &p)
            .as_slice()
            .iter()
            .map(|&(r, c, v)| (r, c, real(v)))
            .collect();
    let reactive = bjt1_ac_reactive_triplets(Some(0), Some(1), Some(2), &p, freq);
    free_split.extend(reactive.as_slice().iter().copied());
    let condensed = matrix_from_complex_triplets(free_stamps.as_slice());
    let split = matrix_from_complex_triplets(&free_split);
    (0..3).for_each(|row| {
        (0..3).for_each(|col| {
            let label = format!("R-free AC [{row}][{col}]");
            assert_complex_close(condensed[row][col], split[row][col], 1e-12, &label);
        });
    });
}

/// Independent 2x2 Newton solve of the intrinsic drop equations in
/// normalized junction-voltage space, with optional frozen capacitance
/// companions `[g_be, g_bc, h_be, h_bc]` and constant base resistance `rb`.
fn direct_drop_newton(
    options: &Bjt1Options,
    v_be_ext: Numeric,
    v_bc_ext: Numeric,
    vt: Numeric,
    r: [Numeric; 3],
    caps: Option<[Numeric; 4]>,
    start: (Numeric, Numeric),
) -> (Numeric, Numeric) {
    let [rb, rc, re] = r;
    let [g_be, g_bc, h_be, h_bc] = caps.unwrap_or([0.0; 4]);
    let mut v_be = start.0;
    let mut v_bc = start.1;
    let mut steps = 0usize;
    while steps < 256 {
        steps += 1;
        let gp = evaluate(options, v_be, v_bc, vt);
        let i_cap_be = g_be.mul_add(v_be, -h_be);
        let i_cap_bc = g_bc.mul_add(v_bc, -h_bc);
        let (i_b, i_c) = (gp.i_b + i_cap_be + i_cap_bc, gp.i_c - i_cap_bc);
        let f1 = (i_b + i_c).mul_add(re, i_b.mul_add(rb, v_be - v_be_ext));
        let f2 = i_c.mul_add(-rc, i_b.mul_add(rb, v_bc - v_bc_ext));
        let ab = [gp.d_ib_dvbe + g_be + g_bc, gp.d_ib_dvbc + g_bc];
        let ac = [gp.d_ic_dvbe - g_bc, gp.d_ic_dvbc + g_bc];
        let j11 = (ab[0] + ac[0]).mul_add(re, ab[0].mul_add(rb, 1.0));
        let j12 = (ab[1] + ac[1]).mul_add(re, ab[1] * rb);
        let j21 = ac[0].mul_add(-rc, ab[0] * rb);
        let j22 = ac[1].mul_add(-rc, ab[1].mul_add(rb, 1.0));
        let det = j12.mul_add(-j21, j11 * j22);
        if det.abs() <= 1e-300 {
            break;
        }
        let du_be = (f2.mul_add(j12, -f1 * j22) / det).clamp(-0.4, 0.4);
        let du_bc = (f1.mul_add(j21, -f2 * j11) / det).clamp(-0.4, 0.4);
        v_be = (v_be + du_be).min(0.9);
        v_bc = (v_bc + du_bc).min(0.9);
        if du_be.abs() + du_bc.abs() <= 1e-13 {
            break;
        }
    }
    (v_be, v_bc)
}

/// Direct 6-node linear-network solution of a resistive Bjt1 with frozen
/// capacitance companions: external nodes are connected to the intrinsic
/// nodes by RB/RC/RE and driven by Dirichlet voltages; returns the external
/// condensed Jacobian and companion RHS obtained by four direct solves.
fn direct_transient_network(
    options: &Bjt1Options,
    v_ext: [Numeric; 3],
    v_prev_ext: [Numeric; 3],
    coeffs: &CompanionCoeffs,
    vt: Numeric,
) -> ([[Numeric; 3]; 3], [Numeric; 3]) {
    let sign = options.transistor_type.sign();
    let rb = options.rb.filter(|r| *r > 0.0).unwrap_or(0.0);
    let rc = options.rc.filter(|r| *r > 0.0).unwrap_or(0.0);
    let re = options.re.filter(|r| *r > 0.0).unwrap_or(0.0);
    let r_inv = [1.0 / rb, 1.0 / rc, 1.0 / re];
    let external_junctions = |v: [Numeric; 3]| ((v[0] - v[2]) * sign, (v[0] - v[1]) * sign);
    let (v_be_ext, v_bc_ext) = external_junctions(v_ext);
    let (v_be_prev_ext, v_bc_prev_ext) = external_junctions(v_prev_ext);
    // DC internal voltages at the current and previous timepoints.
    let r = [rb, rc, re];
    let (v_be_dc, v_bc_dc) = direct_drop_newton(
        options,
        v_be_ext,
        v_bc_ext,
        vt,
        r,
        None,
        (v_be_ext, v_bc_ext),
    );
    let (v_be_prev, v_bc_prev) = direct_drop_newton(
        options,
        v_be_prev_ext,
        v_bc_prev_ext,
        vt,
        r,
        None,
        (v_be_prev_ext, v_bc_prev_ext),
    );
    let gp_dc = evaluate(options, v_be_dc, v_bc_dc, vt);
    let c_be = junction_capacitance(options.cje, options.vje, options.mje, options.fc, v_be_dc)
        + options.tf.map_or(0.0, |tf| tf * gp_dc.d_ife_dvbe);
    let c_bc = junction_capacitance(options.cjc, options.vjc, options.mjc, options.fc, v_bc_dc)
        + options.tr.map_or(0.0, |tr| tr * gp_dc.d_ire_dvbc);
    let caps = [
        coeffs.capacitor_conductance(c_be),
        coeffs.capacitor_conductance(c_bc),
        coeffs.capacitor_history_current(c_be, &[v_be_prev], 0.0),
        coeffs.capacitor_history_current(c_bc, &[v_bc_prev], 0.0),
    ];
    let (v_be, v_bc) = direct_drop_newton(
        options,
        v_be_ext,
        v_bc_ext,
        vt,
        r,
        Some(caps),
        (v_be_dc, v_bc_dc),
    );
    let gp = evaluate(options, v_be, v_bc, vt);
    let [g_be, g_bc, h_be, h_bc] = caps;
    let ab = [gp.d_ib_dvbe + g_be + g_bc, gp.d_ib_dvbc + g_bc];
    let ac = [gp.d_ic_dvbe - g_bc, gp.d_ic_dvbc + g_bc];
    let j_int = [
        [ab[0] + ab[1], -ab[1], -ab[0]],
        [ac[0] + ac[1], -ac[1], -ac[0]],
        [
            -(ab[0] + ab[1] + ac[0] + ac[1]),
            ab[1] + ac[1],
            ab[0] + ac[0],
        ],
    ];
    let i_cap_bc = g_bc.mul_add(v_bc, -h_bc);
    let i_cap_be = g_be.mul_add(v_be, -h_be);
    let (i_b, i_c) = (
        (gp.i_b + i_cap_be + i_cap_bc) * sign,
        (gp.i_c - i_cap_bc) * sign,
    );
    let currents_int = [i_b, i_c, -(i_b + i_c)];
    // Intrinsic nodal voltages in the reference v_e' = 0.
    let v_int = [v_be, v_be - v_bc, 0.0];
    let ieq_int: [Numeric; 3] = std::array::from_fn(|row| {
        currents_int[row]
            - (0..3)
                .map(|col| j_int[row][col] * v_int[col])
                .sum::<Numeric>()
    });
    // Internal KCL: (J_int + diag(1/R)) v_int = diag(1/R) v_ext - ieq_int.
    let mut a = [[0.0; 3]; 3];
    (0..3).for_each(|row| {
        (0..3).for_each(|col| {
            a[row][col] = j_int[row][col] + if row == col { r_inv[row] } else { 0.0 };
        });
    });
    let terminal_currents = |v_drive: [Numeric; 3]| {
        let rhs = std::array::from_fn(|row| r_inv[row].mul_add(v_drive[row], -ieq_int[row]));
        let v_internal = dense_solve3_real(&a, &rhs);
        std::array::from_fn(|row| r_inv[row] * (v_drive[row] - v_internal[row]))
    };
    let ieq_ext = terminal_currents([0.0; 3]);
    let basis = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let mut j_ext = [[0.0; 3]; 3];
    basis.into_iter().enumerate().for_each(|(col, drive)| {
        let column = terminal_currents(drive);
        (0..3).for_each(|row| j_ext[row][col] = column[row] - ieq_ext[row]);
    });
    (j_ext, ieq_ext)
}

/// [Bjt1] transient capacitance companions fold through series resistances
///
/// **Given** a resistive Bjt1 with constant RB/RC/RE and stated CJE/CJC/TF
/// at a non-DC timestep, plus a different previous timepoint
/// **When** `nonlinear_stamps_for` is compared against a direct 6-node
/// network solve (series resistors to the internal junctions carrying the
/// transport and capacitance-companion currents)
/// **Then** the condensed Jacobian and companion RHS agree, and the R-free
/// companion path stays bit-identical to direct terminal stamping
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt1/nonlinear.rs` - `CapCompanion`,
///   `resistive_wrap_inner`, `fold_capacitors_into_resistive_wrap`,
///   `previous_internal_junctions`, `nonlinear_stamps_for` (kills companion
///   conductance/history sign flips, routing companions around RB/RC/RE,
///   and dropping the previous-timepoint reconstruction)
///
/// **Characterization**
/// - Independent 2x2 Newton on the drop equations plus four dense solves of
///   the direct internal-KCL network; the companion freeze at the DC-wrap
///   internal voltage is shared with the production design.
///
/// Tags: [mirror,models,numerical]
#[test]
fn transient_capacitors_fold_through_series_resistances() {
    let mut options = bc546_like();
    options.irb = None;
    options.rbm = None;
    options.cje = Some(1.35e-14);
    options.cjc = Some(4.28e-14);
    options.tf = Some(5.088e-10);
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-9);
    let vt = 0.025;
    let x = [0.8, 3.0, 0.0];
    let previous = [0.78, 2.7, 0.0];
    let terminals = [Some(0), Some(1), Some(2)];
    let (jac_direct, ieq_direct) = direct_transient_network(&options, x, previous, &coeffs, vt);
    let (triples, pairs) =
        nonlinear_stamps_for(&options, terminals, &x, vt, &coeffs, &previous, &[0.0; 3]);
    let mut jac_stamped = [[0.0; 3]; 3];
    triples
        .as_slice()
        .iter()
        .for_each(|&(r, c, v)| jac_stamped[r][c] += v);
    let mut b_stamped = [0.0; 3];
    pairs
        .as_slice()
        .iter()
        .for_each(|&(r, v)| b_stamped[r] += v);
    (0..3).for_each(|row| {
        assert!(
            (b_stamped[row] + ieq_direct[row]).abs() <= 1e-9 * ieq_direct[row].abs().max(1e-15),
            "companion RHS row {row}: {} vs direct {}",
            b_stamped[row],
            ieq_direct[row]
        );
        (0..3).for_each(|col| {
            let label = format!("condensed Jacobian [{row}][{col}]");
            assert_real_close(jac_stamped[row][col], jac_direct[row][col], 1e-8, &label);
        });
    });

    // R-free path: capacitance companions are stamped directly at the
    // terminals, bit-identical to the pre-fold-in companion stamping.
    let free = Bjt1Options {
        rb: None,
        rc: None,
        re: None,
        ..options
    };
    let (_, (v_be, v_bc)) = junction_record(&free, terminals, &x, &previous, vt);
    let gp = eval_dispatch(&free, v_be, v_bc, vt);
    let c_be = junction_capacitance(free.cje, free.vje, free.mje, free.fc, v_be)
        + free.tf.map_or(0.0, |tf| tf * gp.d_ife_dvbe);
    let c_bc = junction_capacitance(free.cjc, free.vjc, free.mjc, free.fc, v_bc)
        + free.tr.map_or(0.0, |tr| tr * gp.d_ire_dvbc);
    let (_, pairs_free) =
        nonlinear_stamps_for(&free, terminals, &x, vt, &coeffs, &previous, &[0.0; 3]);
    let history = |cap: Numeric, a: Option<usize>, b: Option<usize>| {
        let v_prev = a.map_or(0.0, |i| previous[i]) - b.map_or(0.0, |i| previous[i]);
        coeffs.capacitor_history_current(cap, &[v_prev], 0.0)
    };
    let expected_history = [
        history(c_be, Some(0), Some(2)),
        history(c_bc, Some(0), Some(1)),
    ];
    assert_eq!(pairs_free.as_slice().len(), 7);
    assert_eq!(pairs_free.as_slice()[3].0, 0);
    assert!((pairs_free.as_slice()[3].1 - expected_history[0]).abs() <= 1e-18);
    assert_eq!(pairs_free.as_slice()[4].0, 2);
    assert!((pairs_free.as_slice()[4].1 + expected_history[0]).abs() <= 1e-18);
    assert_eq!(pairs_free.as_slice()[5].0, 0);
    assert!((pairs_free.as_slice()[5].1 - expected_history[1]).abs() <= 1e-18);
    assert_eq!(pairs_free.as_slice()[6].0, 1);
    assert!((pairs_free.as_slice()[6].1 + expected_history[1]).abs() <= 1e-18);
}

#[test]
fn cjs_reverse_bias_voltage_uses_negative_collector_substrate_voltage() {
    // 3-terminal NPN, substrate grounded: junction voltage is Vp-Vn = 0-Vc.
    // Reverse-biased Vc=3V => vj_arg = -3V, so C = CJS/(1 - (-3/VJS))^MJS.
    let c = junction_capacitance(Some(5e-12), 0.75, 0.33, 0.0, -3.0);
    let expected = 5e-12 / 5.0f64.powf(0.33);
    assert!((c - expected).abs() <= 1e-24);
}

#[test]
fn cjs_grounded_collector_capacitance_adds_susceptance() {
    // Hand-derived: CJS is collector-substrate depletion cap; substrate
    // defaults to ground for 3-terminal Q. Adds j*omega*CJS from collector
    // to ground (diagonal on collector only).
    let base_params = BJTACParams {
        gm: 0.01,
        gpi: 0.001,
        go: 1e-5,
        c_be: 1e-12,
        c_bc: 2e-13,
        c_cs: 0.0,
    };
    let with_cs = BJTACParams {
        c_cs: 3e-12,
        ..base_params
    };
    let freq = 1e6;
    let omega = 2.0 * NUMERIC_PI * freq;
    let y_cs = Complex::new(0.0, omega * 3e-12);
    let y0 = matrix_from_complex_triplets(
        bjt1_ac_condensed_triplets(
            Some(0),
            Some(1),
            Some(2),
            &Bjt1AcMode {
                params: base_params,
                r_t: [0.0; 3],
                c_bc_external: 0.0,
                excess_phase_td: 0.0,
            },
            freq,
        )
        .as_slice(),
    );
    let y1 = matrix_from_complex_triplets(
        bjt1_ac_condensed_triplets(
            Some(0),
            Some(1),
            Some(2),
            &Bjt1AcMode {
                params: with_cs,
                r_t: [0.0; 3],
                c_bc_external: 0.0,
                excess_phase_td: 0.0,
            },
            freq,
        )
        .as_slice(),
    );
    let mut expected = y0;
    expected[1][1] += y_cs;
    (0..3).for_each(|r| {
        (0..3).for_each(|c| {
            assert!((y1[r][c] - expected[r][c]).norm() <= 1e-18);
        });
    });
    let yr = matrix_from_complex_triplets(
        bjt1_ac_reactive_triplets(Some(0), Some(1), Some(2), &with_cs, freq).as_slice(),
    );
    assert!(omega.mul_add(-3.2e-12, yr[1][1].im).abs() <= 1e-18);
    assert!(yr[1][1].re.abs() <= 1e-18);
}

#[test]
fn xcjc_external_bc_capacitance_stamps_directly_at_external_terminals() {
    // Hand-derived: XCJC splits CJC depletion. The (1-XCJC) portion is
    // stamped directly at the external b-c terminals as susceptance
    // j*omega*C_ext, in parallel with the condensed intrinsic network.
    let p = BJTACParams {
        gm: 0.01,
        gpi: 0.001,
        go: 1e-5,
        c_be: 1e-12,
        c_bc: 2e-13,
        c_cs: 0.0,
    };
    let freq = 1e6;
    let omega = 2.0 * NUMERIC_PI * freq;
    let y_ext = Complex::new(0.0, omega * 3e-13);
    let base = Bjt1AcMode {
        params: p,
        r_t: [100.0, 10.0, 1.0],
        c_bc_external: 0.0,
        excess_phase_td: 0.0,
    };
    let split = Bjt1AcMode {
        params: p,
        r_t: [100.0, 10.0, 1.0],
        c_bc_external: 3e-13,
        excess_phase_td: 0.0,
    };
    let y_base = matrix_from_complex_triplets(
        bjt1_ac_condensed_triplets(Some(0), Some(1), Some(2), &base, freq).as_slice(),
    );
    let y_split = matrix_from_complex_triplets(
        bjt1_ac_condensed_triplets(Some(0), Some(1), Some(2), &split, freq).as_slice(),
    );
    let mut expected = y_base;
    expected[0][0] += y_ext;
    expected[1][1] += y_ext;
    expected[0][1] -= y_ext;
    expected[1][0] -= y_ext;
    (0..3).for_each(|r| {
        (0..3).for_each(|c| {
            assert!((y_split[r][c] - expected[r][c]).norm() <= 1e-18);
        });
    });
}

#[test]
fn xtf_vtf_itf_modulates_forward_transit_time_like_ngspice() {
    // ngspice 27C, IS=1e-14 BF=100 TF=1e-7, VBE=0.8 VCE=2.0 => VBC=-1.2
    // ngspice reports: gm=10.47094, cpi_base=1.047094e-06, qbe_base=2.708300e-08
    // XTF=2,VTF=2,ITF=0.01 => qbe=6.029363e-08 (ratio 2.2262)
    // XTF=2,VTF=0,ITF=0.01 => qbe=7.746010e-08 (ratio 2.8602)
    // XTF=2,VTF=2,ITF=0    => qbe=6.279142e-08 (ratio 2.3185)
    let v_bc = -1.2;
    let i_f = 0.27083;
    let tf0 = super::nonlinear::effective_tf(
        &Bjt1Options {
            tf: Some(1e-7),
            ..Bjt1Options::default()
        },
        v_bc,
        i_f,
    );
    let tfa = super::nonlinear::effective_tf(
        &Bjt1Options {
            tf: Some(1e-7),
            xtf: Some(2.0),
            vtf: Some(2.0),
            itf: Some(0.01),
            ..Bjt1Options::default()
        },
        v_bc,
        i_f,
    );
    let tfb = super::nonlinear::effective_tf(
        &Bjt1Options {
            tf: Some(1e-7),
            xtf: Some(2.0),
            vtf: Some(0.0),
            itf: Some(0.01),
            ..Bjt1Options::default()
        },
        v_bc,
        i_f,
    );
    let tfc = super::nonlinear::effective_tf(
        &Bjt1Options {
            tf: Some(1e-7),
            xtf: Some(2.0),
            vtf: Some(2.0),
            itf: Some(0.0),
            ..Bjt1Options::default()
        },
        v_bc,
        i_f,
    );
    assert!((tf0 - 1e-7).abs() <= 1e-20);
    assert!((tfa / tf0 - 2.2262).abs() <= 5e-4);
    assert!((tfb / tf0 - 2.8602).abs() <= 5e-4);
    assert!((tfc / tf0 - 2.3185).abs() <= 5e-4);
}

#[test]
fn temperature_scaling_matches_ngspice_tlev0_tlevc0() {
    // ngspice bjttemp.c (TLEV=0,TLEVC=0), TNOM=27C=300.15K, TEMP=50C=323.15K.
    // Hand-derived from the same formula: IS*=exp(EG*ratio1/VT + XTI*ln(T/TNOM)),
    // BF*=exp(XTB*ln(T/TNOM)), junctions via pbo/gma silicon-bandgap formula.
    let mut o = Bjt1Options {
        is: 1e-14,
        beta: 100.0,
        br: 2.0,
        ise: None,
        isc: None,
        eg: 1.11,
        xti: 3.0,
        xtb: 1.5,
        tnom: 300.15,
        cje: Some(1e-12),
        vje: 0.75,
        mje: 0.33,
        cjc: Some(1e-12),
        vjc: 0.75,
        mjc: 0.33,
        cjs: Some(0.0),
        vjs: 0.75,
        mjs: 0.0,
        ..Bjt1Options::default()
    };
    super::bjt1_apply_temperature(&mut o, 323.15);
    assert!((o.is - 2.646_887_855_416_281e-13).abs() <= 1e-24);
    assert!((o.beta - 111.711_714_920_505_09).abs() <= 1e-9);
    assert!((o.br - 2.234_234_298_410_102).abs() <= 1e-12);
    assert!((o.vje - 0.709_545_575_084_666_2).abs() <= 1e-12);
    assert!((o.cje.unwrap() - 1.020_835_948_351_781_6e-12).abs() <= 1e-24);
    assert!((o.vjc - 0.709_545_575_084_666_2).abs() <= 1e-12);
    assert!((o.cjc.unwrap() - 1.020_835_948_351_781_6e-12).abs() <= 1e-24);
    assert!(o.cjs.unwrap().abs() <= 1e-30);
}

#[test]
fn temperature_scaled_dc_matches_ngspice_operating_point() {
    // ngspice .temp 50, TNOM 27: IS=1e-14 BF=100 VAF=100 EG=1.11 XTI=3 XTB=1.5
    // CJC=1e-12 VJC=0.75 MJC=0.33, VBE=0.7 VBC=0.6748642 => saturated.
    // ngspice: ic=4.974864e-03, ib=8.133157e-03.
    let mut o = Bjt1Options {
        is: 1e-14,
        beta: 100.0,
        va: 100.0,
        eg: 1.11,
        xti: 3.0,
        xtb: 1.5,
        tnom: 300.15,
        cjc: Some(1e-12),
        vjc: 0.75,
        mjc: 0.33,
        ..Bjt1Options::default()
    };
    super::bjt1_apply_temperature(&mut o, 323.15);
    let vt = 323.15 * crate::spot::KB / crate::spot::ELE_CHRG;
    let gp = evaluate(&o, 0.7, 0.674_864_2, vt);
    assert!((gp.i_c - 4.974_864e-3).abs() <= 2e-5);
    assert!((gp.i_b - 8.133_157e-3).abs() <= 2e-5);
}

fn kull_irci_ref(
    vrci: f64,
    vbci: f64,
    vbcx: f64,
    vt: f64,
    rco: f64,
    gamma: f64,
    vo: f64,
) -> (f64, f64, f64, f64) {
    let gmin = 1e-12_f64;
    let kbci = gamma.mul_add((vbci / vt).exp(), 1.0).sqrt();
    let kbcx = gamma.mul_add((vbcx / vt).exp(), 1.0).sqrt();
    if vrci > 0.0 {
        let kbci_dvbci = gamma * (vbci / vt).exp() / (2.0 * vt * kbci);
        let kbcx_dvbcx = gamma * (vbcx / vt).exp() / (2.0 * vt * kbcx);
        let rkp1 = (1.0 + kbci) / (1.0 + kbcx);
        let rkp1_dvbci = kbci_dvbci / (1.0 + kbcx);
        let rkp1_dvbcx = -(1.0 + kbci) * kbcx_dvbcx / ((kbcx + 1.0) * (kbcx + 1.0));
        let xvar1 = rkp1.ln();
        let vcorr = vt * (kbci - kbcx - xvar1);
        let vcorr_dvbci = vt * (kbci_dvbci - rkp1_dvbci / rkp1);
        let vcorr_dvbcx = vt * (-kbcx_dvbcx - rkp1_dvbcx / rkp1);
        let i_ohm = (vrci + vcorr) / rco;
        let i_ohm_dvrci = 1.0 / rco;
        let i_ohm_dvbci = vcorr_dvbci / rco;
        let i_ohm_dvbcx = vcorr_dvbcx / rco;
        let quot = vrci.abs() + vo;
        let quot_dvrci = 1.0;
        let irci = gmin.mul_add(vrci, vo * i_ohm / quot);
        let irci_dvrci =
            vo * i_ohm_dvrci.mul_add(quot, -(i_ohm * quot_dvrci)) / (quot * quot) + gmin;
        let irci_dvbci = vo * i_ohm_dvbci / quot;
        let irci_dvbcx = vo * i_ohm_dvbcx / quot;
        (irci, irci_dvrci, irci_dvbci, irci_dvbcx)
    } else {
        let g = 1.0 / rco + gmin;
        (vrci * g, g, 0.0, 0.0)
    }
}

#[test]
fn kull_quasisaturation_irci_matches_ngspice_formula() {
    // ngspice bjtload.c Kull quasisaturation (vrci > 0 branch), hand-computed.
    let (irci, dvrci, dvbci, dvbcx) = kull_irci_ref(0.5, 0.2, 0.1, 25.85e-3, 5.0, 1e-11, 10.0);
    assert!((irci - 0.095_238_095_266_212_77).abs() <= 1e-15);
    assert!((dvrci - 0.181_405_895_689_979_75).abs() <= 1e-15);
    assert!((dvbci - 1.091_170_832_187_669e-9).abs() <= 1e-21);
    assert!((dvbcx - (-2.279_484_944_097_839_3e-11)).abs() <= 1e-23);
    // vrci <= 0 => linear RCO path.
    let (irci2, dvrci2, dvbci2, dvbcx2) = kull_irci_ref(-0.2, 0.2, 0.1, 25.85e-3, 5.0, 1e-11, 10.0);
    let g = 1.0 / 5.0 + 1e-12;
    assert!(((-0.2f64).mul_add(-g, irci2)).abs() <= 1e-15);
    assert!((dvrci2 - g).abs() <= 1e-15);
    assert_eq!(dvbci2, 0.0);
    assert_eq!(dvbcx2, 0.0);
}

#[test]
fn ptf_transient_excess_phase_uses_ngspice_weil_state() {
    // ngspice bjtload.c (Weil excess phase):
    // arg1=dt/td, arg2=3*arg1, arg1=arg2*arg1, denom=1+arg1+arg2, arg3=arg1/denom
    // cc=(state1*(1+dt/dtOld+arg2)-state2*dt/dtOld)/denom
    // cexbc = cc + cbe*arg3/qb, gex = gbe*arg3
    // Uninitialized or steady-state history at same bias => cexbc==i_f.
    let options = Bjt1Options {
        is: 1e-14,
        beta: 100.0,
        tf: Some(2e-9),
        ptf: Some(50.0),
        ..Bjt1Options::default()
    };
    let vt = 25.85e-3;
    let terminals = [Some(0), Some(1), Some(2)];
    let x = [0.7, 5.0, 0.0];
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 0.2e-9);
    let previous = [0.0; 3];
    let p0 = nonlinear_stamps_for(&options, terminals, &x, vt, &coeffs, &previous, &[0.0; 3])
        .1
        .as_slice()
        .iter()
        .find(|(n, _)| *n == 1)
        .unwrap()
        .1;
    let vbe: f64 = 0.7;
    let i_f = options.is * (vbe / vt).exp_m1();
    let state = [i_f, i_f, 0.2e-9];
    let p1 = nonlinear_stamps_for(&options, terminals, &x, vt, &coeffs, &previous, &state)
        .1
        .as_slice()
        .iter()
        .find(|(n, _)| *n == 1)
        .unwrap()
        .1;
    assert!((p0 - p1).abs() <= 1e-12);

    // A lagging history (previous cexbc lower than i_f) must reduce collector current.
    // Pair is -ieq, so reduced collector current => less negative pair value.
    let lag_state = [i_f * 0.5, i_f * 0.5, 0.2e-9];
    let p2 = nonlinear_stamps_for(&options, terminals, &x, vt, &coeffs, &previous, &lag_state)
        .1
        .as_slice()
        .iter()
        .find(|(n, _)| *n == 1)
        .unwrap()
        .1;
    assert!(p2 > p1);
}

#[test]
fn ptf_excess_phase_rotates_gm_in_ac_stamp_like_ngspice() {
    // ngspice bjtacld.c: td=(PTF*pi/180)*TF, arg=td*omega,
    // gm'=(gm+go)*cos(arg)-go, xgm=-(gm+go)*sin(arg). AC-only.
    let tf = 1e-6;
    let ptf_deg: f64 = 30.0;
    let td = ptf_deg.to_radians() * tf;
    let freq = 100_000.0;
    let omega = 2.0 * std::f64::consts::PI * freq;
    let (gm, go, gpi) = (0.01, 0.001, 0.002);
    let params = BJTACParams {
        gm,
        gpi,
        go,
        c_be: 0.0,
        c_bc: 0.0,
        c_cs: 0.0,
    };
    let mode = Bjt1AcMode {
        params,
        r_t: [0.0; 3],
        c_bc_external: 0.0,
        excess_phase_td: td,
    };
    let y = bjt1_ac_condensed_triplets(Some(0), Some(1), Some(2), &mode, freq);
    let arg = td * omega;
    let g = gm + go;
    let gm_eff = g.mul_add(arg.cos(), -go);
    let xgm = -(g * arg.sin());
    let cb = y
        .as_slice()
        .iter()
        .find(|(r, c, _)| *r == 1 && *c == 0)
        .unwrap()
        .2;
    assert!((cb.re - gm_eff).abs() <= 1e-15);
    assert!((cb.im - xgm).abs() <= 1e-15);
    let ce = y
        .as_slice()
        .iter()
        .find(|(r, c, _)| *r == 1 && *c == 2)
        .unwrap()
        .2;
    assert!((ce.re + (gm_eff + go)).abs() <= 1e-15);
    assert!((ce.im + xgm).abs() <= 1e-15);
}
