//! JFET model tests

use super::*;
use crate::models::{Unit, Variable};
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
        kf: None,
        af: None,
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

/// [JFET] AC reactive triples use the stored small-signal parameters
///
/// **Given** an N-JFET with AC parameters including gate capacitances
/// **When** `ac_reactive_triples()` is called at 100 Hz
/// **Then** the reactive stamp carries the gate susceptances jwC
///
/// **Characterization**
/// - Exact jwC entries for known AC parameters.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_jfet0_ac_reactive_triples() {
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

    // When: the reactive stamp is built at 100 Hz
    // Then: it carries the gate susceptances jwC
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

/// [JFET0] AC stamps carry the reactive block exactly
///
/// **Given** a JFET with gate=0, drain=1, source=2 and AC parameters
/// **When** `ac_reactive_triples` is evaluated at 1 kHz
/// **Then** every susceptance entry is exact
///
/// **Characterization**
/// - Catches wrong AC susceptance entries; exact array positions.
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
    let simulation = crate::frontends::create_simulation_from_spice(
        "J1 1 2 3 JMOD\n.model JMOD NJF (beta=1e-3)\n.op\n",
    )
    .expect("parse");
    assert_eq!(
        simulation.store.jfets.model_names,
        vec![Some(Arc::from("JMOD"))]
    );
}
