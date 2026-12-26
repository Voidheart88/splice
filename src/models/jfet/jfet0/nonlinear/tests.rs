//! Unit tests for the JFET nonlinear core.

use super::*;
use crate::models::jfet::{ChannelType, JfetOptions};
use crate::models::{Unit, Variable};

/// A JFET with gate=0, drain=1, source=2 and the given options.
fn jfet_with(options: JfetOptions) -> Jfet0Bundle {
    Jfet0Bundle {
        name: "J1".into(),
        drain: Some(Variable::new("D".into(), Unit::Volt, 1)),
        gate: Some(Variable::new("G".into(), Unit::Volt, 0)),
        source: Some(Variable::new("S".into(), Unit::Volt, 2)),
        model_name: None,
        options,
        channel: ChannelType::NChannel,
        ac_mode: None,
    }
}

/// Relative closeness for formula values.
fn assert_close(got: f64, want: f64, what: &str) {
    assert!(
        (got - want).abs() <= 1e-12 * want.abs().max(1e-18),
        "{what}: {got} vs {want}"
    );
}

/// [JFET0] the Shichman-Hodges channel current is exact in both regions
///
/// **Given** BETA=2m, LAMBDA=0.05, VTO=-2, overdrive 3
/// **When** `channel_current_with_conductances` is evaluated in triode
/// (v_ds=0.3) and in saturation (v_ds=5)
/// **Then** current and both conductances match the hand-derived values
///
/// **Mutation coverage**
/// - `src/models/jfet/jfet0/nonlinear.rs` -
///   `Jfet0Bundle::channel_current_with_conductances`
///   (kills the arithmetic replacements and the region boundary variants)
///
/// **Characterization**
/// - Catches wrong triode/saturation current or conductances; the
///   oracle recomputes the Shichman-Hodges formulas independently.
///
/// Tags: [contract,models,numerical]
#[test]
fn channel_current_is_exact() {
    let jfet = jfet_with(JfetOptions::default());
    let (beta, lambda, vto_eff): (f64, f64, f64) = (2e-3, 0.05, -2.0);
    let v_gs_eff = 1.0;
    let overdrive = v_gs_eff - vto_eff;

    let v_ds_eff = 0.3; // triode
    let i_base = beta * f64::mul_add(overdrive, v_ds_eff, -(v_ds_eff * v_ds_eff / 2.0));
    let clm = lambda.mul_add(v_ds_eff, 1.0);
    let got = jfet.channel_current_with_conductances(v_gs_eff, v_ds_eff, beta, lambda, vto_eff);
    assert_close(got.0, i_base * clm, "triode i");
    assert_close(
        got.1,
        f64::mul_add(beta * (overdrive - v_ds_eff), clm, i_base * lambda).max(1e-12),
        "triode g_ds",
    );
    assert_close(got.2, beta * v_ds_eff * clm, "triode g_m");

    let v_ds_eff = 5.0; // saturation
    let i_base = beta / 2.0 * overdrive * overdrive;
    let clm = lambda.mul_add(v_ds_eff, 1.0);
    let got = jfet.channel_current_with_conductances(v_gs_eff, v_ds_eff, beta, lambda, vto_eff);
    assert_close(got.0, i_base * clm, "sat i");
    assert_close(got.1, (i_base * lambda).max(1e-12), "sat g_ds");
    assert_close(got.2, beta * overdrive * clm, "sat g_m");
}

/// [JFET0] the gate junction diode is exact
///
/// **Given** IS=1e-14, N=2, V=0.1, VT=0.025
/// **When** the gate diode current and conductance are evaluated
/// **Then** they match IS*(e^V/(N*VT) - 1) and IS/(N*VT)*e^V/(N*VT)
///
/// **Mutation coverage**
/// - `src/models/jfet/jfet0/nonlinear.rs` - `Jfet0Bundle::gate_diode_current`,
///   `Jfet0Bundle::gate_diode_conductance`
///   (kills the arithmetic replacements and the FnValue replacement)
///
/// **Characterization**
/// - Catches wrong gate diode exponential; independent formula oracle.
///
/// Tags: [contract,models,numerical]
#[test]
fn gate_diode_is_exact() {
    let jfet = jfet_with(JfetOptions {
        is: 1e-14,
        n: 2.0,
        ..JfetOptions::default()
    });
    let (v, vt): (f64, f64) = (0.1, 0.025);
    let exp_v = (v / (2.0 * vt)).exp();
    assert_close(jfet.gate_diode_current(v, vt), 1e-14 * (exp_v - 1.0), "i");
    assert_close(
        jfet.gate_diode_conductance(v, vt),
        1e-14 / (2.0 * vt) * exp_v,
        "g",
    );
}

/// [JFET0] the companion currents assemble exactly
///
/// **Given** a hand-built evaluation point
/// **When** `pairs_from` is called
/// **Then** each terminal entry equals the hand-computed companion current
///
/// **Mutation coverage**
/// - `src/models/jfet/jfet0/nonlinear.rs` - `Jfet0Bundle::pairs_from`
///   (kills the arithmetic and sign replacements in the channel and gate
///   companion currents)
///
/// **Characterization**
/// - Catches companion-current assembly errors, but the expectation is
///   re-derived with production helpers (implementation-coupled).
///
/// Tags: [mirror,models,numerical]
#[test]
fn pairs_from_assembles_exactly() {
    let jfet = jfet_with(JfetOptions::default());
    let eval = JfetEvaluation {
        v_gs: 0.5,
        v_ds: 0.2,
        v_gd: -0.3,
        i_ds: 1e-3,
        g_ds: 2e-4,
        g_m: 3e-4,
        i_gate_d: 1e-9,
        g_gate_d: 1e-8,
        i_gate_s: 2e-9,
        g_gate_s: 2e-8,
    };
    let ieq_channel = 3e-4f64.mul_add(-0.5, 2e-4f64.mul_add(-0.2, 1e-3));
    let ieq_gate_d = 1e-8f64.mul_add(0.3, 1e-9);
    let ieq_gate_s = 2e-8f64.mul_add(-0.5, 2e-9);
    let expected = [
        (1, ieq_gate_d - ieq_channel),
        (0, -ieq_gate_d - ieq_gate_s),
        (2, ieq_channel + ieq_gate_s),
    ];
    let got = jfet.pairs_from(&eval);
    assert_eq!(got.len(), expected.len());
    got.as_slice()
        .iter()
        .zip(expected.iter())
        .for_each(|(g, w)| {
            assert_eq!(g.0, w.0, "row");
            assert_close(g.1, w.1, "value");
        });
}

/// [JFET0] `evaluate_at` matches the hand-derived evaluation exactly
///
/// **Given** N=2, IS=1e-14, VTO=-2, BETA=2m, LAMBDA=0.05 and a previous
/// iterate distinct from the current point (so pnjlim clamps)
/// **When** `evaluate_at` is called
/// **Then** every field equals the independent computation
///
/// **Mutation coverage**
/// - `src/models/jfet/jfet0/nonlinear.rs` - `Jfet0Bundle::evaluate_at`
///   (kills the `-` arithmetic replacements on the junction voltages)
///
/// **Characterization**
/// - Catches wrong junction voltages or field mixups; expected values
///   are recomputed with the same production helpers.
///
/// Tags: [mirror,models,numerical]
#[test]
fn evaluate_at_matches_independent_formula() {
    let jfet = jfet_with(JfetOptions {
        n: 2.0,
        is: 1e-14,
        vto: -2.0,
        beta: 2e-3,
        lambda: 0.05,
        ..JfetOptions::default()
    });
    let (d, g, s) = (0.4, 0.1, 0.2);
    let previous = (0.5, 0.3, 0.4);
    let vt = 0.025;

    let eval = jfet.evaluate_at(d, g, s, previous, vt);
    let n_vt = 2.0 * vt;
    let v_gs = pnjlim(g - s, previous.1 - previous.2, n_vt, 1e-14);
    let v_ds = d - s;
    let v_gd = pnjlim(g - d, previous.1 - previous.0, n_vt, 1e-14);
    assert_close(eval.v_gs, v_gs, "v_gs");
    assert_close(eval.v_ds, v_ds, "v_ds");
    assert_close(eval.v_gd, v_gd, "v_gd");

    let (i_ds, g_ds, g_m) = if v_gs <= -2.0 {
        (0.0, 1e-12, 0.0)
    } else {
        jfet.channel_current_with_conductances(v_gs, v_ds, 2e-3, 0.05, -2.0)
    };
    assert_close(eval.i_ds, i_ds, "i_ds");
    assert_close(eval.g_ds, g_ds, "g_ds");
    assert_close(eval.g_m, g_m, "g_m");

    assert_close(eval.i_gate_d, jfet.gate_diode_current(v_gd, vt), "i_gate_d");
    assert_close(
        eval.g_gate_d,
        jfet.gate_diode_conductance(v_gd, vt),
        "g_gate_d",
    );
    assert_close(eval.i_gate_s, jfet.gate_diode_current(v_gs, vt), "i_gate_s");
    assert_close(
        eval.g_gate_s,
        jfet.gate_diode_conductance(v_gs, vt),
        "g_gate_s",
    );
}

/// [JFET0] every terminal stamp arm is exact
///
/// **Given** a JFET with all terminals, then with the source, gate, drain,
/// and pairs of them missing
/// **When** `triples` is evaluated
/// **Then** each configuration stamps exactly the documented Jacobian rows
///
/// **Mutation coverage**
/// - `src/models/jfet/jfet0/nonlinear.rs` -
///   `Jfet0Bundle::full_conductance_stamp`,
///   `Jfet0Bundle::drain_gate_stamp`,
///   `Jfet0Bundle::drain_source_stamp`,
///   `Jfet0Bundle::gate_source_stamp`, `Jfet0Bundle::triples_from`
///   (kills every arithmetic replacement and the arm FnValue replacements)
///
/// **Characterization**
/// - Catches a wrong stamp in any terminal configuration; asserts the
///   full Jacobian rows for all seven arms.
///
/// Tags: [contract,models,numerical]
#[test]
fn stamp_arms_are_exact() {
    let x_vec = [0.1, 0.4, 0.2];

    let all = jfet_with(JfetOptions::default());
    let eval = all.evaluate(&x_vec, &x_vec, UT);
    let (g_ds, g_m, g_gd, g_gs) = (eval.g_ds, eval.g_m, eval.g_gate_d, eval.g_gate_s);
    assert_eq!(
        all.triples(&x_vec).as_slice(),
        &[
            (1, 1, g_ds + g_gd),
            (1, 0, g_m - g_gd),
            (1, 2, -g_ds - g_m),
            (0, 1, -g_gd),
            (0, 0, g_gd + g_gs),
            (0, 2, -g_gs),
            (2, 1, -g_ds),
            (2, 0, -g_m - g_gs),
            (2, 2, g_ds + g_m + g_gs),
        ]
    );

    let config = |drain: bool, gate: bool, source: bool| {
        let mut jfet = jfet_with(JfetOptions::default());
        jfet.drain = drain.then(|| Variable::new("D".into(), Unit::Volt, 1));
        jfet.gate = gate.then(|| Variable::new("G".into(), Unit::Volt, 0));
        jfet.source = source.then(|| Variable::new("S".into(), Unit::Volt, 2));
        jfet
    };
    let short = [0.1, 0.4, 0.2];
    let eval = config(true, true, false).evaluate(&short, &short, UT);
    let (g_ds, g_m, g_gd, g_gs) = (eval.g_ds, eval.g_m, eval.g_gate_d, eval.g_gate_s);
    assert_eq!(
        config(true, true, false).triples(&short).as_slice(),
        &[
            (1, 1, g_ds + g_gd),
            (1, 0, g_m - g_gd),
            (0, 1, -g_gd),
            (0, 0, g_gd + g_gs),
        ]
    );

    let eval = config(true, false, true).evaluate(&short, &short, UT);
    let (g_ds, g_m, g_gd, g_gs) = (eval.g_ds, eval.g_m, eval.g_gate_d, eval.g_gate_s);
    assert_eq!(
        config(true, false, true).triples(&short).as_slice(),
        &[
            (1, 1, g_ds + g_gd),
            (1, 2, -g_ds - g_m),
            (2, 1, -g_ds),
            (2, 2, g_ds + g_m + g_gs),
        ]
    );

    let eval = config(false, true, true).evaluate(&short, &short, UT);
    let (g_ds, g_m, g_gd, g_gs) = (eval.g_ds, eval.g_m, eval.g_gate_d, eval.g_gate_s);
    assert_eq!(
        config(false, true, true).triples(&short).as_slice(),
        &[
            (0, 0, g_gd + g_gs),
            (0, 2, -g_gs),
            (2, 0, -g_m - g_gs),
            (2, 2, g_ds + g_m + g_gs),
        ]
    );

    let single = [0.1, 0.0, 0.0];
    let eval = config(true, false, false).evaluate(&single, &single, UT);
    assert_eq!(
        config(true, false, false).triples(&single).as_slice(),
        &[(1, 1, eval.g_ds + eval.g_gate_d)]
    );
    let eval = config(false, true, false).evaluate(&single, &single, UT);
    assert_eq!(
        config(false, true, false).triples(&single).as_slice(),
        &[(0, 0, eval.g_gate_d + eval.g_gate_s)]
    );
    let eval = config(false, false, true).evaluate(&single, &single, UT);
    assert_eq!(
        config(false, false, true).triples(&single).as_slice(),
        &[(2, 2, eval.g_ds + eval.g_m + eval.g_gate_s)]
    );
    assert!(
        config(false, false, false)
            .triples(&single)
            .as_slice()
            .is_empty()
    );
}

/// [JFET0] v_ds = 0 takes the saturation branch
///
/// **Given** v_ds = 0 with a positive overdrive
/// **When** `channel_current_with_conductances` is evaluated
/// **Then** the current is the saturation value (the triode check needs
/// v_ds > 0 strictly)
///
/// **Mutation coverage**
/// - `src/models/jfet/jfet0/nonlinear.rs` -
///   `Jfet0Bundle::channel_current_with_conductances`
///   (kills `>` -> `>=`: at v_ds = 0 the triode branch would return zero)
///
/// **Characterization**
/// - Catches a triode branch taken at v_ds = 0; exact saturation tuple.
///
/// Tags: [invariant,models,boundary]
#[test]
fn zero_v_ds_is_saturation() {
    let jfet = jfet_with(JfetOptions::default());
    let (beta, lambda, vto_eff): (f64, f64, f64) = (2e-3, 0.0, -2.0);
    let v_gs_eff = 1.0; // overdrive 3
    let i_sat = beta / 2.0 * 3.0 * 3.0;
    assert_eq!(
        jfet.channel_current_with_conductances(v_gs_eff, 0.0, beta, lambda, vto_eff),
        (i_sat, 1e-12, beta * 3.0)
    );
}

/// [JFET0] small-signal parameters carry the evaluated fields and caps
///
/// **Given** CGD=2p, CGS=1p, PB=0.8, FC=0.5 at (Vg, Vd, Vs) = (0.2, 0.5, 0.1)
/// **When** `small_signal_params` is called
/// **Then** every field equals the evaluation result or the junction
/// capacitance at the terminal difference
///
/// **Mutation coverage**
/// - `src/models/jfet/jfet0/nonlinear.rs` - `Jfet0Bundle::small_signal_params`
///   (kills the FnValue replacement and `-` -> `+`/`/` on the capacitance
///   arguments)
///
/// **Characterization**
/// - Catches dropped fields or wrong capacitance arguments; the
///   expected evaluation comes from the same production code.
///
/// Tags: [mirror,models,numerical]
#[test]
fn small_signal_params_fields_are_exact() {
    let jfet = jfet_with(JfetOptions {
        cgd: 2e-12,
        cgs: 1e-12,
        pb: 0.8,
        fc: 0.5,
        ..JfetOptions::default()
    });
    let (v_g, v_d, v_s, vt): (f64, f64, f64, f64) = (0.2, 0.5, 0.1, 0.025);
    let params = jfet.small_signal_params(v_g, v_d, v_s, vt);
    let eval = jfet.evaluate_at(v_d, v_g, v_s, (v_d, v_g, v_s), vt);
    assert_eq!(params.gm, eval.g_m);
    assert_eq!(params.gds, eval.g_ds);
    assert_eq!(params.g_gate_d, eval.g_gate_d);
    assert_eq!(params.g_gate_s, eval.g_gate_s);
    let (c_gd, c_gs) = jfet.capacitances(v_g - v_d, v_g - v_s);
    assert_eq!(params.c_gate_d, c_gd);
    assert_eq!(params.c_gate_s, c_gs);
}

/// [JFET0] ac_params uses the thermal voltage of the given temperature
///
/// **Given** a temperature of 300 K
/// **When** `ac_params` is called
/// **Then** it equals `small_signal_params` with vt = k*T/q
///
/// **Mutation coverage**
/// - `src/models/jfet/jfet0/nonlinear.rs` - `Jfet0Bundle::ac_params`
///   (kills the FnValue replacement and the `*`/`/` replacements in
///   `KB * temp / ELE_CHRG`)
///
/// **Characterization**
/// - Catches a wrong k*T/q scale; independent vt computation.
///
/// Tags: [contract,models,numerical]
#[test]
fn ac_params_uses_thermal_voltage() {
    let jfet = jfet_with(JfetOptions::default());
    let (v_g, v_d, v_s, temp): (f64, f64, f64, f64) = (0.2, 0.5, 0.1, 300.0);
    let expected = jfet.small_signal_params(v_g, v_d, v_s, KB * temp / ELE_CHRG);
    assert_eq!(jfet.ac_params(v_g, v_d, v_s, temp), expected);
}
