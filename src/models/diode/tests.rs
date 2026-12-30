use super::*;
use crate::frontends::spice::ModelType;
use crate::spot::TEMP_NOMINAL;

/// [DiodeBundle] Create a new diode bundle and verify its properties mutation coverage
///
/// **Given** a diode bundle with name "DiodeBundle1", two nodes, and default options
/// **When** the diode bundle is created
/// **Then** the name and options are correct
///
/// **Mutation coverage**
/// - `src/models/diode/mod.rs` — `DiodeBundle::new`
///   (kills literal substitutions; tests constructor return paths)
///
/// **Characterization**
/// - Constructor: name and default options.
///
/// Tags: [contract,models]
#[test]
fn test_new_diode_bundle() {
    // Given: a diode bundle with name "DiodeBundle1", two nodes, and default options
    let diode_bundle = DiodeBundle::new(
        Arc::from("DiodeBundle1"),
        Some(Variable::new(Arc::from("Node0"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("Node1"), Unit::Volt, 1)),
        Some(DiodeOptions::default()),
        None, // model_name
    );

    // Then: the name and options are correct
    assert_eq!(*diode_bundle.name(), *"DiodeBundle1");
    assert_eq!(diode_bundle.value, DiodeOptions::default());
}

/// [DiodeBundle] Verify the name property of a diode bundle mutation coverage
///
/// **Given** a diode bundle with name "DiodeBundle2" and default options
/// **When** the diode bundle is created
/// **Then** the name is correctly set to "DiodeBundle2"
///
/// **Mutation coverage**
/// - `src/models/diode/mod.rs` — `DiodeBundle::new`
///   (kills literal substitutions; tests constructor return paths)
///
/// **Characterization**
/// - Only the name is asserted - a strict subset of test_new_diode_bundle.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_name() {
    // Given: a diode bundle with name "DiodeBundle2" and default options
    let diode_bundle = DiodeBundle::new(
        Arc::from("DiodeBundle2"),
        Some(Variable::new(Arc::from("Node0"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("Node1"), Unit::Volt, 1)),
        Some(DiodeOptions::default()),
        None, // model_name
    );

    // Then: the name is correctly set to "DiodeBundle2"
    assert_eq!(*diode_bundle.name(), *"DiodeBundle2");
}

/// [DiodeBundle] Model parameters resolve with breakdown values
///
/// **Given** a DZENER model card with BV=5.6, IBV=1e-3, IS=1e-9, N=1.5
/// **When** `resolve_model()` is called
/// **Then** IS is the model value temperature-scaled, and N, BV and IBV come from the model
///
/// **Characterization**
/// - Model BV/IBV/N applied; the IS expectation reuses the production temperature helper.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_model_resolution_with_breakdown() {
    let mut diode = DiodeBundle::new(
        Arc::from("D1"),
        Some(Variable::new(Arc::from("A"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("K"), Unit::Volt, 1)),
        None,
        Some(Arc::from("DZENER")),
    );

    let mut models = HashMap::new();
    let mut params = HashMap::new();
    params.insert("bv".to_string(), 5.6);
    params.insert("ibv".to_string(), 1e-3);
    params.insert("is".to_string(), 1e-9);
    params.insert("n".to_string(), 1.5);
    models.insert(
        "DZENER".to_string(),
        ModelParams {
            model_type: ModelType::Diode,
            params,
        },
    );

    diode.resolve_model(&models);

    // IS comes from the model, scaled from TNOM (27 C) to the analysis
    // temperature; N is the model's emission coefficient (it enters the
    // temperature factor too).
    assert_eq!(
        diode.value.is,
        1e-9 * is_temperature_factor(TEMP, 1.5, 1.11, 3.0, TEMP_NOMINAL)
    );
    assert_eq!(diode.value.n, 1.5);
    assert_eq!(diode.value.bv, Some(5.6));
    assert_eq!(diode.value.ibv, Some(1e-3));
}

/// [DiodeBundle] IS temperature scaling matches the ngspice reference
///
/// **Given** the default diode parameters (N=1, EG=1.11, XTI=3)
/// **When** the IS temperature factor is evaluated
/// **Then** it is exactly 1 at the nominal temperature (the 27 C default)
///         and equals the ngspice value (~2.991) when TNOM is 20 C
///
/// **Characterization**
/// - External ngspice reference: identity at nominal T and ~2.9908 at TNOM=20 C.
///
/// Tags: [contract,models,numerical]
#[test]
fn temperature_factor_matches_ngspice_reference() {
    // No scaling when the analysis temperature is the nominal temperature.
    assert_eq!(
        is_temperature_factor(TEMP, 1.0, 1.11, 3.0, TEMP_NOMINAL),
        1.0
    );

    // TNOM below the analysis temperature: IS grows (~3x here).
    let factor = is_temperature_factor(TEMP, 1.0, 1.11, 3.0, 293.15);
    assert!(
        (factor - 2.990_822_4).abs() < 1e-5,
        "factor = {factor}, expected ~2.9908224"
    );
    // A larger emission coefficient weakens the exponential scaling.
    assert!(is_temperature_factor(TEMP, 2.0, 1.11, 3.0, 293.15) < factor);
}

/// [DiodeBundle] VJ/CJO temperature scaling matches the ngspice reference
///
/// **Given** the default junction parameters (VJ=0.8, CJO=1pF, M=0.5)
/// **When** the junction scaling is evaluated
/// **Then** it is the identity at the nominal temperature and equals the
///         values from ngspice's `diotemp.c` equations when TNOM is 20 C
///
/// **Characterization**
/// - External ngspice reference values for VJ/CJO scaling, plus identity at nominal T.
///
/// Tags: [contract,models,numerical]
#[test]
fn junction_temperature_scaling_matches_ngspice_reference() {
    // Identity at the nominal temperature (the 27 C default).
    let (vj, cjo) = junction_temperature_scaling(TEMP, 0.8, 1e-12, 0.5, TEMP_NOMINAL);
    assert!((vj - 0.8).abs() < 1e-12, "vj = {vj}");
    assert!((cjo - 1e-12).abs() < 1e-24, "cjo = {cjo}");

    // TNOM 20 C: the junction potential shrinks, the capacitance grows.
    let (vj, cjo) = junction_temperature_scaling(TEMP, 0.8, 1e-12, 0.5, 293.15);
    assert!((vj - 0.788_744_36).abs() < 1e-6, "vj = {vj}");
    assert!((cjo - 1.008_608_6e-12).abs() < 1e-17, "cjo = {cjo}");
}

/// [DiodeBundle] Model parameters resolve with recombination values
///
/// **Given** a DREC model card with ISR=1e-8 and NR=2
/// **When** `resolve_model()` is called
/// **Then** the bundle carries isr=1e-8 and nr=2
///
/// **Characterization**
/// - ISR/NR from the model card land in the bundle.
///
/// Tags: [contract,models]
#[test]
fn test_model_resolution_with_recombination() {
    let mut diode = DiodeBundle::new(
        Arc::from("D1"),
        Some(Variable::new(Arc::from("A"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("K"), Unit::Volt, 1)),
        None,
        Some(Arc::from("DREC")),
    );

    let mut models = HashMap::new();
    let mut params = HashMap::new();
    params.insert("isr".to_string(), 1e-8);
    params.insert("nr".to_string(), 2.0);
    params.insert("is".to_string(), 1e-14);
    params.insert("n".to_string(), 1.0);
    models.insert(
        "DREC".to_string(),
        ModelParams {
            model_type: ModelType::Diode,
            params,
        },
    );

    diode.resolve_model(&models);

    assert_eq!(diode.value.isr, Some(1e-8));
    assert_eq!(diode.value.nr, 2.0);
}

/// Junction capacitance matches the depletion formula in both regions
///
/// **Given** CJO=2p, VJ=0.7, M=0.5, TT=0 and Vd = -0.7 V, then 0.5 V, then
/// exactly FC*VJ = 0.35 V
/// **When** `total_capacitance` is evaluated
/// **Then** it matches CJO/(1-Vd/VJ)^M below FC*VJ and the linearized form at
/// or above it
///
/// **Mutation coverage**
/// - `src/models/diode/reactive.rs` - `junction_capacitance`
///   (kills the arithmetic replacements in both branches and `<` -> `>`/`==`/
///   `<=` on the region check)
///
/// **Characterization**
/// - Depletion formula below FC*VJ and linearized form at/above it, including the exact boundary.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_junction_capacitance_regions() {
    let options = DiodeOptions {
        cjo: 2e-12,
        vj: 0.7,
        m: 0.5,
        tt: 0.0,
        ..Default::default()
    };
    let vt = 0.02585;

    let reverse: f64 = -0.7;
    let expected = 2e-12 / (1.0 - reverse / 0.7).sqrt();
    let got = total_capacitance(reverse, &options, vt);
    assert!(
        (got - expected).abs() < expected * 1e-12,
        "{got} vs {expected}"
    );

    let forward = 0.5;
    let fc: f64 = 0.5;
    let fc_factor = 1.0 - fc;
    let cjo_fc = 2e-12 / fc_factor.powf(1.0 + 0.5);
    let v_ratio = forward / 0.7;
    let expected = cjo_fc * 0.5f64.mul_add(-v_ratio, fc_factor * (1.0 + 0.5));
    let got = total_capacitance(forward, &options, vt);
    assert!(
        (got - expected).abs() < expected * 1e-12,
        "{got} vs {expected}"
    );

    // v_ratio == FC exactly: the linearized region applies (strict <).
    let at_fc = 0.35;
    let v_ratio = at_fc / 0.7;
    let expected = cjo_fc * 0.5f64.mul_add(-v_ratio, fc_factor * (1.0 + 0.5));
    let got = total_capacitance(at_fc, &options, vt);
    assert!(
        (got - expected).abs() < expected * 1e-12,
        "{got} vs {expected}"
    );
}

/// Diffusion capacitance matches TT * dI/dV
///
/// **Given** CJO=0, IS=1e-14, N=2, TT=1e-8, VT=0.05 and Vd = 0.02 V, then 0 V
/// **When** `total_capacitance` is evaluated
/// **Then** it is TT * IS*exp(Vd/(N*VT))/(N*VT), and zero at and below 0 V
///
/// **Mutation coverage**
/// - `src/models/diode/reactive.rs` - `diffusion_capacitance`
///   (kills the arithmetic replacements and `>` -> `==`/`<`/`>=` on the
///   forward-bias check)
///
/// **Characterization**
/// - Diffusion capacitance equals TT*dI/dV and is zero at/below 0 V.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_diffusion_capacitance() {
    let options = DiodeOptions {
        cjo: 0.0,
        is: 1e-14,
        n: 2.0,
        tt: 1e-8,
        ..Default::default()
    };
    let vt = 0.05;

    let v: f64 = 0.02;
    let expected = 1e-8 * (1e-14 * (v / (2.0 * vt)).exp()) / (2.0 * vt);
    let got = total_capacitance(v, &options, vt);
    assert!(
        (got - expected).abs() < expected * 1e-12,
        "{got} vs {expected}"
    );

    assert_eq!(total_capacitance(0.0, &options, vt), 0.0);
    assert_eq!(total_capacitance(-0.2, &options, vt), 0.0);
}

/// AC mode toggling and susceptance stamping
///
/// **Given** a diode with AC parameters g=0.5 S, c=2 nF
/// **When** AC mode is set, the susceptance stamp is requested at 1 kHz, and
/// AC mode is cleared
/// **Then** is_in_ac_mode tracks the mode, the susceptance stamp carries
/// j*2*pi*f*c on the diagonal, and clearing turns the mode off
///
/// **Characterization**
/// - AC-mode toggle plus the exact jwC susceptance entry.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_ac_mode_stamps() {
    use num::Complex;

    let mut diode = DiodeBundle::new(
        Arc::from("D1"),
        Some(Variable::new(Arc::from("A"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("K"), Unit::Volt, 1)),
        Some(DiodeOptions::default()),
        None,
    );
    assert!(!diode.is_in_ac_mode());

    diode.set_ac_mode(0.5, 2e-9);
    assert!(diode.is_in_ac_mode());

    let susceptance = 2.0 * std::f64::consts::PI * 1e3 * 2e-9;
    let b = diode.ac_susceptance_triples(1e3);
    assert_eq!(b.as_slice()[0], (0, 0, Complex::new(0.0, susceptance)));

    diode.clear_ac_mode();
    assert!(!diode.is_in_ac_mode());
}

/// Terminal indices and AC parameters are exact
///
/// **Given** a diode with anode index 3, cathode index 5 and one with a
/// grounded anode
/// **When** `a_idx`, `c_idx` and `ac_params` are evaluated
/// **Then** the indices are exact and `ac_params` matches the hand-computed
/// conductance and capacitance
///
/// **Mutation coverage**
/// - `src/models/diode/mod.rs` - `DiodeBundle::a_idx`, `DiodeBundle::c_idx`,
///   `DiodeBundle::ac_params`
///   (kills the `Some(0)`/`Some(1)` FnValue replacements and the arithmetic in
///   vt, the junction current and its conductance)
///
/// **Characterization**
/// - Terminal indices exact; ac_params checked against hand-computed g and c.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_indices_and_ac_params_exact() {
    let options = DiodeOptions {
        is: 1e-14,
        n: 1.0,
        cjo: 2e-12,
        vj: 0.7,
        m: 0.5,
        tt: 0.0,
        ..Default::default()
    };
    let diode = DiodeBundle::new(
        Arc::from("D1"),
        Some(Variable::new(Arc::from("A"), Unit::Volt, 3)),
        Some(Variable::new(Arc::from("K"), Unit::Volt, 5)),
        Some(options.clone()),
        None,
    );
    assert_eq!(diode.a_idx(), Some(3));
    assert_eq!(diode.c_idx(), Some(5));

    let grounded = DiodeBundle::new(
        Arc::from("D2"),
        None,
        Some(Variable::new(Arc::from("K"), Unit::Volt, 1)),
        Some(options.clone()),
        None,
    );
    assert_eq!(grounded.a_idx(), None);

    let temp = 300.0;
    let vt = KB * temp / ELE_CHRG;
    let v: f64 = 0.3;
    let i_d = options.is * (v / (options.n * vt)).exp_m1();
    let expected_g = i_d / vt;
    let expected_c = options.cjo / (1.0 - v / options.vj).powf(options.m);
    let (g, c) = diode.ac_params(v, temp);
    assert!(
        (g - expected_g).abs() < expected_g * 1e-12,
        "g: {g} vs {expected_g}"
    );
    assert!(
        (c - expected_c).abs() < expected_c * 1e-12,
        "c: {c} vs {expected_c}"
    );
}

/// Is-temperature factor is exact
///
/// **Given** N=2, EG=1.11, XTI=3 at T = Tnom = 300 K, then at 293.15 K
/// **When** `is_temperature_factor` is evaluated
/// **Then** it is exactly 1 at nominal temperature and matches the formula
/// below it
///
/// **Mutation coverage**
/// - `src/models/diode/mod.rs` - `is_temperature_factor`
///   (kills `xti / n` -> `xti * n`)
///
/// **Characterization**
/// - Identity at T=Tnom and the full temperature formula below it.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_is_temperature_factor() {
    assert!((is_temperature_factor(300.0, 2.0, 1.11, 3.0, 300.0) - 1.0).abs() < 1e-12);

    let temp = 293.15;
    let tnom = 300.0;
    let t_ratio = temp / tnom;
    let vt = KB * temp / ELE_CHRG;
    let expected = f64::mul_add(3.0 / 2.0, t_ratio.ln(), (t_ratio - 1.0) * 1.11 / (2.0 * vt)).exp();
    let got = is_temperature_factor(temp, 2.0, 1.11, 3.0, tnom);
    assert!(
        (got - expected).abs() < expected * 1e-12,
        "{got} vs {expected}"
    );
}

/// [SerdeDiode] processing creates a diode with both terminals
///
/// **Given** a SerdeDiode naming anode "a" and cathode "k"
/// **When** it is processed into an element
/// **Then** the diode has those node indices and two variables were created
///
/// **Characterization**
/// - Coverage test: the serde conversion had no test at all. It catches a
///   dropped terminal or name, with an exact index oracle.
///
/// **Characterization**
/// - Coverage test for the serde conversion; exact name/index oracle.
///
/// Tags: [contract,serde,boundary]
/// Default diode options are reactive-free (no unstated Cj/TT caps).
#[test]
fn default_diode_is_reactive_free() {
    let opts = DiodeOptions::default();
    assert_eq!(opts.cjo, 0.0);
    assert_eq!(opts.tt, 0.0);
    let vt = 25.85e-3;
    let c = super::reactive::total_capacitance(0.6, &opts, vt);
    assert_eq!(c, 0.0);
}

/// Model-name lookup is case-insensitive (ngspice compat).
#[test]
fn model_name_lookup_is_case_insensitive() {
    use crate::frontends::spice::{ModelParams, ModelType};
    use std::collections::HashMap;

    let mut options = DiodeOptions::default();
    let mut registry = HashMap::new();
    registry.insert(
        "dm".to_string(),
        ModelParams {
            model_type: ModelType::Diode,
            params: HashMap::from([("is".to_string(), 1e-8)]),
        },
    );
    super::diode_resolve_model(Some("DM"), &registry, &mut options);
    assert_eq!(options.is, 1e-8);
}

/// Diode model-card RS/IKF are resolved from parsed model params.
#[test]
fn diode_model_card_resolves_rs_and_ikf() {
    use crate::frontends::spice::{ModelParams, ModelType};
    use std::collections::HashMap;

    let mut options = DiodeOptions::default();
    let mut registry = HashMap::new();
    registry.insert(
        "DMOD".to_string(),
        ModelParams {
            model_type: ModelType::Diode,
            params: HashMap::from([("rs".to_string(), 10.0), ("ikf".to_string(), 1e-3)]),
        },
    );
    super::diode_resolve_model(Some("DMOD"), &registry, &mut options);
    assert_eq!(options.rs, Some(10.0));
    assert_eq!(options.ikf, Some(1e-3));
}

#[test]
fn test_serde_diode_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    let serde_diode = crate::models::diode::serde::SerdeDiode {
        name: "D1".to_string(),
        anode: "a".to_string(),
        cathode: "k".to_string(),
    };
    let mut variables = Vec::new();
    let mut var_map = std::collections::HashMap::new();
    let element = serde_diode.process(&mut variables, &mut var_map);
    match element {
        Element::Diode(diode) => {
            assert_eq!(&*diode.name(), "D1");
            assert_eq!(diode.a_idx(), Some(0));
            assert_eq!(diode.c_idx(), Some(1));
        }
        other => panic!("expected diode, got {other:?}"),
    }
    assert_eq!(variables.len(), 2);
}
