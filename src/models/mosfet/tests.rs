// Basic tests for MOSFET model
use super::mos0::{ChannelType, MOSFETACParams, Mos0Bundle, Mos0Options};
use crate::models::{Unit, Variable};
use num::Complex;
use std::sync::Arc;

/// [Mos0Bundle] Create a MOSFET and verify terminal indices mutation coverage
///
/// **Given** a MOSFET with name "M1" and three terminals (gate, drain, source)
/// **When** the MOSFET bundle is created
/// **Then** the name and terminal indices are correct
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0.rs` — `Mos0Bundle::new`
///   (kills literal substitutions; tests constructor return paths)
///
/// **Characterization**
/// - Constructor: name and gate/drain/source indices.
///
/// Tags: [contract,models]
#[test]
fn test_mosfet_creation() {
    // Given: a MOSFET with name "M1" and three terminals (gate, drain, source)
    let gate = Variable::new(Arc::from("gate"), Unit::Volt, 0);
    let drain = Variable::new(Arc::from("drain"), Unit::Volt, 1);
    let source = Variable::new(Arc::from("source"), Unit::Volt, 2);

    let mosfet = Mos0Bundle::new(
        Arc::from("M1"),
        Some(gate),
        Some(drain),
        Some(source),
        None, // Use default options
        None, // bulk
    );

    // Then: the name and terminal indices are correct
    assert_eq!(mosfet.name(), "M1".into());
    assert_eq!(mosfet.g_idx(), Some(0));
    assert_eq!(mosfet.d_idx(), Some(1));
    assert_eq!(mosfet.s_idx(), Some(2));
}

/// [Mos0Options] Verify default options can be created mutation coverage
///
/// **Given** default MOSFET options
/// **When** the default options are created
/// **Then** creation succeeds without panicking
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0.rs` — `Mos0Options::default`
///   (kills literal substitutions; tests default value paths)
///
/// **Characterization**
/// - Calls Mos0Options::default() and asserts nothing - cannot fail unless it panics.
///
/// Tags: [tautology,models]
#[test]
fn test_mosfet_default_options() {
    // Given: default MOSFET options
    Mos0Options::default();
    // Then: creation succeeds without panicking
    // Test that default options can be created
    // Fields are private, so we can't access them directly, but we can test
    // that the default values are reasonable by using them in a MOSFET
    // Test passes if we reach this point without panicking
}

/// [Mos0Bundle] Create a MOSFET with custom options mutation coverage
///
/// **Given** a MOSFET with name "M1" and default options explicitly provided
/// **When** the MOSFET bundle is created
/// **Then** creation succeeds and name is correct
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0.rs` — `Mos0Bundle::new`
///   (kills literal substitutions; tests constructor with custom options)
///
/// **Characterization**
/// - Only the name is asserted; options passed in are never read back.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_mosfet_custom_options() {
    // Given: a MOSFET with name "M1" and default options explicitly provided
    let gate = Variable::new(Arc::from("gate"), Unit::Volt, 0);
    let drain = Variable::new(Arc::from("drain"), Unit::Volt, 1);
    let source = Variable::new(Arc::from("source"), Unit::Volt, 2);

    let mosfet = Mos0Bundle::new(
        Arc::from("M1"),
        Some(gate),
        Some(drain),
        Some(source),
        None,
        Some(Mos0Options::default()),
    );

    // Then: creation succeeds and name is correct
    assert_eq!(mosfet.name(), "M1".into());
    // Test passes if we reach this point without panicking
}

/// [Mos0Bundle] Verify MOSFET with partial connections
///
/// **Given** a MOSFET with only gate and source connected (drain not connected)
/// **When** the terminal indices are queried
/// **Then** the connected terminals report their indices and the missing drain reports None
///
/// **Characterization**
/// - Partial connection: missing drain reports None while the other indices are exact.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_mosfet_partial_connections() {
    // Given: a MOSFET with only gate and source connected (drain not connected)
    let gate = Variable::new(Arc::from("gate"), Unit::Volt, 0);
    let source = Variable::new(Arc::from("source"), Unit::Volt, 1);

    let mosfet = Mos0Bundle::new(
        Arc::from("M1"),
        Some(gate),
        None, // No drain
        Some(source),
        None,
        None,
    );

    // When/Then: the connected terminals report their indices, the drain None
    assert_eq!(mosfet.g_idx(), Some(0));
    assert_eq!(mosfet.d_idx(), None);
    assert_eq!(mosfet.s_idx(), Some(1));
}

/// [Mos0Bundle] AC reactive triples carry the terminal susceptances
///
/// **Given** a MOSFET in AC mode with Cgs=2p and Cgd=1p (rest zero)
/// **When** `ac_reactive_triples()` is called at 100 Hz
/// **Then** the stamp holds jwC between each capacitance's terminal pair
///
/// **Characterization**
/// - Exact jwC susceptance entries including the accumulated gate diagonal.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_mos0_ac_susceptance_triples() {
    // Given: a MOSFET with all four terminals on distinct nodes
    let gate = Variable::new(Arc::from("gate"), Unit::Volt, 0);
    let drain = Variable::new(Arc::from("drain"), Unit::Volt, 1);
    let source = Variable::new(Arc::from("source"), Unit::Volt, 2);
    let bulk = Variable::new(Arc::from("bulk"), Unit::Volt, 3);
    let mut mosfet = Mos0Bundle::new(
        Arc::from("M1"),
        Some(gate),
        Some(drain),
        Some(source),
        Some(bulk),
        None,
    );
    mosfet.set_ac_mode(MOSFETACParams {
        c_gs: 2e-12,
        c_gd: 1e-12,
        ..MOSFETACParams::default()
    });

    // When: the reactive stamp is built at 100 Hz
    let entries = mosfet.ac_reactive_triples(100.0).as_slice().to_vec();

    // Then: each capacitance stamps its admittance between the terminal pair
    // (the gate diagonal accumulates both capacitances)
    let omega = 2.0 * crate::spot::NUMERIC_PI * 100.0;
    let cgs = Complex::new(0.0, omega * 2e-12);
    let cgd = Complex::new(0.0, omega * 1e-12);
    assert!(
        entries.contains(&(0, 0, cgs + cgd)),
        "gate diagonal (Cgs + Cgd): {entries:?}"
    );
    assert!(
        entries.contains(&(2, 2, cgs)),
        "Cgs on the source: {entries:?}"
    );
    assert!(
        entries.contains(&(0, 2, -cgs)),
        "Cgs gate-source: {entries:?}"
    );
    assert!(
        entries.contains(&(1, 1, cgd)),
        "Cgd on the drain: {entries:?}"
    );
    assert!(
        entries.contains(&(0, 1, -cgd)),
        "Cgd gate-drain: {entries:?}"
    );
}

/// [Mos0Bundle] TOX-based intrinsic capacitances by region
///
/// **Given** a MOSFET with TOX=100 nm and a 100 um square gate
/// **When** `capacitances` is evaluated in cutoff, triode and saturation
/// **Then** the Meyer split of `Cox*W*L` is returned
///
/// **Characterization**
/// - Meyer split of Cox*W*L in cutoff/triode/saturation.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_mos0_tox_intrinsic_capacitances() {
    // Given: an N-MOSFET with a gate oxide
    let mos = Mos0Bundle::new(
        Arc::from("M1"),
        Some(Variable::new(Arc::from("g"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("d"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("s"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("b"), Unit::Volt, 3)),
        Some(Mos0Options {
            tox: Some(1e-7),
            width: 100e-6,
            length: 100e-6,
            vt0: 1.0,
            kp: 1e-3,
            ..Mos0Options::default()
        }),
    );
    let c_gate = crate::spot::EPS_OX / 1e-7 * 100e-6 * 100e-6;

    // When/Then: cutoff - the gate sees the bulk
    let (cgs, cgd, cgb, _, _) = mos.capacitances(0.0, 0.0, 0.0, 0.0);
    assert!(cgs == 0.0 && cgd == 0.0, "cutoff: cgs={cgs} cgd={cgd}");
    assert!((cgb - c_gate).abs() < 1e-18, "cutoff: cgb={cgb}");

    // Triode (vgs=3, vds=0.5 < overdrive) - symmetric channel
    let (cgs, cgd, cgb, _, _) = mos.capacitances(3.0, 2.5, 0.0, 0.0);
    assert!((cgs - c_gate / 2.0).abs() < 1e-18, "triode: cgs={cgs}");
    assert!((cgd - c_gate / 2.0).abs() < 1e-18, "triode: cgd={cgd}");
    assert!(cgb == 0.0, "triode: cgb={cgb}");

    // Saturation (vgs=3, vds=2.5 > overdrive) - pinched off at the drain
    let (cgs, cgd, cgb, _, _) = mos.capacitances(3.0, 0.5, 0.0, 0.0);
    assert!(
        (cgs - 2.0 * c_gate / 3.0).abs() < 1e-18,
        "saturation: cgs={cgs}"
    );
    assert!(cgd == 0.0 && cgb == 0.0, "saturation: cgd={cgd} cgb={cgb}");
}

/// A MOSFET with all four terminals connected.
fn mos0_with(options: Mos0Options) -> Mos0Bundle {
    Mos0Bundle::new(
        Arc::from("M1"),
        Some(Variable::new(Arc::from("G"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("D"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("S"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 3)),
        Some(options),
    )
}

/// [Mos0Options] effective transconductance shrinks the channel by LD
///
/// **Given** KP=1e-4, W=L=100um and LD=10um
/// **When** `effective_kp` is evaluated
/// **Then** it is KP*W/(L-2*LD) = 1e-4*100e-6/80e-6
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/mod.rs` - `Mos0Options::effective_kp`
///   (kills `delete -` on the LD term and `*` -> `+` on KP*W)
///
/// **Characterization**
/// - effective_kp = KP*W/(L-2*LD) checked against the hand formula.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_mos0_effective_kp_exact() {
    let options = Mos0Options {
        kp: 1e-4,
        width: 100e-6,
        length: 100e-6,
        ld: Some(10e-6),
        ..Default::default()
    };
    let expected = 1e-4 * 100e-6 / 2.0f64.mul_add(-10e-6, 100e-6);
    let got = options.effective_kp();
    assert!(
        (got - expected).abs() < expected * 1e-12,
        "{got} vs {expected}"
    );
}

/// [Mos0Options] new_full stores every parameter
///
/// **Given** the six new_full arguments
/// **When** `new_full` is called
/// **Then** all six fields equal the arguments
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/mod.rs` - `Mos0Options::new_full`
///   (kills the `Default::default()` FnValue replacement and every field
///   deletion)
///
/// **Characterization**
/// - new_full stores all six fields exactly.
///
/// Tags: [contract,models]
#[test]
fn test_mos0_new_full_stores_fields() {
    let options = Mos0Options::new_full(1.2, 3e-4, Some(0.03), 2.0, Some(0.5), 0.65);
    assert_eq!(options.vt0, 1.2);
    assert_eq!(options.kp, 3e-4);
    assert_eq!(options.lambda, Some(0.03));
    assert_eq!(options.level, 2.0);
    assert_eq!(options.gamma, Some(0.5));
    assert_eq!(options.phi, 0.65);
}

/// [ChannelType] the sign is +1 for N and -1 for P
///
/// **Given** both channel types
/// **When** `sign` is called
/// **Then** it is 1.0 and -1.0
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/mod.rs` - `ChannelType::sign`
///   (kills the `-` deletion: PMOS must be -1)
///
/// **Characterization**
/// - Channel sign is +1 for N and -1 for P.
///
/// Tags: [contract,models]
#[test]
fn test_channel_sign() {
    assert_eq!(ChannelType::NChannel.sign(), 1.0);
    assert_eq!(ChannelType::PChannel.sign(), -1.0);
}

/// Assert two capacitance tuples are relatively equal.
fn assert_caps_close(got: (f64, f64, f64, f64, f64), want: (f64, f64, f64, f64, f64)) {
    let pairs = [
        (got.0, want.0),
        (got.1, want.1),
        (got.2, want.2),
        (got.3, want.3),
        (got.4, want.4),
    ];
    pairs
        .iter()
        .for_each(|(g, w)| assert!((g - w).abs() <= 1e-12 * w.abs().max(1e-15), "{g} vs {w}"));
}

/// [Mos0Bundle] terminal capacitances across the three regions
///
/// **Given** a MOSFET with TOX, overlap and junction parameters, VT0=1
/// **When** `capacitances` is evaluated in saturation, triode and cutoff
/// **Then** each region returns the Meyer-model values
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/nonlinear.rs` - `junction_capacitance`,
///   `overlap_capacitance`, `intrinsic_capacitances`,
///   `Mos0Bundle::capacitances`
///   (kills the arithmetic and boundary replacements in all four)
///
/// **Characterization**
/// - Meyer-model capacitances across saturation, triode and cutoff against hand values.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_mos0_capacitances_regions() {
    use crate::spot::EPS_OX;
    let options = Mos0Options {
        vt0: 1.0,
        tox: Some(1e-7),
        width: 100e-6,
        length: 100e-6,
        cgso: Some(1e-10),
        cgdo: Some(2e-10),
        cgbo: Some(3e-10),
        cbd: Some(2e-12),
        cbs: Some(1e-12),
        pb: 0.8,
        mj: 0.5,
        ..Default::default()
    };
    let mos = mos0_with(options);
    let c_gate = EPS_OX / 1e-7 * 100e-6 * 100e-6;
    let junction = |v: f64| 2e-12 / (1.0 - v.min(0.8 * 0.9) / 0.8).sqrt();

    // Saturation: v_ds = 5 > v_ov = 2
    assert_caps_close(
        mos.capacitances(3.0, -2.0, -5.0, 0.0),
        (
            1e-10 + 2.0 * c_gate / 3.0,
            2e-10,
            3e-10,
            junction(-5.0),
            1e-12,
        ),
    );
    // Triode: v_ds = 0.5 < v_ov
    assert_caps_close(
        mos.capacitances(3.0, 2.5, -5.0, 0.0),
        (
            1e-10 + c_gate / 2.0,
            2e-10 + c_gate / 2.0,
            3e-10,
            junction(-5.0),
            1e-12,
        ),
    );
    // Cutoff: v_ov < 0
    assert_caps_close(
        mos.capacitances(0.2, -1.0, -5.0, 0.0),
        (1e-10, 2e-10, 3e-10 + c_gate, junction(-5.0), 1e-12),
    );
}

/// [Mos0Bundle] AC parameters are exact in saturation, incl. body effect
///
/// **Given** VT0=1, KP=1e-4, LAMBDA=0.02, TOX set, first without GAMMA at
/// Vgs=3/Vds=5/Vbs=0, then with GAMMA=0.5 at Vbs=0.2, then exactly at the
/// gm boundary Vgs=1.005
/// **When** `ac_params` is evaluated
/// **Then** gm, gds, gmb and c_gs match the hand-computed square-law values
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/reactive.rs` - `Mos0Bundle::ac_params`,
///   `Mos0Bundle::small_signal_params`
///   (kills the arithmetic and comparison replacements in both)
///
/// **Characterization**
/// - gm/gds/gmb/c_gs against square-law values incl. body effect and weak-inversion fallback.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_mos0_ac_params_exact() {
    use crate::spot::EPS_OX;
    let base = Mos0Options {
        vt0: 1.0,
        kp: 1e-4,
        lambda: Some(0.02),
        phi: 0.7,
        tox: Some(1e-7),
        width: 100e-6,
        length: 100e-6,
        ..Default::default()
    };
    let mos = mos0_with(base.clone());
    let c_gate = EPS_OX / 1e-7 * 100e-6 * 100e-6;
    let (v_gs, v_ds, v_bs) = (3.0, 5.0, 0.0);
    let v_overdrive = v_gs - 1.0;
    let clm = 0.02f64.mul_add(v_ds, 1.0);
    let i_d = 1e-4 / 2.0 * v_overdrive * v_overdrive * clm;
    let params = mos.ac_params(v_gs, v_ds, v_bs);
    let gm_expected = 2.0 * i_d / v_overdrive;
    assert!((params.gm - gm_expected).abs() < gm_expected * 1e-12);
    let gds_expected = 0.02 * i_d;
    assert!((params.gds - gds_expected).abs() < gds_expected * 1e-12);
    assert_eq!(params.gmb, 1e-6);
    assert!((params.c_gs - 2.0 * c_gate / 3.0).abs() < c_gate * 1e-12);

    // Body effect: vth = VT0 + GAMMA*(sqrt(PHI - Vbs) - sqrt(PHI))
    let with_gamma = mos0_with(Mos0Options {
        gamma: Some(0.5),
        ..base
    });
    let v_bs = 0.2;
    let vth = 0.5f64.mul_add((0.7f64 - v_bs).sqrt() - 0.7f64.sqrt(), 1.0);
    let v_overdrive = v_gs - vth;
    let params = with_gamma.ac_params(v_gs, v_ds, v_bs);
    let gm_expected = 2.0 * (1e-4 / 2.0 * v_overdrive * v_overdrive * clm) / v_overdrive;
    assert!((params.gm - gm_expected).abs() < gm_expected * 1e-12);
    let gmb_expected = gm_expected * 0.5 / (2.0 * (0.7f64 - v_bs).sqrt());
    assert!((params.gmb - gmb_expected).abs() < gmb_expected * 1e-9);

    // Weak inversion: exactly at the 0.01 overdrive boundary gm falls back.
    // (vt0 = 0 and v_gs = 0.01 keep the subtraction exact in f64.)
    let weak = mos0_with(Mos0Options { vt0: 0.0, ..base });
    let params = weak.ac_params(0.01, 5.0, 0.0);
    assert_eq!(params.gm, 1e-6);
}

/// [Mos0Bundle] model name and bulk accessors
///
/// **Given** a MOSFET with and without a bulk terminal
/// **When** the model name is set
/// **Then** `model_name`/`bulk` reflect it
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/mod.rs` - `Mos0Bundle::model_name`,
///   `Mos0Bundle::set_model_name`, `Mos0Bundle::bulk`
///   (kills the `None` and `()` FnValue replacements)
///
/// **Characterization**
/// - model_name set/get and bulk accessor for present and absent bulk.
///
/// Tags: [contract,models]
#[test]
fn test_mos0_model_name_and_bulk_accessors() {
    let mut mos = mos0_with(Mos0Options::default());
    assert_eq!(mos.model_name(), None);
    mos.set_model_name(Some(Arc::from("NMOS")));
    let expected = Arc::from("NMOS");
    assert_eq!(mos.model_name(), Some(&expected));
    assert!(mos.bulk().is_some());

    let no_bulk = Mos0Bundle::new(Arc::from("M2"), None, None, None, None, None);
    assert_eq!(no_bulk.bulk(), None);
}

/// [Mos0Bundle] capacitance boundaries: clamp, body effect and channel edges
///
/// **Given** a MOSFET with junction/capacitance parameters, VT0=1
/// **When** `capacitances` is evaluated just past the 0.9*PB clamp, with
/// GAMMA set at a bias where the threshold crosses v_gs, and at v_ds = 0 and
/// v_ds = v_ov exactly
/// **Then** the clamp, the body-effect threshold and the region boundaries
/// are exact
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/nonlinear.rs` - `junction_capacitance`,
///   `intrinsic_capacitances`
///   (kills `pb * 0.9` -> `pb + 0.9`, `phi - v_bs` arithmetic and `>`/`<` ->
///   `>=`/`<=` on the triode region)
///
/// **Characterization**
/// - Junction clamp at 0.9*PB, body-effect threshold and the v_ds region boundaries.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_mos0_capacitance_boundaries() {
    use crate::spot::EPS_OX;
    let options = Mos0Options {
        vt0: 1.0,
        tox: Some(1e-7),
        width: 100e-6,
        length: 100e-6,
        cbd: Some(2e-12),
        pb: 0.8,
        mj: 0.5,
        ..Default::default()
    };
    let mos = mos0_with(options.clone());
    let c_gate = EPS_OX / 1e-7 * 100e-6 * 100e-6;

    // Clamped junction: v_bd = 0.8 > 0.9*PB = 0.72
    let (_, _, _, cbd, _) = mos.capacitances(3.0, -2.0, 0.8, 0.0);
    let expected = 2e-12 / (1.0f64 - 0.72 / 0.8).sqrt();
    assert!(
        (cbd - expected).abs() < expected * 1e-12,
        "{cbd} vs {expected}"
    );

    // Body effect at the threshold: GAMMA=0.5, Vbs=0.2 -> vth = 0.935,
    // v_gs = 0.95 is just above it; a wrong threshold flips to cutoff.
    let with_gamma = mos0_with(Mos0Options {
        gamma: Some(0.5),
        ..options
    });
    let (cgs, _, _, _, _) = with_gamma.capacitances(0.95, -2.0, -5.0, 0.2);
    let expected = 2.0 * c_gate / 3.0;
    assert!(
        (cgs - expected).abs() < c_gate * 1e-12,
        "{cgs} vs {expected}"
    );

    // v_ds = 0 exactly: saturation (the triode check needs v_ds > 0).
    let (cgs, cgd, _, _, _) = mos.capacitances(3.0, 3.0, -5.0, 0.0);
    assert!((cgs - 2.0 * c_gate / 3.0).abs() < c_gate * 1e-12);
    assert_eq!(cgd, 0.0);

    // v_ds = v_ov exactly: saturation (the triode check needs v_ds < v_ov).
    let (cgs, _, _, _, _) = mos.capacitances(3.0, 1.0, -5.0, 0.0);
    assert!((cgs - 2.0 * c_gate / 3.0).abs() < c_gate * 1e-12);
}

/// [Mos0Bundle] output conductance without LAMBDA and at v_ds = 0
///
/// **Given** a MOSFET without LAMBDA, then with it
/// **When** `ac_params` is evaluated at v_ds = 5 and v_ds = 0
/// **Then** gds is gm/100 or 1e-6 (without LAMBDA) and lambda*i_d or 1e-6
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/reactive.rs` - `Mos0Bundle::small_signal_params`
///   (kills `>` -> `==`/`<`/`>=` on both gds branches and `/` -> `%`/`*`)
///
/// **Characterization**
/// - gds branches: gm/100 without LAMBDA, lambda*id with it, 1e-6 at v_ds=0.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_mos0_gds_branches() {
    let no_lambda = mos0_with(Mos0Options {
        vt0: 1.0,
        kp: 1e-4,
        phi: 0.7,
        ..Default::default()
    });
    let gm = |params: MOSFETACParams| params.gm;
    let forward = no_lambda.ac_params(3.0, 5.0, 0.0);
    assert!((forward.gds - gm(forward) / 100.0).abs() < 1e-15);
    assert_eq!(no_lambda.ac_params(3.0, 0.0, 0.0).gds, 1e-6);

    let with_lambda = mos0_with(Mos0Options {
        vt0: 1.0,
        kp: 1e-4,
        lambda: Some(0.02),
        phi: 0.7,
        ..Default::default()
    });
    let forward = with_lambda.ac_params(3.0, 5.0, 0.0);
    let clm = 0.02f64.mul_add(5.0, 1.0);
    let i_d = 1e-4 / 2.0 * 2.0 * 2.0 * clm;
    assert!(0.02f64.mul_add(-i_d, forward.gds).abs() < 1e-18);
    assert_eq!(with_lambda.ac_params(3.0, 0.0, 0.0).gds, 1e-6);
}

/// [Mos0Bundle] AC parameters in triode carry the junction capacitances
///
/// **Given** a MOSFET with TOX, CBD, CBS, PB=0.8, VT0=1
/// **When** `ac_params(3.0, 0.5, 0.0)` is evaluated (triode)
/// **Then** c_gs = c_gate/2 and c_bd is the junction at v_bd = -0.5
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/reactive.rs` - `Mos0Bundle::small_signal_params`
///   (kills `-` -> `+`/`/` on the capacitances arguments `v_gs - v_ds` and
///   `v_bs - v_ds`)
///
/// **Characterization**
/// - Triode: c_gs = c_gate/2 and c_bd from the junction formula.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_mos0_ac_params_triode_junctions() {
    use crate::spot::EPS_OX;
    let options = Mos0Options {
        vt0: 1.0,
        kp: 1e-4,
        lambda: Some(0.02),
        phi: 0.7,
        tox: Some(1e-7),
        width: 100e-6,
        length: 100e-6,
        cbd: Some(2e-12),
        pb: 0.8,
        mj: 0.5,
        ..Default::default()
    };
    let mos = mos0_with(options);
    let c_gate = EPS_OX / 1e-7 * 100e-6 * 100e-6;
    let params = mos.ac_params(3.0, 0.5, 0.0);
    assert!(
        (params.c_gs - c_gate / 2.0).abs() < c_gate * 1e-12,
        "c_gs = {}",
        params.c_gs
    );
    let expected_cbd = 2e-12 / (1.0f64 - (-0.5) / 0.8).sqrt();
    assert!(
        (params.c_bd - expected_cbd).abs() < expected_cbd * 1e-9,
        "c_bd = {} vs {expected_cbd}",
        params.c_bd
    );
}

/// [SerdeMos0] processing creates a MOSFET with all terminals
///
/// **Given** a SerdeMos0 "M1" with gate, drain and source names
/// **When** it is processed into an element
/// **Then** the terminals have indices 0, 1, 2 and three variables exist
///
/// **Characterization**
/// - Coverage test for the serde conversion; exact terminal indices.
#[test]
fn test_serde_mos0_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    use crate::models::Element;
    let serde_mos = crate::models::mosfet::serde::SerdeMos0 {
        name: "M1".to_string(),
        gate: "g".to_string(),
        drain: "d".to_string(),
        source: "s".to_string(),
    };
    let mut variables = Vec::new();
    let mut var_map = std::collections::HashMap::new();
    let element = serde_mos.process(&mut variables, &mut var_map);
    match element {
        Element::Mos0(mos) => {
            assert_eq!(&*mos.name(), "M1");
            assert_eq!(mos.g_idx(), Some(0));
            assert_eq!(mos.d_idx(), Some(1));
            assert_eq!(mos.s_idx(), Some(2));
        }
        other => panic!("expected mos0, got {other:?}"),
    }
    assert_eq!(variables.len(), 3);
}

/// [Mos0Bundle] resolve_model applies model-card overrides and polarity
///
/// **Given** a PMOS model card carrying core, geometry and capacitance
/// parameters, and an N-channel card without them
/// **When** `resolve_model` resolves the registry entries
/// **Then** the channel polarity follows the model type and every named
/// parameter lands on the options
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/mod.rs` - `Mos0Bundle::resolve_model`
///   (kills the no-op body replacement, the inverted PMOS comparison and
///   the parameter-override copies)
///
/// Tags: [contract,models]
#[test]
fn test_mos0_resolve_model_overrides() {
    use crate::frontends::spice::{ModelParams, ModelType};
    use std::collections::HashMap;

    let card = |model_type: ModelType, params: &[(&str, f64)]| {
        ModelParams::from_map(
            model_type,
            params
                .iter()
                .map(|(k, v)| (k.to_string(), *v))
                .collect::<HashMap<_, _>>(),
        )
    };

    // Full PMOS card: polarity flip plus every override.
    let mut mos = mos0_with(Mos0Options::default());
    mos.set_model_name(Some(Arc::from("pmod")));
    let mut registry = HashMap::new();
    registry.insert(
        "pmod".to_string(),
        card(
            ModelType::Pmos,
            &[
                ("vto", 0.8),
                ("kp", 2e-4),
                ("lambda", 0.01),
                ("level", 3.0),
                ("l", 2e-6),
                ("w", 5e-6),
                ("gamma", 0.4),
                ("phi", 0.7),
                ("tox", 9e-9),
                ("cgso", 2e-12),
                ("cgdo", 3e-12),
                ("cgbo", 5e-12),
                ("cbd", 7e-12),
                ("cbs", 11e-12),
                ("pb", 0.75),
                ("mj", 0.4),
                ("is", 1e-13),
            ],
        ),
    );
    mos.resolve_model(&registry);
    let o = mos.options();
    assert_eq!(o.channel, ChannelType::PChannel);
    assert_eq!(o.vt0, 0.8);
    assert_eq!(o.kp, 2e-4);
    assert_eq!(o.lambda, Some(0.01));
    assert_eq!(o.level, 3.0);
    assert_eq!(o.length, 2e-6);
    assert_eq!(o.width, 5e-6);
    assert_eq!(o.gamma, Some(0.4));
    assert_eq!(o.phi, 0.7);
    assert_eq!(o.tox, Some(9e-9));
    assert_eq!(o.cgso, Some(2e-12));
    assert_eq!(o.cgdo, Some(3e-12));
    assert_eq!(o.cgbo, Some(5e-12));
    assert_eq!(o.cbd, Some(7e-12));
    assert_eq!(o.cbs, Some(11e-12));
    assert_eq!(o.pb, 0.75);
    assert_eq!(o.mj, 0.4);
    assert_eq!(o.is, Some(1e-13));

    // N-channel card: polarity stays N, KP stays (no derivation).
    let mut mos = mos0_with(Mos0Options::default());
    mos.set_model_name(Some(Arc::from("nmod")));
    let mut registry = HashMap::new();
    registry.insert("nmod".to_string(), card(ModelType::Nmos, &[("vto", 0.6)]));
    mos.resolve_model(&registry);
    assert_eq!(mos.options().channel, ChannelType::NChannel);
    assert_eq!(mos.options().vt0, 0.6);
}

/// [Mos0Bundle] resolve_model derives KP and GAMMA from process data
///
/// **Given** TOX with UO (but no KP), and TOX with NSUB (but no GAMMA)
/// **When** `resolve_model` resolves the cards
/// **Then** KP = UO·1e-4·(EPS_OX/TOX) and
/// GAMMA = sqrt(2·q·EPS_SI·NSUB·1e6)/cox as ngspice derives them
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/mod.rs` - `Mos0Bundle::resolve_model`
///   (kills the process-parameter arithmetic mutants)
///
/// Tags: [contract,models,numerical]
#[test]
fn test_mos0_resolve_model_derives_process_params() {
    use crate::frontends::spice::{ModelParams, ModelType};
    use crate::spot::{ELE_CHRG, EPS_OX, EPS_SI};
    use std::collections::HashMap;

    let card = |params: &[(&str, f64)]| {
        ModelParams::from_map(
            ModelType::Nmos,
            params
                .iter()
                .map(|(k, v)| (k.to_string(), *v))
                .collect::<HashMap<_, _>>(),
        )
    };

    // KP from TOX + UO.
    let tox = 1e-8;
    let uo = 25.0;
    let mut mos = mos0_with(Mos0Options::default());
    mos.set_model_name(Some(Arc::from("proc")));
    let mut registry = HashMap::new();
    registry.insert(
        "proc".to_string(),
        card(&[("tox", tox), ("uo", uo), ("nsub", 1e16)]),
    );
    mos.resolve_model(&registry);
    let cox = EPS_OX / tox;
    assert_eq!(mos.options().kp, uo * 1e-4 * cox);
    // GAMMA derivation needs an absent GAMMA card; NSUB was given.
    let want_gamma = (2.0 * ELE_CHRG * EPS_SI * 1e16 * 1e6).sqrt() / cox;
    assert_eq!(mos.options().gamma, Some(want_gamma));
}
