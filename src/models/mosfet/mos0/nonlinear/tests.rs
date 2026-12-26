//! Unit tests for the mos0 nonlinear core equations.

use super::*;

/// Assert the channel-equation triple against the hand-computed soft-clamp
/// form.
fn assert_channel(v_ov: f64, v_ds: f64, kp: f64, lambda: f64) {
    let (i_ds, g_ds, g_m) = Mos0Bundle::channel_equation(v_ov, v_ds, kp, lambda);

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
/// - `src/models/mosfet/mos0/nonlinear.rs` - `Mos0Bundle::channel_equation`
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
/// - `src/models/mosfet/mos0/nonlinear.rs` - `Mos0Bundle::level1_current`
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
        mos.level1_current(0.0, 1.0, 1e-4, 0.0),
        (0.0, 1e-12, 1e-12, 1e-12)
    );

    let (i_ds, g_ds, g_m) = Mos0Bundle::channel_equation(1.0, 0.5, 1e-4, 0.02);
    let got = mos.level1_current(1.0, 0.5, 1e-4, 0.02);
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
/// - `src/models/mosfet/mos0/nonlinear.rs` - `Mos0Bundle::level2_current`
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
        Some(opts.clone()),
    );
    let (i_ds, g_ds, g_m) = Mos0Bundle::channel_equation(2.0, 0.5, 1e-4, 0.02);
    let got = mos.level2_current(2.0, 0.5, 0.2, 1e-4, 0.02, &opts);
    assert_eq!(got.0, i_ds);
    assert_eq!(got.1, g_ds.max(1e-12));
    assert_eq!(got.2, g_m.max(1e-12));
    let g_mb = g_m * 0.5 / (2.0 * (0.7f64 - 0.2).sqrt());
    assert!((got.3 - g_mb).abs() < g_mb * 1e-12, "{} vs {g_mb}", got.3);

    assert_eq!(
        mos.level2_current(0.0, 1.0, 0.0, 1e-4, 0.0, &opts),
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
/// - `src/models/mosfet/mos0/nonlinear.rs - `Mos0Bundle::level3_current`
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
        Some(opts.clone()),
    );
    let mobility = 1.0 / 0.1f64.mul_add(2.0, 1.0);
    let v_ds_eff = 0.5 / 0.05f64.mul_add(0.5, 1.0);
    let (i_ds, g_ds, g_m) = Mos0Bundle::channel_equation(2.0, v_ds_eff, 1e-4 * mobility, 0.02);
    let got = mos.level3_current(2.0, 0.5, 0.2, 1e-4, 0.02, &opts);
    assert_eq!(got.0, i_ds);
    assert_eq!(got.1, g_ds.max(1e-12));
    assert_eq!(got.2, g_m.max(1e-12));
    let g_mb = g_m * 0.5 / (2.0 * (0.7f64 - 0.2).sqrt());
    assert!((got.3 - g_mb).abs() < g_mb * 1e-12, "{} vs {g_mb}", got.3);

    assert_eq!(
        mos.level3_current(0.0, 1.0, 0.0, 1e-4, 0.0, &opts),
        (0.0, 1e-12, 1e-12, 1e-12)
    );
}

/// Assert the companion-current stamps of `eval` against the hand-computed
/// assembly (channel plus both bulk junctions).
fn assert_pairs_exact(mos: &Mos0Bundle, eval: &MosEvaluation, previous: [f64; 4], is: f64) {
    let vt = 0.02585;
    let pairs = mos.pairs_from(eval, vt, &CompanionCoeffs::dc(), &previous);

    let (v_bd_j, v_bs_j) = if is > 0.0 {
        (
            pnjlim(eval.v_bd, previous[3] - previous[1], vt, is),
            pnjlim(eval.v_bs, previous[3] - previous[2], vt, is),
        )
    } else {
        (eval.v_bd, eval.v_bs)
    };
    let junction = |v: f64| {
        if is > 0.0 && v > -5.0 * vt {
            let (e, derivative) = limited_exp_with_derivative(v / vt);
            (is * (e - 1.0), is / vt * derivative)
        } else {
            (0.0, 0.0)
        }
    };
    let (i_bd, g_bd) = junction(v_bd_j);
    let (i_bs, g_bs) = junction(v_bs_j);
    let ieq_bd = Numeric::mul_add(g_bd, -v_bd_j, i_bd);
    let ieq_bs = Numeric::mul_add(g_bs, -v_bs_j, i_bs);
    let g_s = eval.g_ds + eval.g_m + eval.g_mb;
    let channel_term = eval.g_m.mul_add(eval.g_voltage, eval.g_ds * eval.d_voltage);
    let bulk_term = eval.g_mb.mul_add(eval.b_voltage, channel_term);
    let i_ds_eq = eval.i_ds - g_s.mul_add(-eval.s_voltage, bulk_term);
    let expected = [
        (1, -i_ds_eq + ieq_bd),
        (2, i_ds_eq + ieq_bs),
        (0, 0.0),
        (3, -(ieq_bd + ieq_bs)),
    ];
    let entries = pairs.as_slice();
    assert_eq!(entries.len(), expected.len());
    entries.iter().zip(expected.iter()).for_each(|(got, want)| {
        assert_eq!(got.0, want.0, "node order");
        assert!(
            (got.1 - want.1).abs() <= 1e-12 * want.1.abs().max(1e-16),
            "v_bd={} v_bs={}: {} vs {}",
            eval.v_bd,
            eval.v_bs,
            got.1,
            want.1
        );
    });
}

/// [Mos0Bundle] the companion current stamps assemble exactly
///
/// **Given** hand-built evaluation points: a forward junction, one above the
/// critical voltage (clamped by pnjlim), a small forward one, and a reverse
/// one below the conduction limit
/// **When** `pairs_from` is called with the DC coefficients
/// **Then** every stamped entry equals the hand-computed companion current
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/nonlinear.rs` - `Mos0Bundle::pairs_from`
///   (kills the arithmetic and sign replacements in the channel/junction
///   companion assembly and the junction guard variants)
///
/// **Characterization**
/// - Companion assembly is re-derived in the test using production helpers
/// - (pnjlim, limited_exp); exact but implementation-coupled.
///
/// Tags: [mirror,models,numerical]
#[test]
fn pairs_from_assembles_exactly() {
    let mos = Mos0Bundle::new(
        Arc::from("M1"),
        Some(Variable::new(Arc::from("G"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("D"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("S"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 3)),
        Some(Mos0Options {
            is: Some(1e-14),
            ..Mos0Options::default()
        }),
    );
    let base = MosEvaluation {
        g_voltage: 2.0,
        s_voltage: 0.5,
        d_voltage: 3.0,
        b_voltage: -1.0,
        v_gs: 1.5,
        v_bs: 0.7,
        v_gd: 1.0,
        v_bd: 0.45,
        i_ds: 1e-3,
        g_ds: 2e-4,
        g_m: 3e-4,
        g_mb: 4e-4,
    };
    let previous = [0.1, 0.6, 0.2, 1.0];
    let cases = [
        (base, previous),
        // Above the critical voltage: pnjlim clamps against the previous value.
        (
            MosEvaluation {
                v_bd: 1.0,
                v_bs: 1.0,
                ..base
            },
            previous,
        ),
        // Small forward: still conducts, but below any clamp.
        (
            MosEvaluation {
                v_bd: 0.05,
                v_bs: 0.05,
                ..base
            },
            previous,
        ),
        // Reverse beyond -5*vt: the junctions must stay at zero.
        (
            MosEvaluation {
                v_bd: -0.2,
                v_bs: -0.2,
                ..base
            },
            previous,
        ),
    ];
    cases
        .iter()
        .for_each(|(eval, previous)| assert_pairs_exact(&mos, eval, *previous, 1e-14));

    // is = 0: the junctions are disabled and the raw voltages are stamped.
    let no_is = Mos0Bundle::new(
        Arc::from("M2"),
        Some(Variable::new(Arc::from("G"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("D"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("S"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 3)),
        Some(Mos0Options {
            is: Some(0.0),
            ..Mos0Options::default()
        }),
    );
    assert_pairs_exact(&no_is, &base, previous, 0.0);

    // Exactly at the -5*vt conduction limit: the junction stays at zero.
    let v = -5.0 * 0.02585;
    let at_limit = MosEvaluation {
        v_bd: v,
        v_bs: v,
        ..base
    };
    assert_pairs_exact(&mos, &at_limit, [0.0, v, v, 2.0 * v], 1e-14);
}

/// Build a four-terminal N-channel bundle with the given options.
fn eval_bundle(level: f64, gamma: Option<f64>, rds: Option<f64>) -> Mos0Bundle {
    Mos0Bundle::new(
        Arc::from("M1"),
        Some(Variable::new(Arc::from("G"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("D"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("S"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 3)),
        Some(Mos0Options {
            level,
            kp: 2e-4,
            vt0: 0.7,
            lambda: Some(0.02),
            gamma,
            phi: 0.6,
            rds,
            ..Mos0Options::default()
        }),
    )
}

/// [Mos0Bundle] evaluate wires node voltages, body effect and series
/// resistance exactly
///
/// **Given** a bias point with a non-grounded source and bulk
/// **When** `evaluate` runs at the solution vector
/// **Then** every junction voltage equals its node difference and the
/// channel triple matches the level function scaled by the rds factor
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/nonlinear.rs` - `Mos0Bundle::evaluate`
///   (kills the node-difference sign mutants, the body-effect arithmetic,
///   the rds filter comparison and the series-resistance scaling)
///
/// **Characterization**
/// - The channel triple is re-derived with the production level functions;
///   exact but implementation-coupled. The rds=0 case documents why the
///   `>` vs `>=` filter mutant is equivalent (factor 1 either way).
///
/// Tags: [mirror,models,numerical]
#[test]
fn evaluate_wires_voltages_body_and_rds_exactly() {
    let x = [2.0_f64, 3.0, 0.5, 0.8];

    // Body effect: Vth = VTO + GAMMA·(sqrt(PHI - V_BS) - sqrt(PHI)).
    let mos = eval_bundle(1.0, Some(0.5), Some(1e3));
    let vth = 0.5f64.mul_add((0.6_f64 - 0.3).sqrt() - 0.6_f64.sqrt(), 0.7);
    let v_gs_eff = 1.5 - vth;
    let (i, g, gm, gmb) = mos.level1_current(v_gs_eff, 2.5, 2e-4, 0.02);
    let f = 1.0 / (1e3_f64).mul_add(g, 1.0);

    let ev = mos.evaluate(&x);
    assert_eq!(ev.v_gs, 2.0 - 0.5);
    assert_eq!(ev.v_bs, 0.8 - 0.5);
    assert_eq!(ev.v_gd, 2.0 - 3.0);
    assert_eq!(ev.v_bd, 0.8 - 3.0);
    let close = |got: f64, want: f64| {
        assert!(
            (got - want).abs() <= 1e-12 * want.abs().max(1e-18),
            "{got} vs {want}"
        );
    };
    close(ev.i_ds, i * f);
    close(ev.g_ds, g * f);
    close(ev.g_m, gm * f);
    close(ev.g_mb, gmb);

    // LEVEL dispatch: deleting a match arm falls back to level 1.
    // LEVEL 2 differs from level 1 only in the body transconductance.
    let mos2 = eval_bundle(2.0, Some(0.5), None);
    let want2 = mos2.level2_current(v_gs_eff, 2.5, 0.3, 2e-4, 0.02, &mos2.options().clone());
    let ev2 = mos2.evaluate(&x);
    close(ev2.i_ds, want2.0);
    close(ev2.g_ds, want2.1);
    close(ev2.g_m, want2.2);
    close(ev2.g_mb, want2.3);

    // LEVEL 3 with THETA/DELTA set also differs in the channel triple.
    let mos3 = Mos0Bundle::new(
        Arc::from("M3"),
        Some(Variable::new(Arc::from("G"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("D"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("S"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 3)),
        Some(Mos0Options {
            level: 3.0,
            kp: 2e-4,
            vt0: 0.7,
            lambda: Some(0.02),
            gamma: Some(0.5),
            phi: 0.6,
            theta: Some(0.1),
            delta: Some(2.0),
            ..Mos0Options::default()
        }),
    );
    let want3 = mos3.level3_current(v_gs_eff, 2.5, 0.3, 2e-4, 0.02, &mos3.options().clone());
    let ev3 = mos3.evaluate(&x);
    close(ev3.i_ds, want3.0);
    close(ev3.g_ds, want3.1);
    close(ev3.g_m, want3.2);
    close(ev3.g_mb, want3.3);
    // The THETA/DELTA parameters must make level 3 observable against level 1.
    let flat1 = eval_bundle(1.0, Some(0.5), None).evaluate(&x);
    assert!(
        (ev3.i_ds - flat1.i_ds).abs() > 1e-12 || (ev3.g_mb - flat1.g_mb).abs() > 1e-12,
        "level 3 degenerated to level 1 - the arm-deletion mutant would survive"
    );

    // rds = 0 scales by exactly 1: identical to the unfactored path.
    let mos = eval_bundle(1.0, None, Some(0.0));
    let plain = eval_bundle(1.0, None, None);
    let got = mos.evaluate(&x);
    let want = plain.evaluate(&x);
    close(got.i_ds, want.i_ds);
    close(got.g_ds, want.g_ds);
    close(got.g_m, want.g_m);
}

/// [Mos0Bundle] triples_from assembles the Jacobian exactly
///
/// **Given** hand-built evaluations with a forward, a deep-reverse, a
/// boundary and a disabled bulk junction
/// **When** `triples_from` runs with the DC coefficients
/// **Then** every stamped entry matches the hand-assembled channel and
/// junction blocks in order
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/nonlinear.rs` - `Mos0Bundle::triples_from`
///   (kills the channel-stamp sign/sum mutants, the junction guard
///   variants and the junction conductance arithmetic)
///
/// **Characterization**
/// - The junction conductance is re-derived with the production
///   `limited_exp_with_derivative`; exact but implementation-coupled.
///
/// Tags: [mirror,models,numerical]
#[test]
fn triples_from_stamps_exact() {
    let mos = Mos0Bundle::new(
        Arc::from("M1"),
        Some(Variable::new(Arc::from("G"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("D"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("S"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 3)),
        Some(Mos0Options {
            is: Some(1e-14),
            ..Mos0Options::default()
        }),
    );
    let base = MosEvaluation {
        g_voltage: 2.0,
        s_voltage: 0.5,
        d_voltage: 3.0,
        b_voltage: -1.0,
        v_gs: 1.5,
        v_bs: 0.7,
        v_gd: 1.0,
        v_bd: 0.45,
        i_ds: 1e-3,
        g_ds: 2e-4,
        g_m: 3e-4,
        g_mb: 4e-4,
    };
    let vt = 0.02585;
    let is = 1e-14;
    // Same guard semantics as production: conducts while positive `is` and
    // above the -5·vt conduction limit.
    let jg = |v: f64| {
        if is > 0.0 && v > -5.0 * vt {
            let (_, derivative) = limited_exp_with_derivative(v / vt);
            (is / vt) * derivative
        } else {
            0.0
        }
    };

    let check = |eval: &MosEvaluation| {
        let g_bd = jg(eval.v_bd);
        let g_bs = jg(eval.v_bs);
        let t = mos.triples_from(eval, &CompanionCoeffs::dc(), vt);
        assert_eq!(
            t.as_slice(),
            &[
                (1, 1, 2e-4),
                (1, 0, 3e-4),
                (1, 3, 4e-4),
                (1, 2, -2e-4 - 3e-4 - 4e-4),
                (2, 1, -2e-4),
                (2, 2, 2e-4 + 3e-4 + 4e-4),
                (2, 0, -3e-4),
                (2, 3, -4e-4),
                (1, 1, g_bd),
                (3, 3, g_bd),
                (1, 3, -g_bd),
                (3, 1, -g_bd),
                (2, 2, g_bs),
                (3, 3, g_bs),
                (2, 3, -g_bs),
                (3, 2, -g_bs),
            ]
        );
    };

    // Forward junctions: both conduct.
    check(&base);
    // Small forward (below the +5vt flip of the `delete -` threshold
    // mutant): still conducts.
    check(&MosEvaluation {
        v_bd: 0.05,
        v_bs: 0.05,
        ..base
    });
    // Deep reverse: below the -5·vt limit, the junctions stay closed
    // (kills the `||` guard mutant and the `<` comparison mutant).
    check(&MosEvaluation {
        v_bd: -1.0,
        v_bs: -1.0,
        ..base
    });
    // Exactly at the conduction limit: still closed
    // (kills the `==` and `>=` comparison mutants).
    let v = -5.0 * vt;
    check(&MosEvaluation {
        v_bd: v,
        v_bs: v,
        ..base
    });
    // is = 0: every junction term is exactly zero.
    let no_is = Mos0Bundle::new(
        Arc::from("M2"),
        Some(Variable::new(Arc::from("G"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("D"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("S"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 3)),
        Some(Mos0Options {
            is: Some(0.0),
            ..Mos0Options::default()
        }),
    );
    let g_bd = 0.0;
    let g_bs = 0.0;
    assert_eq!(
        no_is
            .triples_from(&base, &CompanionCoeffs::dc(), vt)
            .as_slice(),
        &[
            (1, 1, 2e-4),
            (1, 0, 3e-4),
            (1, 3, 4e-4),
            (1, 2, -2e-4 - 3e-4 - 4e-4),
            (2, 1, -2e-4),
            (2, 2, 2e-4 + 3e-4 + 4e-4),
            (2, 0, -3e-4),
            (2, 3, -4e-4),
            (1, 1, g_bd),
            (3, 3, g_bd),
            (1, 3, -g_bd),
            (3, 1, -g_bd),
            (2, 2, g_bs),
            (3, 3, g_bs),
            (2, 3, -g_bs),
            (3, 2, -g_bs),
        ]
    );
}

/// [Mos0Bundle] transient stamps carry capacitance admittances and history
///
/// **Given** overlap and junction capacitances and trapezoidal coefficients
/// **When** `triples_from` and `pairs_from` run outside the DC operating
/// point
/// **Then** each capacitance is stamped as a four-entry admittance and the
/// companion currents carry the history terms
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/nonlinear.rs` - `push_capacitance`,
///   `push_history`, `Mos0Bundle::pairs_from`
///   (kills the off-diagonal sign deletion in the capacitance stamp and
///   the history-entry counter mutant)
///
/// **Characterization**
/// - Capacitances and history currents are re-derived with the production
///   `capacitances` and `CompanionCoeffs`; the assembly (order, signs,
///   entry count) is hand-written.
///
/// Tags: [mirror,models,numerical]
#[test]
fn transient_stamps_carry_capacitances_exactly() {
    let mos = Mos0Bundle::new(
        Arc::from("M1"),
        Some(Variable::new(Arc::from("G"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("D"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("S"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 3)),
        Some(Mos0Options {
            is: Some(1e-14),
            cgso: Some(2e-12),
            cgdo: Some(3e-12),
            cgbo: Some(5e-12),
            cbd: Some(7e-12),
            cbs: Some(11e-12),
            pb: 0.7,
            mj: 0.5,
            ..Mos0Options::default()
        }),
    );
    let eval = MosEvaluation {
        g_voltage: 2.0,
        s_voltage: 0.5,
        d_voltage: 3.0,
        b_voltage: -1.0,
        v_gs: 1.5,
        v_bs: 0.7,
        v_gd: 1.0,
        v_bd: 0.45,
        i_ds: 1e-3,
        g_ds: 2e-4,
        g_m: 3e-4,
        g_mb: 4e-4,
    };
    let vt = 0.02585;
    let coeffs = CompanionCoeffs::for_method(
        &crate::sim::options::IntegrationMethodEnum::Trapezoidal,
        1e-9,
    );

    // Admittances: g·C with g = a0/Δt = 1e9; junction caps from the bias.
    let (cgs, cgd, cgb, cbd, cbs) = mos.capacitances(1.5, 1.0, 0.45, 0.7);
    let a = coeffs.capacitor_conductance(cgs);
    let b = coeffs.capacitor_conductance(cgd);
    let c = coeffs.capacitor_conductance(cgb);
    let d = coeffs.capacitor_conductance(cbd);
    let e = coeffs.capacitor_conductance(cbs);
    let g_bd = {
        let (_, derivative) = limited_exp_with_derivative(0.45 / vt);
        (1e-14 / vt) * derivative
    };
    let g_bs = {
        let (_, derivative) = limited_exp_with_derivative(0.7 / vt);
        (1e-14 / vt) * derivative
    };

    let t = mos.triples_from(&eval, &coeffs, vt);
    assert_eq!(
        t.as_slice(),
        &[
            (1, 1, 2e-4),
            (1, 0, 3e-4),
            (1, 3, 4e-4),
            (1, 2, -2e-4 - 3e-4 - 4e-4),
            (2, 1, -2e-4),
            (2, 2, 2e-4 + 3e-4 + 4e-4),
            (2, 0, -3e-4),
            (2, 3, -4e-4),
            (1, 1, g_bd),
            (3, 3, g_bd),
            (1, 3, -g_bd),
            (3, 1, -g_bd),
            (2, 2, g_bs),
            (3, 3, g_bs),
            (2, 3, -g_bs),
            (3, 2, -g_bs),
            (0, 0, a),
            (2, 2, a),
            (0, 2, -a),
            (2, 0, -a),
            (0, 0, b),
            (1, 1, b),
            (0, 1, -b),
            (1, 0, -b),
            (0, 0, c),
            (3, 3, c),
            (0, 3, -c),
            (3, 0, -c),
            (3, 3, d),
            (1, 1, d),
            (3, 1, -d),
            (1, 3, -d),
            (3, 3, e),
            (2, 2, e),
            (3, 2, -e),
            (2, 3, -e),
        ]
    );

    // Companion currents: the DC part plus one history pair per capacitance.
    let previous = [0.1, 0.6, 0.2, 1.0];
    let history = |cap: f64, dv: f64| coeffs.capacitor_history_current(cap, &[dv], 0.0);
    let ih_gs = history(cgs, 0.1 - 0.2);
    let ih_gd = history(cgd, 0.1 - 0.6);
    let ih_gb = history(cgb, 0.1 - 1.0);
    let ih_bd = history(cbd, 1.0 - 0.6);
    let ih_bs = history(cbs, 1.0 - 0.2);
    let ieq = |v: f64| {
        let (e_value, derivative) = limited_exp_with_derivative(v / vt);
        let i = 1e-14 * (e_value - 1.0);
        let g = (1e-14 / vt) * derivative;
        Numeric::mul_add(g, -v, i)
    };
    let g_s: f64 = 2e-4 + 3e-4 + 4e-4;
    let channel_term = 3e-4_f64.mul_add(2.0, 2e-4 * 3.0);
    let bulk_term = 4e-4_f64.mul_add(-1.0, channel_term);
    let i_ds_eq = 1e-3 - g_s.mul_add(-0.5, bulk_term);
    let ieq_bd = ieq(0.45);
    let ieq_bs = ieq(0.7);
    let p = mos.pairs_from(&eval, vt, &coeffs, &previous);
    assert_eq!(
        p.as_slice(),
        &[
            (1, -i_ds_eq + ieq_bd),
            (2, i_ds_eq + ieq_bs),
            (0, 0.0),
            (3, -(ieq_bd + ieq_bs)),
            (0, ih_gs),
            (2, -ih_gs),
            (0, ih_gd),
            (1, -ih_gd),
            (0, ih_gb),
            (3, -ih_gb),
            (3, ih_bd),
            (1, -ih_bd),
            (3, ih_bs),
            (2, -ih_bs),
        ]
    );

    // Unconnected bulk: the (g, b), (b, d) and (b, s) capacitances take the
    // single-terminal history branch, and the bulk companion disappears.
    let mos_nb = Mos0Bundle::new(
        Arc::from("M2"),
        Some(Variable::new(Arc::from("G"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("D"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("S"), Unit::Volt, 2)),
        None,
        Some(Mos0Options {
            is: Some(1e-14),
            cgso: Some(2e-12),
            cgdo: Some(3e-12),
            cgbo: Some(5e-12),
            cbd: Some(7e-12),
            cbs: Some(11e-12),
            pb: 0.7,
            mj: 0.5,
            ..Mos0Options::default()
        }),
    );
    let (cgs_nb, cgd_nb, cgb_nb, cbd_nb, cbs_nb) = mos_nb.capacitances(1.5, 1.0, 0.45, 0.7);
    let ih_gs_nb = coeffs.capacitor_history_current(cgs_nb, &[0.1 - 0.2], 0.0);
    let ih_gd_nb = coeffs.capacitor_history_current(cgd_nb, &[0.1 - 0.6], 0.0);
    let ih_gb_nb = coeffs.capacitor_history_current(cgb_nb, &[0.1], 0.0);
    let ih_bd_nb = coeffs.capacitor_history_current(cbd_nb, &[-0.6], 0.0);
    let ih_bs_nb = coeffs.capacitor_history_current(cbs_nb, &[-0.2], 0.0);
    let p_nb = mos_nb.pairs_from(&eval, vt, &coeffs, &previous);
    assert_eq!(
        p_nb.as_slice(),
        &[
            (1, -i_ds_eq),
            (2, i_ds_eq),
            (0, 0.0),
            (0, ih_gs_nb),
            (2, -ih_gs_nb),
            (0, ih_gd_nb),
            (1, -ih_gd_nb),
            (0, ih_gb_nb),
            (1, ih_bd_nb),
            (2, ih_bs_nb),
        ]
    );
}
