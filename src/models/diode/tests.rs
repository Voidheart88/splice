use super::*;
use crate::frontends::spice::ModelType;
use crate::sim::integration::CompanionCoeffs;
use crate::sim::options::IntegrationMethodEnum;
use crate::spot::TEMP_NOMINAL;

/// [DiodeBundle] Create a new diode bundle and verify its properties mutation coverage
///
/// **Given** a diode bundle with name "DiodeBundle1", two nodes, and default options
/// **When** the diode bundle is created
/// **Then** the name, triples count, pairs count, and options are correct
///
/// **Mutation coverage**
/// - `src/models/diode/mod.rs` — `DiodeBundle::new`
///   (kills literal substitutions; tests constructor return paths)
///
/// **Characterization**
/// - Constructor: name, 4 triples, 2 pairs and default options.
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

    // Then: the name, triples count, pairs count, and options are correct
    assert_eq!(*diode_bundle.name(), *"DiodeBundle1");
    assert_eq!(diode_bundle.triples(&[0.0, 0.0]).len(), 4);
    assert_eq!(diode_bundle.pairs(&[0.0, 0.0]).len(), 2);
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

/// [DiodeBundle] Verify the triples count for a diode bundle mutation coverage
///
/// **Given** a diode bundle with two nodes and default options
/// **When** the triples matrix is generated
/// **Then** it contains 4 entries (full 2x2 matrix)
///
/// **Mutation coverage**
/// - `src/models/diode/mod.rs` — `DiodeBundle::triples`
///   (kills literal substitutions; tests triples generation)
///
/// **Characterization**
/// - Counts the 2x2 triples (4) only; a wrong but 4-entry stamp passes.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_triples() {
    // Given: a diode bundle with two nodes and default options
    let diode_bundle = DiodeBundle::new(
        Arc::from("DiodeBundle3"),
        Some(Variable::new(Arc::from("Node0"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("Node1"), Unit::Volt, 1)),
        Some(DiodeOptions::default()),
        None, // model_name
    );

    // Then: it contains 4 entries (full 2x2 matrix)
    assert_eq!(diode_bundle.triples(&[0.0, 0.0]).len(), 4);
}

/// [DiodeBundle] Verify the pairs count for a diode with both nodes connected
///
/// **Given** a diode bundle with both nodes connected and voltage [0.7, 0.0]
/// **When** the pairs (RHS contributions) are generated
/// **Then** it contains 2 entries
///
/// **Characterization**
/// - Counts the RHS pairs (2) only; values are not checked.
///
/// Tags: [contract,models]
#[test]
fn test_pairs() {
    // Given: a diode bundle with both nodes connected and voltage [0.7, 0.0]
    let diode_bundle = DiodeBundle::new(
        Arc::from("DiodeBundle4"),
        Some(Variable::new(Arc::from("Node0"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("Node1"), Unit::Volt, 1)),
        Some(DiodeOptions::default()),
        None, // model_name
    );

    // When: the pairs (RHS contributions) are generated
    // Then: it contains 2 entries
    assert_eq!(diode_bundle.pairs(&[0.7, 0.0]).len(), 2);
}

/// [DiodeBundle] Verify pairs count when node1 is None
///
/// **Given** a diode bundle with only node0 connected
/// **When** the pairs (RHS contributions) are generated
/// **Then** it contains 1 entry (only for connected node)
///
/// **Characterization**
/// - Cathode grounded: exactly one pair for the connected node.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_pairs2() {
    // Given: a diode bundle with only node0 connected
    let diode_bundle = DiodeBundle::new(
        Arc::from("DiodeBundle4"),
        Some(Variable::new(Arc::from("Node0"), Unit::Volt, 0)),
        None,
        Some(DiodeOptions::default()),
        None, // model_name
    );

    // When: the pairs (RHS contributions) are generated
    // Then: it contains 1 entry (only for connected node)
    assert_eq!(diode_bundle.pairs(&[0.7, 0.0]).len(), 1);
}

/// [DiodeBundle] Verify pairs count when node0 is None
///
/// **Given** a diode bundle with only node1 connected
/// **When** the pairs (RHS contributions) are generated
/// **Then** it contains 1 entry (only for connected node)
///
/// **Characterization**
/// - Anode grounded: exactly one pair for the connected node.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_pairs3() {
    // Given: a diode bundle with only node1 connected
    let diode_bundle = DiodeBundle::new(
        Arc::from("DiodeBundle4"),
        None,
        Some(Variable::new(Arc::from("Node0"), Unit::Volt, 0)),
        Some(DiodeOptions::default()),
        None, // model_name
    );

    // When: the pairs (RHS contributions) are generated
    // Then: it contains 1 entry (only for connected node)
    assert_eq!(diode_bundle.pairs(&[0.7, 0.0]).len(), 1);
}

/// [DiodeBundle] Reverse breakdown produces the breakdown current
///
/// **Given** a diode with BV=5 V, IBV=1 mA at Vd=-6 V (past breakdown)
/// **When** `pairs()` is evaluated
/// **Then** the companion current magnitude exceeds 0.1 mA and the two terminal stamps are antisymmetric
///
/// **Characterization**
/// - Past BV: breakdown current magnitude > 0.1 mA and terminal stamps antisymmetric.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_breakdown_current() {
    let options = DiodeOptions {
        is: 1e-14,
        n: 1.0,
        rs: None,
        bv: Some(5.0),
        ibv: Some(1e-3),
        cjo: 1e-12,
        vj: 0.8,
        m: 0.5,
        tt: 1e-7,
        eg: 1.11,
        xti: 3.0,
        tnom: TEMP_NOMINAL,
        ikf: None,
        isr: None,
        nr: 2.0,
        kf: None,
        af: None,
    };
    let diode = DiodeBundle::new(
        Arc::from("D1"),
        Some(Variable::new(Arc::from("A"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("K"), Unit::Volt, 1)),
        Some(options),
        None,
    );

    let pairs = diode.pairs(&[-6.0, 0.0]);
    // Companion stamp is -I_eq; the magnitude is the invariant
    assert!(pairs[0].1.abs() > 1e-4);
    assert_eq!(pairs[0].1, -pairs[1].1);
}

/// [DiodeBundle] Breakdown current stays bounded below BV
///
/// **Given** a diode with BV=5 V, IBV=1 mA at Vd=-3 V (below breakdown)
/// **When** `pairs()` is evaluated
/// **Then** the exponential breakdown model conducts but stays well under 10 mA
///
/// **Characterization**
/// - Below BV: breakdown conduction stays under 10 mA (bounded, not zero).
///
/// Tags: [contract,models,numerical]
#[test]
fn test_no_breakdown_below_threshold() {
    let options = DiodeOptions {
        is: 1e-14,
        n: 1.0,
        rs: None,
        bv: Some(5.0),
        ibv: Some(1e-3),
        cjo: 1e-12,
        vj: 0.8,
        m: 0.5,
        tt: 1e-7,
        eg: 1.11,
        xti: 3.0,
        tnom: TEMP_NOMINAL,
        ikf: None,
        isr: None,
        nr: 2.0,
        kf: None,
        af: None,
    };
    let diode = DiodeBundle::new(
        Arc::from("D1"),
        Some(Variable::new(Arc::from("A"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("K"), Unit::Volt, 1)),
        Some(options),
        None,
    );

    let pairs = diode.pairs(&[-3.0, 0.0]);
    // Exponential breakdown model conducts even below nominal BV
    // At V=-3V, BV=5V: I ≈ -IBV * exp((V+BV)/BV) = -1e-3 * exp(0.4) ≈ -1.5e-3 A
    assert!(pairs[0].1.abs() < 1e-2);
}

/// [DiodeBundle] Breakdown conductance is significant past BV
///
/// **Given** a diode with BV=5 V, IBV=1 mA at Vd=-7 V
/// **When** `triples()` is evaluated
/// **Then** the junction conductance magnitude exceeds 1 uS (the breakdown derivative)
///
/// **Characterization**
/// - Past BV: junction conductance magnitude above 1 uS.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_breakdown_conductance() {
    let options = DiodeOptions {
        is: 1e-14,
        n: 1.0,
        rs: None,
        bv: Some(5.0),
        ibv: Some(1e-3),
        cjo: 1e-12,
        vj: 0.8,
        m: 0.5,
        tt: 1e-7,
        eg: 1.11,
        xti: 3.0,
        tnom: TEMP_NOMINAL,
        ikf: None,
        isr: None,
        nr: 2.0,
        kf: None,
        af: None,
    };
    let diode = DiodeBundle::new(
        Arc::from("D1"),
        Some(Variable::new(Arc::from("A"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("K"), Unit::Volt, 1)),
        Some(options),
        None,
    );

    let triples = diode.triples(&[-7.0, 0.0]);
    let conductance = triples[0].2;
    // Breakdown conductance at V=-7V, BV=5V, IBV=1e-3:
    // g_bd = -(IBV/BV) * exp((V+BV)/BV) ≈ -1.3e-4 S (negative derivative)
    // Check magnitude is significant
    assert!(conductance.abs() > 1e-6);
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

/// [DiodeBundle] Recombination current conducts at low forward bias
///
/// **Given** a diode with ISR=1 nA, NR=2 at Vd=0.5 V
/// **When** `pairs()` is evaluated
/// **Then** the companion current exceeds 1 uA
///
/// **Characterization**
/// - Recombination current at 0.5 V exceeds 1 uA.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_recombination_current() {
    let options = DiodeOptions {
        is: 1e-14,
        n: 1.0,
        rs: None,
        bv: None,
        ibv: None,
        cjo: 1e-12,
        vj: 0.8,
        m: 0.5,
        tt: 1e-7,
        eg: 1.11,
        xti: 3.0,
        tnom: TEMP_NOMINAL,
        ikf: None,
        isr: Some(1e-9), // Recombination current
        nr: 2.0,         // Recombination emission coefficient
        kf: None,
        af: None,
    };
    let diode = DiodeBundle::new(
        Arc::from("D1"),
        Some(Variable::new(Arc::from("A"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("K"), Unit::Volt, 1)),
        Some(options),
        None,
    );

    // At V=0.5V, recombination current should be significant
    // I_rec = ISR * (exp(V/(NR*VT)) - 1) = 1e-9 * (exp(0.5/(2*0.026)) - 1)
    // ≈ 1e-9 * (exp(9.6) - 1) ≈ 1e-9 * 1.5e4 ≈ 15 µA
    let pairs = diode.pairs(&[0.5, 0.0]);
    assert!(pairs[0].1.abs() > 1e-6); // Should conduct > 1 µA
}

/// [DiodeBundle] Recombination conductance is significant
///
/// **Given** a diode with ISR=1 nA, NR=2 at Vd=0.5 V
/// **When** `triples()` is evaluated
/// **Then** the junction conductance exceeds 1 uS
///
/// **Characterization**
/// - Recombination conductance at 0.5 V exceeds 1 uS.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_recombination_conductance() {
    let options = DiodeOptions {
        is: 1e-14,
        n: 1.0,
        rs: None,
        bv: None,
        ibv: None,
        cjo: 1e-12,
        vj: 0.8,
        m: 0.5,
        tt: 1e-7,
        eg: 1.11,
        xti: 3.0,
        tnom: TEMP_NOMINAL,
        ikf: None,
        isr: Some(1e-9),
        nr: 2.0,
        kf: None,
        af: None,
    };
    let diode = DiodeBundle::new(
        Arc::from("D1"),
        Some(Variable::new(Arc::from("A"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("K"), Unit::Volt, 1)),
        Some(options),
        None,
    );

    // Recombination conductance at V=0.5V
    // g_rec = ISR/(NR*VT) * exp(V/(NR*VT))
    let triples = diode.triples(&[0.5, 0.0]);
    let conductance = triples[0].2;
    // Should have significant conductance due to recombination
    assert!(conductance > 1e-6);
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

/// [DiodeBundle] The junction capacitance stamps only outside the DC point
///
/// **Given** a diode with CJO and backward-Euler coefficients (dt = 1 us)
/// **When** `nonlinear_stamps` is evaluated in TRAN and in DC
/// **Then** TRAN adds the C/dt companion (4 triples, 2 history pairs) and
/// DC adds none
///
/// **Characterization**
/// - TRAN adds exactly 4 triples and 2 history pairs over DC; expected
/// - entries reuse production coefficient helpers.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_capacitance_companion_only_in_transient() {
    // Given: a two-node diode with a known CJO
    let cjo = 2e-12;
    let diode = DiodeBundle::new(
        Arc::from("D1"),
        Some(Variable::new(Arc::from("a"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("c"), Unit::Volt, 1)),
        Some(DiodeOptions {
            cjo,
            ..DiodeOptions::default()
        }),
        None,
    );
    let x = [0.2, 0.0];
    let previous = [0.1, 0.0];
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-6);

    // When: the stamps are built in TRAN and in DC
    let (tran_triples, tran_pairs) = diode.nonlinear_stamps(&x, UT, &coeffs, &previous);
    let (dc_triples, dc_pairs) = diode.nonlinear_stamps(&x, UT, &CompanionCoeffs::dc(), &previous);

    // Then: TRAN adds the C/dt companion, DC adds nothing
    assert_eq!(tran_triples.len(), dc_triples.len() + 4, "C/dt triples");
    assert_eq!(tran_pairs.len(), dc_pairs.len() + 2, "history pairs");

    let capacitance = total_capacitance(x[0] - x[1], diode.options(), UT);
    let g = coeffs.capacitor_conductance(capacitance);
    let i_hist = coeffs.capacitor_history_current(capacitance, &[previous[0] - previous[1]], 0.0);
    let entries = tran_triples.as_slice();
    assert!(
        entries.contains(&(0, 0, g)) && entries.contains(&(1, 1, g)),
        "conductance on both nodes: {entries:?}"
    );
    assert!(
        entries.contains(&(0, 1, -g)) && entries.contains(&(1, 0, -g)),
        "off-diagonal conductance: {entries:?}"
    );
    let pairs = tran_pairs.as_slice();
    assert!(
        pairs.contains(&(0, i_hist)) && pairs.contains(&(1, -i_hist)),
        "history current: {pairs:?} (i_hist={i_hist})"
    );
}

/// [DiodeBundle] pnjlim engages on a large forward junction step
///
/// **Given** a diode evaluated at a 1.2 V junction voltage, once with the
/// previous iterate equal to it and once with a 0.6 V previous iterate
/// **When** the nonlinear stamps are produced
/// **Then** the limited evaluation differs from the unlimited one
///
/// **Characterization**
/// - pnjlim must change both Jacobian and current for a large step; only difference is checked.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_pnjlim_engages_on_large_junction_step() {
    // Given: a diode and two references for the previous iterate
    let diode = DiodeBundle::new(
        Arc::from("D1"),
        Some(Variable::new(Arc::from("A"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("K"), Unit::Volt, 1)),
        Some(DiodeOptions::default()),
        None,
    );
    let x = [1.2, 0.0];
    let coeffs = CompanionCoeffs::dc();

    // When: evaluated unlimited (previous == x) and limited (previous 0.6 V)
    let unlimited = diode.nonlinear_stamps(&x, crate::spot::UT, &coeffs, &x);
    let limited = diode.nonlinear_stamps(&x, crate::spot::UT, &coeffs, &[0.6, 0.0]);

    // Then: the limited Jacobian and current differ
    assert_ne!(unlimited.0.as_slice(), limited.0.as_slice());
    assert_ne!(unlimited.1.as_slice(), limited.1.as_slice());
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

/// AC mode stamps the small-signal conductance and susceptance
///
/// **Given** a diode with AC parameters g=0.5 S, c=2 nF
/// **When** the conductance and susceptance stamps are requested at 1 kHz
/// **Then** they are [[g, -g], [-g, g]] and j*2*pi*f*c, and empty after
/// `clear_ac_mode`
///
/// **Mutation coverage**
/// - `src/models/diode/reactive.rs` - `DiodeBundle::ac_conductance_triples`,
///   `DiodeBundle::stamp_ac_admittance`, `DiodeBundle::is_in_ac_mode`,
///   `DiodeBundle::clear_ac_mode`
///   (kills the FnValue replacements and the `-` deletion on the off-diagonal)
///
/// **Characterization**
/// - Exact AC conductance stamps, jwC susceptance and clearing behavior.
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
    assert!(diode.ac_conductance_triples().is_empty());

    diode.set_ac_mode(0.5, 2e-9);
    assert!(diode.is_in_ac_mode());
    let g = diode.ac_conductance_triples();
    assert_eq!(
        g.as_slice(),
        &[
            (0, 0, Complex::new(0.5, 0.0)),
            (1, 1, Complex::new(0.5, 0.0)),
            (0, 1, Complex::new(-0.5, 0.0)),
            (1, 0, Complex::new(-0.5, 0.0)),
        ]
    );

    let susceptance = 2.0 * std::f64::consts::PI * 1e3 * 2e-9;
    let b = diode.ac_susceptance_triples(1e3);
    assert_eq!(b.as_slice()[0], (0, 0, Complex::new(0.0, susceptance)));

    diode.clear_ac_mode();
    assert!(!diode.is_in_ac_mode());
    assert!(diode.ac_conductance_triples().is_empty());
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
