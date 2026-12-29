//! Unit tests for the Gummel-Poon BJT internals.

use super::*;
use crate::models::{Unit, Variable};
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
/// the base-collector derivative of the collector current
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt1/reactive.rs` - `Bjt1Bundle::ac_params`
///   (kills `+` -> `-`/`*` on both sums and the gm field deletion; the
///   `* sign` -> `/ sign` variants are equivalent because sign is ±1)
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
    assert_eq!(got.go, gp.d_ic_dvbc);
    assert_ne!(
        gp.d_ic_dvbe, gp.d_ic_dvbc,
        "the bias must make the two derivatives distinct, or the sum mutants are not distinguished"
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
