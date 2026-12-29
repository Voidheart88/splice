//! Unit tests for the mos0 nonlinear core equations.

use super::*;

/// Assert the channel-equation triple against the hand-computed soft-clamp
/// form.
fn assert_channel(v_ov: f64, v_ds: f64, kp: f64, lambda: f64) {
    let (i_ds, g_ds, g_m) = channel_equation(v_ov, v_ds, kp, lambda);

    let delta = (0.05 * v_ov).max(1e-3);
    let delta_prime: f64 = if 0.05 * v_ov > 1e-3 { 0.05 } else { 0.0 };
    let u = (v_ov - v_ds) / delta;
    let (sigma, softplus) = if u > 30.0 {
        (1.0, u)
    } else {
        let e = u.exp();
        (e / (1.0 + e), e.ln_1p())
    };
    let v_ds_eff = delta.mul_add(-softplus, v_ov);
    let clm = lambda.mul_add(v_ds, 1.0);
    let base = kp * v_ov.mul_add(v_ds_eff, -(v_ds_eff * v_ds_eff / 2.0));
    let want_i = base * clm;
    let want_gds = (kp * (v_ov - v_ds_eff) * sigma).mul_add(clm, base * lambda);
    let d_vdse_d_ov = delta_prime.mul_add(sigma.mul_add(u, -softplus), 1.0 - sigma);
    let want_gm = kp * ((v_ov - v_ds_eff).mul_add(d_vdse_d_ov, v_ds_eff)) * clm;

    let close = |got: f64, want: f64| {
        assert!(
            (got - want).abs() <= 1e-13 * want.abs().max(1e-15),
            "{got} vs {want} (v_ov={v_ov}, v_ds={v_ds})"
        )
    };
    close(i_ds, want_i);
    close(g_ds, want_gds);
    close(g_m, want_gm);
}

/// [Mos0Bundle] the channel equation matches the soft-clamp form
///
/// **Given** bias points in the normal region, exactly at u = 30, in the
/// overflow branch, and with the smoothing width above and at its floor
/// **When** `channel_equation` is evaluated
/// **Then** i_ds, g_ds and g_m match the hand-computed formulas
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/nonlinear.rs` - `channel_equation`
///   (kills the arithmetic replacements, the `u > 30` guard variants and both
///   `delta_prime` branches)
///
/// **Characterization**
/// - The expected soft-clamp formula is re-implemented in the test, so it
/// - mirrors production math rather than an external oracle.
///
/// Tags: [mirror,models,numerical]
#[test]
fn channel_equation_matches_soft_clamp() {
    assert_channel(0.5, 0.2, 1e-4, 0.02); // general, delta from v_ov
    assert_channel(0.5, -0.25, 1e-4, 0.02); // u = 30 exactly
    assert_channel(2.0, -1.5, 1e-4, 0.02); // u = 35, overflow branch
    assert_channel(0.01, 0.0, 1e-4, 0.02); // delta_prime = 0 (floor width)
    assert_channel(0.02, 0.0, 1e-4, 0.02); // delta_prime boundary
}

/// [Mos0Bundle] LEVEL 1 is cutoff at zero overdrive and matches the channel
/// equation otherwise
///
/// **Given** v_ov = 0 exactly, then a forward-bias point
/// **When** `level1_current` is evaluated
/// **Then** the cutoff tuple is exactly (0, 1e-12, 1e-12, 1e-12) and the
/// forward values equal the channel equation
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/nonlinear.rs` - `level1_current`
///   (kills `<=` -> `<` at the cutoff boundary and the tuple replacements)
///
/// **Characterization**
/// - Cutoff tuple is exact, but the forward expectation calls the same channel_equation it composes.
///
/// Tags: [mirror,models,boundary]
#[test]
fn level1_is_cutoff_at_zero_and_matches_channel() {
    let mos = Mos0Bundle::new(
        Arc::from("M1"),
        Some(Variable::new(Arc::from("G"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("D"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("S"), Unit::Volt, 2)),
        None,
        None,
    );
    assert_eq!(
        level1_current(mos.options(), 0.0, 1.0, 1e-4, 0.0),
        (0.0, 1e-12, 1e-12, 1e-12)
    );

    let (i_ds, g_ds, g_m) = channel_equation(1.0, 0.5, 1e-4, 0.02);
    let got = level1_current(mos.options(), 1.0, 0.5, 1e-4, 0.02);
    assert_eq!(got.0, i_ds);
    assert_eq!(got.1, g_ds.max(1e-12));
    assert_eq!(got.2, g_m.max(1e-12));
    assert_eq!(got.3, 1e-12);
}

/// [Mos0Bundle] LEVEL 2 adds the body transconductance
///
/// **Given** GAMMA=0.5, PHI=0.7 at v_bs=0.2 and a forward-bias point
/// **When** `level2_current` is evaluated, then at exactly zero overdrive
/// **Then** g_mb = g_m*GAMMA/(2*sqrt(PHI-v_bs)) and zero overdrive is cutoff
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/nonlinear.rs` - `level2_current`
///   (kills `phi - v_bs` arithmetic, the g_mb multiplications/division and
///   `<=` -> `>` at the cutoff boundary)
///
/// **Characterization**
/// - g_mb is hand-computed, but i/gm/gds expectations come from production channel_equation.
///
/// Tags: [mirror,models,boundary]
#[test]
fn level2_adds_body_transconductance() {
    let opts = Mos0Options {
        gamma: Some(0.5),
        phi: 0.7,
        ..Mos0Options::default()
    };
    let mos = Mos0Bundle::new(
        Arc::from("M1"),
        Some(Variable::new(Arc::from("G"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("D"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("S"), Unit::Volt, 2)),
        None,
        Some(opts),
    );
    let (i_ds, g_ds, g_m) = channel_equation(2.0, 0.5, 1e-4, 0.02);
    let got = level2_current(mos.options(), 2.0, 0.5, 0.2, 1e-4, 0.02);
    assert_eq!(got.0, i_ds);
    assert_eq!(got.1, g_ds.max(1e-12));
    assert_eq!(got.2, g_m.max(1e-12));
    let g_mb = g_m * 0.5 / (2.0 * (0.7f64 - 0.2).sqrt());
    assert!((got.3 - g_mb).abs() < g_mb * 1e-12, "{} vs {g_mb}", got.3);

    assert_eq!(
        level2_current(mos.options(), 0.0, 1.0, 0.0, 1e-4, 0.0),
        (0.0, 1e-12, 1e-12, 1e-12)
    );
}

/// [Mos0Bundle] LEVEL 3 applies mobility and velocity saturation
///
/// **Given** THETA=0.1, DELTA=0.05, GAMMA=0.5 at a forward-bias point
/// **When** `level3_current` is evaluated, then at exactly zero overdrive
/// **Then** it equals the channel equation at
/// kp/(1+THETA*v_ov) and v_ds/(1+DELTA*v_ds), with the body term, and zero
/// overdrive is cutoff
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/nonlinear.rs - `level3_current`
///   (kills the `/` and `*` replacements in both factors and the cutoff
///   boundary)
///
/// **Characterization**
/// - Same composition style: expected channel values call production channel_equation, g_mb is hand-derived.
///
/// Tags: [mirror,models,numerical]
#[test]
fn level3_applies_mobility_and_velocity_saturation() {
    let opts = Mos0Options {
        gamma: Some(0.5),
        phi: 0.7,
        theta: Some(0.1),
        delta: Some(0.05),
        ..Mos0Options::default()
    };
    let mos = Mos0Bundle::new(
        Arc::from("M1"),
        Some(Variable::new(Arc::from("G"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("D"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("S"), Unit::Volt, 2)),
        None,
        Some(opts),
    );
    let mobility = 1.0 / 0.1f64.mul_add(2.0, 1.0);
    let v_ds_eff = 0.5 / 0.05f64.mul_add(0.5, 1.0);
    let (i_ds, g_ds, g_m) = channel_equation(2.0, v_ds_eff, 1e-4 * mobility, 0.02);
    let got = level3_current(mos.options(), 2.0, 0.5, 0.2, 1e-4, 0.02);
    assert_eq!(got.0, i_ds);
    assert_eq!(got.1, g_ds.max(1e-12));
    assert_eq!(got.2, g_m.max(1e-12));
    let g_mb = g_m * 0.5 / (2.0 * (0.7f64 - 0.2).sqrt());
    assert!((got.3 - g_mb).abs() < g_mb * 1e-12, "{} vs {g_mb}", got.3);

    assert_eq!(
        level3_current(mos.options(), 0.0, 1.0, 0.0, 1e-4, 0.0),
        (0.0, 1e-12, 1e-12, 1e-12)
    );
}
