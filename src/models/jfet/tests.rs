//! JFET model tests

use super::*;
use crate::models::{Unit, Variable};
use crate::sim::integration::CompanionCoeffs;
use crate::spot::UT;
use num::Complex;
use std::sync::Arc;

fn create_test_jfet(channel: ChannelType) -> Jfet0Bundle {
    let options = JfetOptions {
        beta: 1e-4,
        vto: -2.0,
        lambda: 0.0,
        is: 1e-14,
        n: 1.0,
        pb: 0.8,
        cgd: 0.0,
        cgs: 0.0,
        fc: 0.5,
        ikf: f64::INFINITY,
        br: 0.1,
        nrs: 0.0,
        nrd: 0.0,
    };

    Jfet0Bundle::with_indices(
        Arc::from("J1"),
        Some(Variable::new(Arc::from("vd"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("vg"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("vs"), Unit::Volt, 2)),
        channel,
        options,
        None,
    )
}

/// [JFET] N-channel is in cutoff below the threshold
///
/// **Given** an N-JFET with Vd=0, Vg=-3 (below Vto) and Vs=0
/// **When** `pairs()` is evaluated
/// **Then** the drain current is ~0 (only the gate diode may conduct)
///
/// **Characterization**
/// - Cutoff region: drain current below 1e-12 for Vg below Vto.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_njf_cutoff() {
    let jfet = create_test_jfet(ChannelType::NChannel);
    let x_vec = vec![0.0, -3.0, 0.0]; // Vd=0, Vg=-3 (below Vto), Vs=0

    let pairs = jfet.pairs(&x_vec);
    let pairs_slice = pairs.as_slice();

    // In cutoff, channel current should be ~0 (gate diode current may be non-zero)
    let i_d = pairs_slice
        .iter()
        .find(|(idx, _)| *idx == 0)
        .map(|(_, i)| *i)
        .unwrap_or(0.0);
    assert!(
        i_d.abs() < 1e-12,
        "NJF channel should be in cutoff (i_d={})",
        i_d
    );
}

/// [JFET] N-channel conducts in the triode region
///
/// **Given** an N-JFET with Vd=0.5, Vg=0 and Vs=0
/// **When** `pairs()` is evaluated
/// **Then** the drain current is significant
///
/// **Characterization**
/// - Triode bias must carry a significant drain current.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_njf_triode() {
    let jfet = create_test_jfet(ChannelType::NChannel);
    let x_vec = vec![0.5, 0.0, 0.0]; // Vd=0.5, Vg=0, Vs=0

    let pairs = jfet.pairs(&x_vec);
    let pairs_slice = pairs.as_slice();

    // In triode region, should have significant current
    let i_d = pairs_slice
        .iter()
        .find(|(idx, _)| *idx == 0)
        .map(|(_, i)| *i)
        .unwrap_or(0.0);
    assert!(i_d.abs() > 1e-6, "JFET should conduct in triode region");
}

/// [JFET] N-channel conducts in saturation
///
/// **Given** an N-JFET with Vd=5, Vg=0 and Vs=0
/// **When** `pairs()` is evaluated
/// **Then** the drain current is significant
///
/// **Characterization**
/// - Saturation bias must carry a significant drain current.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_njf_saturation() {
    let jfet = create_test_jfet(ChannelType::NChannel);
    let x_vec = vec![5.0, 0.0, 0.0]; // Vd=5, Vg=0, Vs=0

    let pairs = jfet.pairs(&x_vec);
    let pairs_slice = pairs.as_slice();

    // In saturation, should have significant current
    let i_d = pairs_slice
        .iter()
        .find(|(idx, _)| *idx == 0)
        .map(|(_, i)| *i)
        .unwrap_or(0.0);
    assert!(i_d.abs() > 1e-6, "JFET should conduct in saturation");
}

/// [JFET] P-channel is in cutoff above the threshold
///
/// **Given** a P-JFET with Vto=2, Vd=3, Vg=3 and Vs=0 (gate-drain junction at 0 V)
/// **When** `pairs()` is evaluated
/// **Then** the drain current is ~0 - the channel is cut off and only the
/// gate-source diode conducts (on the gate row)
///
/// **Characterization**
/// - P-channel cutoff above Vto: drain current below 1e-11.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_pjf_cutoff() {
    let mut jfet = create_test_jfet(ChannelType::PChannel);
    // PJF has opposite polarity
    jfet.options.vto = 2.0;

    let x_vec = vec![3.0, 3.0, 0.0]; // Vd=3, Vg=3 (above Vto for PJF), Vs=0

    let pairs = jfet.pairs(&x_vec);
    let pairs_slice = pairs.as_slice();

    // In cutoff, channel current should be ~0 (gate diode current may be non-zero)
    // Drain current is at index 0
    let i_d = pairs_slice
        .iter()
        .find(|(idx, _)| *idx == 0)
        .map(|(_, i)| *i)
        .unwrap_or(0.0);
    assert!(
        i_d.abs() < 1e-11,
        "PJF channel should be in cutoff (i_d={})",
        i_d
    );
}

/// [JFET] P-channel conducts in the triode region
///
/// **Given** a P-JFET with Vto=2, Vd=-0.5, Vg=0 and Vs=0
/// **When** `pairs()` is evaluated
/// **Then** the (negative) drain current is significant
///
/// **Characterization**
/// - P-channel triode: significant and negative drain current.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_pjf_triode() {
    let mut jfet = create_test_jfet(ChannelType::PChannel);
    jfet.options.vto = 2.0;

    let x_vec = vec![-0.5, 0.0, 0.0]; // Vd=-0.5, Vg=0, Vs=0

    let pairs = jfet.pairs(&x_vec);
    let pairs_slice = pairs.as_slice();

    // In triode region, should have significant current (negative for PJF)
    let i_d = pairs_slice
        .iter()
        .find(|(idx, _)| *idx == 0)
        .map(|(_, i)| *i)
        .unwrap_or(0.0);
    assert!(i_d.abs() > 1e-6, "PJF should conduct in triode region");
    assert!(i_d < 0.0, "PJF drain current should be negative");
}

/// [JFET] Conductance stamps are present and diagonally positive
///
/// **Given** an N-JFET biased at Vd=0.5, Vg=0, Vs=0
/// **When** `triples()` is evaluated
/// **Then** the stamp set is non-empty and every diagonal entry is positive
///
/// **Characterization**
/// - Stamp set non-empty and every diagonal non-negative; a stability property, not exact values.
///
/// Tags: [invariant,models]
#[test]
fn test_jfet_conductances() {
    let jfet = create_test_jfet(ChannelType::NChannel);
    let x_vec = vec![0.5, 0.0, 0.0]; // Vd=0.5, Vg=0, Vs=0

    let triples = jfet.triples(&x_vec);
    let triples_slice = triples.as_slice();

    // Should have non-zero conductances
    assert!(!triples_slice.is_empty(), "Should have conductance entries");

    // Check that diagonal entries are positive (for stability)
    triples_slice
        .iter()
        .filter(|(row, col, _)| row == col)
        .for_each(|(_, _, val)| {
            assert!(*val >= 0.0, "Diagonal conductance should be non-negative");
        });
}

/// [JFET] Model parameters resolve from an NJF model card
///
/// **Given** a JFET with model name NJF and a registry entry beta=2e-4, vto=-1.5
/// **When** `resolve_model()` is called
/// **Then** the bundle carries the model's beta and vto
///
/// **Characterization**
/// - Resolved model params override beta/vto while the channel stays N.
///
/// Tags: [contract,models]
#[test]
fn test_jfet_model_resolution() {
    use crate::frontends::spice::{ModelParams, ModelType};
    use std::collections::HashMap;

    let mut jfet = create_test_jfet(ChannelType::NChannel);
    jfet.model_name = Some(Arc::from("NJF"));

    let mut models = HashMap::new();
    let mut params = HashMap::new();
    params.insert("beta".to_string(), 2e-4);
    params.insert("vto".to_string(), -1.5);
    models.insert(
        "NJF".to_string(),
        ModelParams {
            model_type: ModelType::Nfet,
            params,
        },
    );

    jfet.resolve_model(&models);

    assert_eq!(jfet.options.beta, 2e-4);
    assert_eq!(jfet.options.vto, -1.5);
    assert_eq!(jfet.channel, ChannelType::NChannel);
}

/// [JFET] Model parameters resolve from a PJF model card
///
/// **Given** a JFET with model name PJF and a registry entry beta=1e-4, vto=2
/// **When** `resolve_model()` is called
/// **Then** the bundle carries the model's beta and vto
///
/// **Characterization**
/// - A PFET model card flips the channel to P and applies vto.
///
/// Tags: [contract,models]
#[test]
fn test_pjf_model_resolution() {
    use crate::frontends::spice::{ModelParams, ModelType};
    use std::collections::HashMap;

    let mut jfet = create_test_jfet(ChannelType::NChannel);
    jfet.model_name = Some(Arc::from("PJF"));

    let mut models = HashMap::new();
    let mut params = HashMap::new();
    params.insert("beta".to_string(), 1e-4);
    params.insert("vto".to_string(), 2.0);
    models.insert(
        "PJF".to_string(),
        ModelParams {
            model_type: ModelType::Pfet,
            params,
        },
    );

    jfet.resolve_model(&models);

    assert_eq!(jfet.channel, ChannelType::PChannel);
    assert_eq!(jfet.options.vto, 2.0);
}

/// [JFET] AC triples use the stored small-signal parameters
///
/// **Given** an N-JFET with AC parameters gm=2mS, gds=10uS and a gate-source conductance
/// **When** `ac_triples()` is called
/// **Then** the stamp carries the transconductance and the junction conductances
///
/// **Characterization**
/// - Exact gm/gds and jwC entries for known AC parameters.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_jfet0_ac_triples() {
    // Given: an N-JFET in AC mode (nodes d=0, g=1, s=2)
    let mut jfet = create_test_jfet(ChannelType::NChannel);
    jfet.set_ac_mode(JFETACParams {
        gm: 2e-3,
        gds: 1e-5,
        g_gate_d: 0.0,
        g_gate_s: 4e-5,
        c_gate_d: 1e-12,
        c_gate_s: 2e-12,
    });

    // When: ac_triples() is called
    let triples = jfet.ac_triples();
    let entries = triples.as_slice();

    // Then: the stamp carries the transconductance and the junction conductances
    assert!(
        entries.contains(&(0, 1, Complex::new(2e-3, 0.0))),
        "gm from gate to drain: {entries:?}"
    );
    assert!(
        entries.contains(&(2, 1, Complex::new(-2e-3, 0.0))),
        "gm into the source: {entries:?}"
    );
    assert!(
        entries.contains(&(1, 1, Complex::new(4e-5, 0.0))),
        "gate-source diode: {entries:?}"
    );
    assert!(
        entries.contains(&(0, 0, Complex::new(1e-5, 0.0))),
        "gds on the drain: {entries:?}"
    );

    // Then: the reactive stamp carries the gate susceptances jwC
    let omega = 2.0 * crate::spot::NUMERIC_PI * 100.0;
    let reactive = jfet.ac_reactive_triples(100.0).as_slice().to_vec();
    assert!(
        reactive.contains(&(1, 1, Complex::new(0.0, omega * 1e-12))),
        "gate-drain susceptance on the gate: {reactive:?}"
    );
    assert!(
        reactive.contains(&(1, 1, Complex::new(0.0, omega * 2e-12))),
        "gate-source susceptance on the gate: {reactive:?}"
    );
    assert!(
        reactive.contains(&(0, 0, Complex::new(0.0, omega * 1e-12))),
        "gate-drain susceptance on the drain: {reactive:?}"
    );
    assert!(
        reactive.contains(&(2, 2, Complex::new(0.0, omega * 2e-12))),
        "gate-source susceptance on the source: {reactive:?}"
    );
}

/// [Jfet0Bundle] Jacobian matches numerical differentiation
///
/// **Given** an N-JFET at a triode bias point
/// **When** the analytic Jacobian is compared with central differences of
/// the Newton residual `F(x) = A(x)*x - b(x)`
/// **Then** every entry agrees within tolerance - the Jacobian is the exact
/// derivative of the residual the Newton loop minimises
///
/// **Characterization**
/// - Strong oracle: analytic Jacobian vs central differences of the Newton residual.
///
/// Tags: [invariant,models,numerical]
#[test]
fn test_jfet_jacobian_matches_numeric_derivative() {
    // Given: an N-JFET at a triode bias point (Vd, Vg, Vs)
    let jfet = create_test_jfet(ChannelType::NChannel);
    let x = [0.8, 0.1, 0.0];

    let residual = |point: &[Numeric; 3]| -> [Numeric; 3] {
        let (triples, pairs) = jfet.nonlinear_stamps(point, UT, &CompanionCoeffs::dc(), point);
        let mut f = [0.0; 3];
        pairs
            .as_slice()
            .iter()
            .for_each(|&(row, value)| f[row] -= value);
        triples
            .as_slice()
            .iter()
            .for_each(|&(row, col, value)| f[row] = value.mul_add(point[col], f[row]));
        f
    };

    // When: central differences are computed for every entry
    let h = 1e-6;
    let numeric: [[Numeric; 3]; 3] = std::array::from_fn(|row| {
        std::array::from_fn(|col| {
            let mut plus = x;
            let mut minus = x;
            plus[col] += h;
            minus[col] -= h;
            (residual(&plus)[row] - residual(&minus)[row]) / (2.0 * h)
        })
    });

    let (triples, _) = jfet.nonlinear_stamps(&x, UT, &CompanionCoeffs::dc(), &x);
    let mut analytic = [[0.0; 3]; 3];
    triples
        .as_slice()
        .iter()
        .for_each(|&(row, col, value)| analytic[row][col] += value);

    // Then: every analytic entry agrees with the numeric one
    analytic
        .iter()
        .zip(numeric.iter())
        .enumerate()
        .flat_map(|(row, (analytic_row, numeric_row))| {
            analytic_row
                .iter()
                .zip(numeric_row.iter())
                .enumerate()
                .map(move |(col, (&analytic, &numeric_value))| (row, col, analytic, numeric_value))
        })
        .for_each(|(row, col, analytic, numeric_value)| {
            assert_entry(row, col, analytic, numeric_value);
        });
}

/// Assert one Jacobian entry against its numerical derivative.
fn assert_entry(row: usize, col: usize, analytic: Numeric, numeric_value: Numeric) {
    let tolerance = 1e-4 * (1.0 + numeric_value.abs());
    assert!(
        (analytic - numeric_value).abs() <= tolerance,
        "entry ({row},{col}): analytic {analytic} vs numeric {numeric_value}"
    );
}

/// [Jfet0Bundle] pnjlim engages on a large forward gate-source step
///
/// **Given** an N-JFET evaluated at V_GS = 0.9 V, once with the previous
/// iterate equal to it and once with a 0.5 V previous iterate
/// **When** the nonlinear stamps are produced
/// **Then** the limited evaluation differs from the unlimited one
///
/// **Characterization**
/// - Limiting must change the Jacobian when the previous iterate is far; only difference, not correctness, is checked.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_jfet0_pnjlim_engages() {
    // Given: a JFET (d=0, g=1, s=2) and two previous-iterate references
    let jfet = create_test_jfet(ChannelType::NChannel);
    let x = [0.0, 0.9, 0.0];
    let previous = [0.0, 0.5, 0.0];

    // When: evaluated unlimited (previous == x) and limited (previous 0.5 V)
    let unlimited = jfet.nonlinear_stamps(&x, UT, &CompanionCoeffs::dc(), &x);
    let limited = jfet.nonlinear_stamps(&x, UT, &CompanionCoeffs::dc(), &previous);

    // Then: the limited Jacobian differs
    assert_ne!(unlimited.0.as_slice(), limited.0.as_slice());
}

/// A JFET with gate=0, drain=1, source=2 and the given options.
fn jfet_with(options: JfetOptions) -> Jfet0Bundle {
    Jfet0Bundle {
        name: Arc::from("J1"),
        drain: Some(Variable::new(Arc::from("D"), Unit::Volt, 1)),
        gate: Some(Variable::new(Arc::from("G"), Unit::Volt, 0)),
        source: Some(Variable::new(Arc::from("S"), Unit::Volt, 2)),
        model_name: None,
        options,
        channel: ChannelType::NChannel,
        ac_mode: None,
    }
}

/// [JFET0] gate junction capacitances match the depletion model
///
/// **Given** CGD=2p, CGS=1p, PB=0.8, FC=0.5
/// **When** `capacitances` is evaluated in reverse bias, at the FC boundary
/// and in large forward bias
/// **Then** it matches CJO/(1-V/PB)^0.5 below FC*PB and the linearized form
/// at and above it
///
/// **Mutation coverage**
/// - `src/models/jfet/jfet0/reactive.rs` - `Jfet0Bundle::junction_capacitance`,
///   `Jfet0Bundle::capacitances`
///   (kills the `<` variants, the arithmetic replacements and the tuple
///   FnValue replacement)
///
/// **Characterization**
/// - Catches wrong junction capacitance in each region; independent
///   depletion-model oracle.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_jfet_capacitances_exact() {
    let jfet = jfet_with(JfetOptions {
        cgd: 2e-12,
        cgs: 1e-12,
        pb: 0.8,
        fc: 0.5,
        ..JfetOptions::default()
    });
    let junction = |v: f64, cjo: f64| {
        let (pb, fc, m) = (0.8f64, 0.5f64, 0.5f64);
        if v < fc * pb {
            cjo / (1.0 - v / pb).powf(m)
        } else {
            let cjo_fc = cjo / (1.0 - fc).powf(m);
            let v_ratio = v / pb;
            cjo_fc * (1.0 - m * (v_ratio - fc) / (1.0 - fc))
        }
    };
    assert_eq!(
        jfet.capacitances(-0.8, 0.5),
        (junction(-0.8, 2e-12), junction(0.5, 1e-12))
    );
    assert_eq!(
        jfet.capacitances(0.4, 0.4),
        (junction(0.4, 2e-12), junction(0.4, 1e-12))
    );
    assert_eq!(
        jfet.capacitances(0.6, 0.6),
        (junction(0.6, 2e-12), junction(0.6, 1e-12))
    );
}

/// [JFET0] AC stamps carry the small-signal block exactly
///
/// **Given** a JFET with gate=0, drain=1, source=2 and AC parameters
/// **When** `ac_triples` and `ac_reactive_triples` are evaluated at 1 kHz
/// **Then** every admittance and transconductance entry is exact
///
/// **Mutation coverage**
/// - `src/models/jfet/jfet0/reactive.rs` - `Jfet0Bundle::push_admittance`,
///   `Jfet0Bundle::push_transconductance`
///   (kills the `-` deletions on the off-diagonal entries)
///
/// **Characterization**
/// - Catches wrong AC admittance signs or blocks; exact arrays.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_jfet_ac_stamps_exact() {
    let mut jfet = jfet_with(JfetOptions::default());
    let params = JFETACParams {
        gm: 0.5,
        gds: 0.2,
        g_gate_d: 0.1,
        g_gate_s: 0.05,
        c_gate_d: 2e-12,
        c_gate_s: 1e-12,
    };
    jfet.set_ac_mode(params);

    let real = |v: f64| Complex::new(v, 0.0);
    assert_eq!(
        jfet.ac_triples().as_slice(),
        &[
            (1, 1, real(0.2)),
            (2, 2, real(0.2)),
            (1, 2, real(-0.2)),
            (2, 1, real(-0.2)),
            (1, 0, real(0.5)),
            (1, 2, real(-0.5)),
            (2, 0, real(-0.5)),
            (2, 2, real(0.5)),
            (0, 0, real(0.1)),
            (1, 1, real(0.1)),
            (0, 1, real(-0.1)),
            (1, 0, real(-0.1)),
            (0, 0, real(0.05)),
            (2, 2, real(0.05)),
            (0, 2, real(-0.05)),
            (2, 0, real(-0.05)),
        ]
    );

    let omega = 2.0 * std::f64::consts::PI * 1e3;
    let reactive = jfet.ac_reactive_triples(1e3);
    let entries = reactive.as_slice();
    assert_eq!(entries[0], (0, 0, Complex::new(0.0, omega * 2e-12)));
    assert_eq!(entries[4], (0, 0, Complex::new(0.0, omega * 1e-12)));
}

/// [JFET0] terminal indices are exact
///
/// **Given** a JFET with gate=0, drain=1, source=2
/// **When** `g_idx` is queried
/// **Then** it returns Some(0), not a constant substitute
///
/// **Mutation coverage**
/// - `src/models/jfet/mod.rs` - `Jfet0Bundle::g_idx`
///   (kills the `Some(1)` FnValue replacement)
///
/// **Characterization**
/// - Catches constant index substitutes; distinct terminal indices.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_jfet_terminal_indices() {
    let jfet = jfet_with(JfetOptions::default());
    assert_eq!(jfet.g_idx(), Some(0));
    assert_eq!(jfet.d_idx(), Some(1));
    assert_eq!(jfet.s_idx(), Some(2));
}

/// [JFET0] the SPICE model name survives parsing
///
/// **Given** a SPICE deck with a JFET line naming model JMOD
/// **When** the deck is parsed
/// **Then** the JFET element carries model name JMOD
///
/// **Mutation coverage**
/// - `src/models/jfet/spice.rs` - `<impl ProcessSpiceElement for Jfet0Bundle>::process`
///   (kills the `!` deletion on the empty-model check: a non-empty name would
///   be dropped)
///
/// **Characterization**
/// - Catches a dropped model name on the JFET parse path.
///
/// Tags: [regression,frontend,boundary]
#[test]
fn test_jfet_spice_model_name_is_kept() {
    use crate::models::Element;
    let simulation = crate::frontends::create_simulation_from_spice(
        "J1 1 2 3 JMOD\n.model JMOD NJF (beta=1e-3)\n.op\n",
    )
    .expect("parse");
    let model_name = simulation
        .elements
        .iter()
        .find_map(|element| match element {
            Element::Jfet0(jfet) => Some(jfet.model_name.clone()),
            _ => None,
        });
    assert_eq!(model_name, Some(Some(Arc::from("JMOD"))));
}
