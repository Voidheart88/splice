//! Phase-A measurement for the model-evaluation compute-savings plan
//! (`docs/notes/model-eval-compute-savings-plan-2026-12-29.md`).
//!
//! Manual benchmark, ignored by default. Run with:
//! `cargo test --lib leveling_timing -- --ignored --nocapture`
//!
//! Measures, family-directly on the SoA store (no Newton convergence, a
//! fixed iterate stands in for the solution):
//! 1. The Gummel-Poon chain overhead: Bjt1 (q_b machinery) vs Bjt0
//!    (Ebers-Moll transport) per Newton-iteration evaluation, plus the
//!    stated-GP-parameters contrast.
//! 2. The MOS level-dispatch cost: homogeneous LEVEL mixtures vs an
//!    interleaved one (what per-level slice dispatch would remove).
//! 3. The reactive-free dead compute: AC reactive stamping and transient
//!    capacitance evaluation for families with no reactive parameters
//!    stated, contrasted with capacitance-parameterized variants.
//!
//! All variants of one comparison run round-robin (interleaved rounds), so
//! machine drift hits them equally and the per-variant medians compare.

use std::sync::Arc;
use std::time::Instant;

use crate::models::Element;
use crate::models::Elements;
use crate::models::Unit;
use crate::models::Variable;
use crate::models::bjt::bjt0::Bjt0Bundle;
use crate::models::bjt::bjt1::Bjt1Bundle;
use crate::models::bjt::bjt1::Bjt1Options;
use crate::models::jfet::ChannelType;
use crate::models::jfet::Jfet0Bundle;
use crate::models::jfet::JfetOptions;
use crate::models::mosfet::Mos0Bundle;
use crate::models::mosfet::Mos0Options;
use crate::sim::integration::CompanionCoeffs;
use crate::sim::options::IntegrationMethodEnum;
use crate::spot::Numeric;

const WARMUP: usize = 10;
const ROUNDS: usize = 60;
const DEVICES: usize = 1000;
const VT: Numeric = 0.025_852;

/// A node variable at `idx` - the store maps it to `NodeRef = idx + 1`.
fn var(name: &str, idx: usize) -> Variable {
    Variable::new(Arc::from(name), Unit::Volt, idx)
}

/// `n` Gummel-Poon BJT elements on consecutive variable triples.
fn bjt1_elements(options: &Bjt1Options, n: usize) -> Vec<Element> {
    (0..n)
        .map(|k| {
            let name = Arc::from(format!("J{k}").as_str());
            let base = Some(var("b", 3 * k));
            let collector = Some(var("c", 3 * k + 1));
            let emitter = Some(var("e", 3 * k + 2));
            Element::Bjt1(Bjt1Bundle::new(
                name,
                base,
                collector,
                emitter,
                Some(options.clone()),
                None,
            ))
        })
        .collect()
}

/// `n` Ebers-Moll BJT elements with default options.
fn bjt0_elements(n: usize) -> Vec<Element> {
    (0..n)
        .map(|k| {
            let name = Arc::from(format!("Q{k}").as_str());
            let base = Some(var("b", 3 * k));
            let collector = Some(var("c", 3 * k + 1));
            let emitter = Some(var("e", 3 * k + 2));
            Element::Bjt0(Bjt0Bundle::new(name, base, collector, emitter, None, None))
        })
        .collect()
}

/// `n` MOSFET elements on consecutive variable quadruples.
fn mos_elements(options: &Mos0Options, n: usize) -> Vec<Element> {
    (0..n)
        .map(|k| {
            let name = Arc::from(format!("M{k}").as_str());
            let gate = Some(var("g", 4 * k));
            let drain = Some(var("d", 4 * k + 1));
            let source = Some(var("s", 4 * k + 2));
            let bulk = Some(var("b", 4 * k + 3));
            Element::Mos0(Mos0Bundle::new(
                name,
                gate,
                drain,
                source,
                bulk,
                Some(options.clone()),
            ))
        })
        .collect()
}

/// `n` JFET elements on consecutive variable triples.
fn jfet_elements(options: &JfetOptions, n: usize) -> Vec<Element> {
    (0..n)
        .map(|k| {
            Element::Jfet0(Jfet0Bundle {
                name: Arc::from(format!("J{k}").as_str()),
                drain: Some(var("d", 3 * k)),
                gate: Some(var("g", 3 * k + 1)),
                source: Some(var("s", 3 * k + 2)),
                model_name: None,
                options: options.clone(),
                channel: ChannelType::NChannel,
                ac_mode: None,
            })
        })
        .collect()
}

/// Per-device nanoseconds per variant, as the median over `ROUNDS`
/// interleaved rounds of `dispatch(variant)`.
///
/// The variants run round-robin so machine drift (turbo, background load)
/// hits all of them equally; the interleaved per-variant medians are then
/// directly comparable.
fn interleaved_ns_per_device(variants: usize, dispatch: &mut dyn FnMut(usize)) -> Vec<f64> {
    (0..WARMUP).for_each(|round| dispatch(round % variants));
    let mut samples: Vec<Vec<f64>> = (0..variants).map(|_| Vec::new()).collect();
    (0..ROUNDS).for_each(|_| {
        (0..variants).for_each(|variant| {
            let start = Instant::now();
            dispatch(variant);
            let ns = start.elapsed().as_secs_f64() * 1e9 / DEVICES as f64;
            samples[variant].push(ns);
        });
    });
    samples
        .iter()
        .map(|variant| {
            let mut sorted = variant.clone();
            sorted.sort_by(|a, b| a.partial_cmp(b).expect("no NaN"));
            sorted[sorted.len() / 2]
        })
        .collect()
}

/// BJT Level Chain Evaluation Delta
///
/// **Given** three 1000-device BJT families on the SoA store - Bjt1 with
/// GP parameters at their neutral defaults (IKF/IKR/ISE/ISC absent), Bjt1
/// with them stated, and Bjt0 (Ebers-Moll transport)
/// **When** the per-Newton-iteration `nonlinear_stamps` evaluation runs
/// **Then** the per-device medians quantify what a level dispatch could
/// skip (Bjt1 neutral vs Bjt0) and what stating GP parameters adds
///
/// **Characterization**
/// - Measurement only; asserts nothing. Numbers are recorded manually in
///   the plan note. All three variants stamp the same 3x3 terminal block,
///   so the delta isolates evaluation cost.
///
/// Tags: [manual,benchmark]
#[test]
#[ignore = "manual benchmark: cargo test --lib leveling_timing -- --ignored --nocapture"]
fn bjt_level_chain_evaluation_delta() {
    let neutral = Bjt1Options {
        ikf: None,
        ikr: None,
        ise: None,
        isc: None,
        ..Bjt1Options::default()
    };
    let stated = Bjt1Options {
        va: 105.0,
        var: 2.5,
        ikf: Some(0.42),
        ikr: Some(0.03),
        ise: Some(3.279e-14),
        isc: Some(6.728e-15),
        ..Bjt1Options::default()
    };
    let n = DEVICES;
    let x: Vec<Numeric> = (0..3 * n)
        .map(|i| {
            if i % 3 == 0 {
                0.7
            } else if i % 3 == 1 {
                3.0
            } else {
                0.0
            }
        })
        .collect();
    let previous = vec![0.0; x.len()];
    let mut triplets = Vec::new();
    let mut pairs = Vec::new();

    let store_bjt1_neutral = Elements::from_elements(&bjt1_elements(&neutral, n));
    let store_bjt1_stated = Elements::from_elements(&bjt1_elements(&stated, n));
    let store_bjt0 = Elements::from_elements(&bjt0_elements(n));

    (0..WARMUP).for_each(|_| {
        store_bjt1_neutral.bjt1s.nonlinear_stamps(
            &x,
            VT,
            &CompanionCoeffs::dc(),
            &previous,
            &mut triplets,
            &mut pairs,
        );
    });
    let mut dispatch = |variant: usize| match variant {
        0 => store_bjt1_neutral.bjt1s.nonlinear_stamps(
            &x,
            VT,
            &CompanionCoeffs::dc(),
            &previous,
            &mut triplets,
            &mut pairs,
        ),
        1 => store_bjt1_stated.bjt1s.nonlinear_stamps(
            &x,
            VT,
            &CompanionCoeffs::dc(),
            &previous,
            &mut triplets,
            &mut pairs,
        ),
        _ => store_bjt0.bjt0s.nonlinear_stamps(
            &x,
            VT,
            &CompanionCoeffs::dc(),
            &previous,
            &mut triplets,
            &mut pairs,
        ),
    };
    let times = interleaved_ns_per_device(3, &mut dispatch);
    let t_neutral = times[0];
    let t_stated = times[1];
    let t_bjt0 = times[2];

    println!(
        "=== BJT level chain, per-device Newton evaluation (median of {ROUNDS} interleaved rounds)"
    );
    println!("Bjt1 GP-neutral (IKF/IKR/ISE/ISC absent)  {t_neutral:>9.2} ns/device");
    println!("Bjt1 GP-stated (BC546B-like knee/leakage) {t_stated:>9.2} ns/device");
    println!("Bjt0 Ebers-Moll transport                 {t_bjt0:>9.2} ns/device");
    println!(
        "chain overhead: Bjt1-neutral - Bjt0 = {:.2} ns/device; stated - neutral = {:.2} ns/device",
        t_neutral - t_bjt0,
        t_stated - t_neutral
    );
}

/// MOS Level Dispatch Heterogeneity Cost
///
/// **Given** three 1000-device MOSFET families - homogeneous LEVEL=1,
/// homogeneous LEVEL=3, and an interleaved half/half mixture
/// **When** the per-Newton-iteration `nonlinear_stamps` evaluation runs
/// **Then** the interleaved median shows what per-iteration level
/// branching costs on a mixed deck - the share a per-level slice
/// dispatch would remove
///
/// **Characterization**
/// - Measurement only; asserts nothing. Numbers are recorded manually in
///   the plan note.
///
/// Tags: [manual,benchmark]
#[test]
#[ignore = "manual benchmark: cargo test --lib leveling_timing -- --ignored --nocapture"]
fn mos_level_dispatch_heterogeneity_cost() {
    let level1 = Mos0Options {
        level: 1.0,
        vt0: 1.0,
        kp: 1e-3,
        lambda: Some(0.02),
        ..Mos0Options::default()
    };
    let level3 = Mos0Options {
        level: 3.0,
        vt0: 0.7,
        kp: 3.5e-5,
        ..Mos0Options::default()
    };
    let n = DEVICES;
    let x: Vec<Numeric> = (0..4 * n)
        .map(|i| match i % 4 {
            0 => 2.5,
            1 => 3.0,
            _ => 0.0,
        })
        .collect();
    let previous = vec![0.0; x.len()];
    let coeffs = CompanionCoeffs::dc();
    let mut triplets = Vec::new();
    let mut pairs = Vec::new();

    let mixed = |k: usize| {
        if k.is_multiple_of(2) {
            level1.clone()
        } else {
            level3.clone()
        }
    };
    let store_level1 = Elements::from_elements(&mos_elements(&level1, n));
    let store_level3 = Elements::from_elements(&mos_elements(&level3, n));
    let store_mixed = Elements::from_elements(&mos_elements_vec(&mixed, n));

    let mut dispatch = |variant: usize| match variant {
        0 => store_level1.mosfets.nonlinear_stamps(
            &x,
            VT,
            &coeffs,
            &previous,
            &mut triplets,
            &mut pairs,
        ),
        1 => store_level3.mosfets.nonlinear_stamps(
            &x,
            VT,
            &coeffs,
            &previous,
            &mut triplets,
            &mut pairs,
        ),
        _ => store_mixed.mosfets.nonlinear_stamps(
            &x,
            VT,
            &coeffs,
            &previous,
            &mut triplets,
            &mut pairs,
        ),
    };
    let times = interleaved_ns_per_device(3, &mut dispatch);
    let t_level1 = times[0];
    let t_level3 = times[1];
    let t_mixed = times[2];

    println!(
        "=== MOS level dispatch, per-device Newton evaluation (median of {ROUNDS} interleaved rounds)"
    );
    println!("homogeneous LEVEL=1   {t_level1:>9.2} ns/device");
    println!("homogeneous LEVEL=3   {t_level3:>9.2} ns/device");
    println!("interleaved 1/3 mix   {t_mixed:>9.2} ns/device");
    println!(
        "heterogeneity cost vs level-1 baseline: +{:.2} ns/device ({:.1}%)",
        t_mixed - t_level1,
        (t_mixed - t_level1) / t_level1 * 100.0
    );
}

/// `n` MOSFET elements with per-index options (the level-mixture builder).
fn mos_elements_vec(mix: &dyn Fn(usize) -> Mos0Options, n: usize) -> Vec<Element> {
    (0..n)
        .map(|k| {
            let name = Arc::from(format!("M{k}").as_str());
            let gate = Some(var("g", 4 * k));
            let drain = Some(var("d", 4 * k + 1));
            let source = Some(var("s", 4 * k + 2));
            let bulk = Some(var("b", 4 * k + 3));
            Element::Mos0(Mos0Bundle::new(
                name,
                gate,
                drain,
                source,
                bulk,
                Some(mix(k)),
            ))
        })
        .collect()
}

/// Reactive Free AC Stamping Cost
///
/// **Given** 1000-device MOS and JFET families, once with no reactive
/// parameters stated (defaults) and once with capacitance parameters
/// stated, AC-linearized at a biased operating point
/// **When** `ac_reactive_triplets` runs per frequency point
/// **Then** the reactive-free medians quantify the dead per-frequency
/// stamping a reactive-free slice would skip, and the pushed-entry counts
/// expose the explicit zero entries the AC path emits
///
/// **Characterization**
/// - Measurement only; asserts nothing. Numbers are recorded manually in
///   the plan note.
///
/// Tags: [manual,benchmark]
#[test]
#[ignore = "manual benchmark: cargo test --lib leveling_timing -- --ignored --nocapture"]
fn reactive_free_ac_stamping_cost() {
    let n = DEVICES;
    let freq = 1e6;

    let mos_free = Mos0Options::default();
    let mos_caps = Mos0Options {
        tox: Some(34e-9),
        cgso: Some(9.027e-11),
        cgdo: Some(2.995e-11),
        cbd: Some(37.9e-12),
        ..Mos0Options::default()
    };
    let jfet_caps = JfetOptions {
        cgs: 3e-12,
        cgd: 2e-12,
        ..JfetOptions::default()
    };
    let mut store_mos_free = Elements::from_elements(&mos_elements(&mos_free, n));
    let mut store_mos_caps = Elements::from_elements(&mos_elements(&mos_caps, n));
    let mut store_jfet_free = Elements::from_elements(&jfet_elements(&JfetOptions::default(), n));
    let mut store_jfet_caps = Elements::from_elements(&jfet_elements(&jfet_caps, n));

    // Linearize at a biased operating point (MOS: gate 2.5 / drain 3.0;
    // JFET: drain 3.0 / gate -1.0).
    let mos_op: Vec<Numeric> = (0..4 * n)
        .map(|i| match i % 4 {
            0 => 2.5,
            1 => 3.0,
            _ => 0.0,
        })
        .collect();
    let jfet_op: Vec<Numeric> = (0..3 * n)
        .map(|i| {
            if i % 3 == 0 {
                3.0
            } else if i % 3 == 1 {
                -1.0
            } else {
                0.0
            }
        })
        .collect();
    store_mos_free.extract_ac_modes(&mos_op, &[], 300.0);
    store_mos_caps.extract_ac_modes(&mos_op, &[], 300.0);
    store_jfet_free.extract_ac_modes(&jfet_op, &[], 300.0);
    store_jfet_caps.extract_ac_modes(&jfet_op, &[], 300.0);

    let mut out = Vec::new();
    let mut dispatch = |variant: usize| match variant {
        0 => store_mos_free.mosfets.ac_reactive_triplets(freq, &mut out),
        1 => store_mos_caps.mosfets.ac_reactive_triplets(freq, &mut out),
        2 => store_jfet_free.jfets.ac_reactive_triplets(freq, &mut out),
        _ => store_jfet_caps.jfets.ac_reactive_triplets(freq, &mut out),
    };
    let times = interleaved_ns_per_device(4, &mut dispatch);

    let mut entries = |store: &Elements, mos: bool| {
        out.clear();
        if mos {
            store.mosfets.ac_reactive_triplets(freq, &mut out);
        } else {
            store.jfets.ac_reactive_triplets(freq, &mut out);
        }
        out.len()
    };

    println!(
        "=== Reactive-free AC stamping, per-device per-frequency (median of {ROUNDS} interleaved rounds)"
    );
    println!(
        "MOS reactive-free   {:>9.2} ns/device   entries {}",
        times[0],
        entries(&store_mos_free, true)
    );
    println!(
        "MOS caps stated     {:>9.2} ns/device   entries {}",
        times[1],
        entries(&store_mos_caps, true)
    );
    println!(
        "JFET reactive-free  {:>9.2} ns/device   entries {}",
        times[2],
        entries(&store_jfet_free, false)
    );
    println!(
        "JFET caps stated    {:>9.2} ns/device   entries {}",
        times[3],
        entries(&store_jfet_caps, false)
    );
}

/// MOS Reactive Free Transient Evaluation Cost
///
/// **Given** 1000-device MOSFET families, reactive-free vs
/// capacitance-parameterized, under transient companion coefficients
/// **When** the per-Newton-iteration `nonlinear_stamps` evaluation runs
/// **Then** the delta between the two quantifies the per-iteration
/// capacitance evaluation cost, and the reactive-free DC run shows what
/// the DC path already skips
///
/// **Characterization**
/// - Measurement only; asserts nothing. Numbers are recorded manually in
///   the plan note.
///
/// Tags: [manual,benchmark]
#[test]
#[ignore = "manual benchmark: cargo test --lib leveling_timing -- --ignored --nocapture"]
fn mos_reactive_free_tran_eval_cost() {
    let n = DEVICES;
    let mos_free = Mos0Options::default();
    let mos_caps = Mos0Options {
        tox: Some(34e-9),
        cgso: Some(9.027e-11),
        cgdo: Some(2.995e-11),
        cbd: Some(37.9e-12),
        ..Mos0Options::default()
    };
    let x: Vec<Numeric> = (0..4 * n)
        .map(|i| match i % 4 {
            0 => 2.5,
            1 => 3.0,
            _ => 0.0,
        })
        .collect();
    let previous = vec![0.0; x.len()];
    let tran_coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-9);
    let dc_coeffs = CompanionCoeffs::dc();
    let mut triplets = Vec::new();
    let mut pairs = Vec::new();

    let store_free = Elements::from_elements(&mos_elements(&mos_free, n));
    let store_caps = Elements::from_elements(&mos_elements(&mos_caps, n));

    let mut dispatch = |variant: usize| match variant {
        0 => store_free.mosfets.nonlinear_stamps(
            &x,
            VT,
            &tran_coeffs,
            &previous,
            &mut triplets,
            &mut pairs,
        ),
        1 => store_caps.mosfets.nonlinear_stamps(
            &x,
            VT,
            &tran_coeffs,
            &previous,
            &mut triplets,
            &mut pairs,
        ),
        _ => store_free.mosfets.nonlinear_stamps(
            &x,
            VT,
            &dc_coeffs,
            &previous,
            &mut triplets,
            &mut pairs,
        ),
    };
    let times = interleaved_ns_per_device(3, &mut dispatch);
    let t_free_tran = times[0];
    let t_caps_tran = times[1];
    let t_free_dc = times[2];

    println!(
        "=== MOS transient evaluation, per-device Newton iteration (median of {ROUNDS} interleaved rounds)"
    );
    println!("reactive-free, tran coeffs {t_free_tran:>9.2} ns/device");
    println!("caps stated,   tran coeffs {t_caps_tran:>9.2} ns/device");
    println!("reactive-free, dc coeffs   {t_free_dc:>9.2} ns/device");
    println!(
        "capacitance evaluation+stamping with caps stated: +{:.2} ns/device over reactive-free tran",
        t_caps_tran - t_free_tran
    );
}
