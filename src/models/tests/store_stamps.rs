//! Store-direct stamp-value pins (store test hardening, 2026-12-29).
//!
//! The store-vs-bundle equivalence oracles retired with slice 4 pinned the
//! store's stamp functions through the bundle path. These tests rebuild
//! that safety net store-directly: expected values come from textbook MNA
//! stamping math and hand-computed formulas - never from bundle methods
//! (retired by the hardening goal) and never by copying current store
//! output (that would pin bugs). See
//! `docs/notes/store-test-hardening-plan-2026-12-29.md`.

use std::sync::Arc;

use crate::frontends::Simulation;
use crate::models::Element;
use crate::models::Elements;
use crate::models::Unit;
use crate::models::Variable;
use crate::models::bjt::Bjt1Options;
use crate::models::bjt::bjt0::Bjt0Bundle;
use crate::models::bjt::bjt0::Bjt0Options;
use crate::models::bjt::bjt1::Bjt1Bundle;
use crate::models::capacitor::CapacitorBundle;
use crate::models::controlled_sources::CCCSBundle;
use crate::models::controlled_sources::CCCSOptions;
use crate::models::controlled_sources::CCVSBundle;
use crate::models::controlled_sources::CCVSOptions;
use crate::models::controlled_sources::VCCSBundle;
use crate::models::controlled_sources::VCCSOptions;
use crate::models::controlled_sources::VCVSBundle;
use crate::models::controlled_sources::VCVSOptions;
use crate::models::coupled_inductors::CoupledInductorsBundle;
use crate::models::diode::DiodeBundle;
use crate::models::diode::DiodeOptions;
use crate::models::gain::GainBundle;
use crate::models::inductor::InductorBundle;
use crate::models::integrator::IntegratorBundle;
use crate::models::isource::ISourceBundle;
use crate::models::jfet::ChannelType;
use crate::models::jfet::Jfet0Bundle;
use crate::models::jfet::JfetOptions;
use crate::models::mosfet::Mos0Bundle;
use crate::models::mosfet::Mos0Options;
use crate::models::resistor::ResistorBundle;
use crate::models::summer::SummerBundle;
use crate::models::switch::CswBundle;
use crate::models::switch::SwBundle;
use crate::models::switch::SwitchOptions;
use crate::models::vsource::VSourceBundle;
use crate::models::vsource_pulse::VSourcePulseBundle;
use crate::models::vsource_sine::VSourceSinBundle;
use crate::models::vsource_step::VSourceStepBundle;
use crate::sim::integration::CompanionCoeffs;
use crate::sim::options::IntegrationMethodEnum;
use crate::spot::ComplexNumeric;
use crate::spot::DIO_GUESS;
use crate::spot::Numeric;

/// Parse an inline SPICE deck (test helper).
fn parse_deck(code: &str) -> Simulation {
    crate::frontends::spice::SpiceFrontend::parse_spice_code_at(code, "").expect("parse")
}

/// The thermal voltage of the pin biases (300 K).
const VT: Numeric = 0.025_852;

/// A node variable at `idx` - the store maps it to `NodeRef = idx + 1`
/// (ground is `None`).
fn var(name: &str, idx: usize) -> Variable {
    Variable::new(Arc::from(name), Unit::Volt, idx)
}

/// Elements::is_empty And has_nonlinear Pin The Predicates
///
/// **Given** an empty store, a linear deck and one deck per nonlinear
/// family
/// **When** `is_empty` / `has_nonlinear` are read
/// **Then** the empty store reports empty and nonlinear-free, the linear
/// deck reports populated and nonlinear-free, and every nonlinear family
/// flips the flag on its own
///
/// **Characterization**
/// - The mutation campaign missed every `has_nonlinear`/`is_empty`
///   mutant. One deck per nonlinear family makes that family the only
///   true term, so a `|| -> &&` mutation at any link changes the result.
///   The exact-count (`len`) pin on a mixed-family deck lives in the
///   collection test (`store.rs`), where 21 families populate the sum.
///
/// Tags: [contract,models]
#[test]
fn elements_is_empty_and_has_nonlinear_pins() {
    // The empty store.
    let empty = Elements::default();
    assert_eq!(empty.len(), 0);
    assert!(empty.is_empty());
    assert!(!empty.has_nonlinear());

    // A linear-only deck: populated, nonlinear-free.
    let linear = parse_deck("V1 1 0 5\nR1 1 2 1k\nC1 2 0 1u\nL1 2 0 1m\n.op\n");
    assert!(!linear.store.is_empty(), "the linear deck is populated");
    assert!(
        !linear.store.has_nonlinear(),
        "a linear deck has no nonlinear devices"
    );

    // One deck per nonlinear family: the family alone flips the flag.
    let nonlinear_decks = [
        ("D1 1 0 DM\n.model DM D (is=1e-14)\n.op\n", "diode"),
        (
            "M1 1 2 0 0 MM\n.model MM NMOS (level=1 vto=1 kp=1m)\n.op\n",
            "mos0",
        ),
        ("Q1 1 2 0 QM\n.model QM NPN (bf=100)\n.op\n", "bjt0"),
        ("J1 1 2 0 JM\n.model JM NJF (beta=1e-3)\n.op\n", "jfet0"),
        (
            "S1 1 2 3 0 SM\n.model SM SW (ron=1 roff=1meg vt=1)\n.op\n",
            "sw",
        ),
        (
            "V1 1 0 5\nW1 1 2 V1 WM\n.model WM CSW (ron=1 roff=1meg it=0.1)\n.op\n",
            "csw",
        ),
    ];
    nonlinear_decks.iter().for_each(|(deck, family)| {
        let sim = parse_deck(deck);
        assert!(
            sim.store.has_nonlinear(),
            "the {family} deck must report nonlinear devices"
        );
    });
}

/// The CSW Control Branch And The Coupled Ownership Pin The Setup
///
/// **Given** a prepared deck with a K element owning two inductors (plus
/// one unowned inductor) and a CSW controlled by V1
/// **When** the store's setup snapshot is read
/// **Then** both K-owned inductors are marked coupled, the unowned one
/// is not, and the CSW's control branch resolves to V1's branch variable
///
/// **Characterization**
/// - The retired setup oracle pinned this; the mutation campaign missed
///   `CswFamily::resolve_control_branches` and `InductorFamily::
///   mark_owned` mutants without it.
///
/// Tags: [contract,models]
#[test]
fn csw_control_and_coupled_ownership_pins() {
    let sim = parse_deck(
        "V1 1 0 5\nL1 1 0 1m\nL2 2 0 1m\nL3 4 0 1m\nK1 L1 L2 0.9\n\
         W1 2 3 V1 WM\n.model WM CSW (ron=1 roff=1meg it=0.1)\n.op\n",
    );
    let prepared = crate::sim::PreparedSimulation::try_from(sim).expect("prepare");
    let sim = prepared.into_inner();
    let snapshot = sim.store.setup_snapshot();

    // The K element owns L1 and L2; L3 stays standalone.
    assert_eq!(
        snapshot.inductor_coupled,
        vec![true, true, false],
        "L1/L2 are K-owned, L3 is not"
    );

    // The CSW control resolves to V1's branch variable - located through
    // the variable table so the pin does not depend on a hard-coded index.
    let v1_branch = sim
        .variables
        .iter()
        .position(|v| v.name().as_ref() == "V1#branch")
        .expect("V1#branch variable");
    assert_eq!(
        snapshot.csw_control,
        vec![Some(v1_branch)],
        "the CSW control branch resolves to V1#branch"
    );
}

/// Guess Contribution Pins The Initial-Guess Values
///
/// **Given** diodes, a BJT and a voltage source in known terminal states
/// **When** each family's `guess_contribution` accumulates into a zero
/// vector
/// **Then** the contributions match the documented guess scheme exactly
/// (half the diode guess per floating terminal, the full guess on the
/// anode of a grounded-cathode diode, the negated half on the cathode of
/// a grounded-anode diode; the BJT guess on the base or its negation on
/// the emitter; the source value on node0 and its negation on node1)
///
/// **Characterization**
/// - The mutation campaign missed every `guess_contribution` mutant -
///   the initial-guess path had no value pin. The expected values are
///   the documented scheme (DIO_GUESS splits), hand-computed.
///
/// Tags: [contract,models]
#[test]
fn guess_contribution_pins_the_initial_guess_values() {
    let half = DIO_GUESS / 2.0;

    // Diode, floating anode(0)-cathode(1): +half on the anode, -half on
    // the cathode.
    let diode_float = Element::Diode(DiodeBundle::new(
        Arc::from("D1"),
        Some(var("1", 0)),
        Some(var("2", 1)),
        None,
        None,
    ));
    let store = Elements::from_elements(&[diode_float]);
    let mut acc = vec![0.0; 2];
    store.diodes.guess_contribution(&mut acc);
    assert_eq!(acc[0], half, "floating diode anode takes +half");
    assert_eq!(acc[1], -half, "floating diode cathode takes -half");

    // Diode, anode(0), cathode grounded: the full guess on the anode.
    let diode_gnd_cathode = Element::Diode(DiodeBundle::new(
        Arc::from("D2"),
        Some(var("1", 0)),
        None,
        None,
        None,
    ));
    let store = Elements::from_elements(&[diode_gnd_cathode]);
    let mut acc = vec![0.0; 1];
    store.diodes.guess_contribution(&mut acc);
    assert_eq!(
        acc[0], DIO_GUESS,
        "grounded-cathode diode takes the full guess"
    );

    // Diode, anode grounded, cathode(0): the negated half guess.
    let diode_gnd_anode = Element::Diode(DiodeBundle::new(
        Arc::from("D3"),
        None,
        Some(var("1", 0)),
        None,
        None,
    ));
    let store = Elements::from_elements(&[diode_gnd_anode]);
    let mut acc = vec![0.0; 1];
    store.diodes.guess_contribution(&mut acc);
    assert_eq!(acc[0], -half, "grounded-anode diode cathode takes -half");

    // BJT0, base(0) + collector(1), emitter grounded: the full guess on
    // the base, nothing on the collector.
    let bjt = Element::Bjt0(Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(var("1", 0)),
        Some(var("2", 1)),
        None,
        None,
        None,
    ));
    let store = Elements::from_elements(&[bjt]);
    let mut acc = vec![0.0; 2];
    store.bjt0s.guess_contribution(&mut acc);
    assert_eq!(acc[0], DIO_GUESS, "the base takes the full guess");
    assert_eq!(acc[1], 0.0, "the collector never contributes");

    // BJT0, base grounded, emitter(0): the negation on the emitter.
    let bjt_gnd_base = Element::Bjt0(Bjt0Bundle::new(
        Arc::from("Q2"),
        None,
        Some(var("2", 1)),
        Some(var("1", 0)),
        None,
        None,
    ));
    let store = Elements::from_elements(&[bjt_gnd_base]);
    let mut acc = vec![0.0; 2];
    store.bjt0s.guess_contribution(&mut acc);
    assert_eq!(acc[0], -DIO_GUESS, "grounded-base emitter takes -guess");

    // Voltage source, node0(0)-node1(1), 5V: +5 on node0, -5 on node1.
    let vsrc = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        Variable::new(Arc::from("V1#branch"), Unit::Ampere, 9),
        Some(var("1", 0)),
        Some(var("2", 1)),
        5.0,
        None,
    ));
    let store = Elements::from_elements(&[vsrc]);
    let mut acc = vec![0.0; 2];
    store.vsources.guess_contribution(&mut acc);
    assert_eq!(acc[0], 5.0, "node0 takes the source value");
    assert_eq!(acc[1], -5.0, "node1 takes the negation");
}
/// Resistor Constant Triplets Pin The MNA Conductance Stamp
///
/// **Given** a floating 1k resistor (vars 0-1), a 2k resistor with its
/// second node grounded and a fully grounded 3k resistor
/// **When** the resistor family emits its constant triplets
/// **Then** the floating resistor stamps the textbook 4-entry
/// conductance pattern (G = 1/R on both diagonals, -G on the couplings),
/// the grounded resistor stamps its single diagonal, and the fully
/// grounded resistor stamps nothing
///
/// **Characterization**
/// - Textbook MNA conductance stamping (G = 1/R), hand-computed - the
///   retired resistor oracle's value pin, store-direct.
///
/// Tags: [contract,models]
#[test]
fn resistor_constant_triplets_pin_the_mna_conductance_stamp() {
    let elements = [
        Element::Resistor(ResistorBundle::new(
            Arc::from("R1"),
            Some(var("1", 0)),
            Some(var("2", 1)),
            1000.0,
        )),
        Element::Resistor(ResistorBundle::new(
            Arc::from("R2"),
            Some(var("1", 0)),
            None,
            2000.0,
        )),
        Element::Resistor(ResistorBundle::new(Arc::from("R3"), None, None, 3000.0)),
    ];
    let store = Elements::from_elements(&elements);
    let mut triplets = Vec::new();
    store.resistors.constant_triplets(&mut triplets);
    // G(R1) = 1/1k = 1e-3, G(R2) = 1/2k = 5e-4, hand-computed.
    assert_eq!(
        triplets,
        vec![
            (0, 0, 1e-3),
            (1, 1, 1e-3),
            (0, 1, -1e-3),
            (1, 0, -1e-3),
            (0, 0, 5e-4),
        ],
        "R1 floats (4 entries), R2 grounds to its diagonal, R3 stamps nothing"
    );
}

/// Capacitor And Inductor Time-Variant Stamps Pin At DC And Backward Euler
///
/// **Given** a 1uF and a 1mH inductor floating across vars 0-1
/// **When** their time-variant stamps are emitted at the DC coefficients
/// and at backward Euler (dt = 1ms, empty history)
/// **Then** DC pins the textbook limits - the capacitor open (g = 0), the
/// inductor a short (g = 1e8, the fixed DC conductance) - and backward
/// Euler pins the companion conductances g_C = C/dt = 1e-3 and g_L =
/// dt/L = 1.0, with zero history currents (empty history)
///
/// **Characterization**
/// - The companion-model limits are textbook transient analysis,
///   hand-computed; the retired reactive oracles' value pins,
///   store-direct.
///
/// Tags: [contract,models]
#[test]
fn capacitor_and_inductor_time_variant_pins_at_dc_and_backward_euler() {
    let elements = [
        Element::Capacitor(CapacitorBundle::new(
            Arc::from("C1"),
            Some(var("1", 0)),
            Some(var("2", 1)),
            1e-6,
        )),
        Element::Inductor(InductorBundle::new(
            Arc::from("L1"),
            Some(var("1", 0)),
            Some(var("2", 1)),
            1e-3,
        )),
    ];
    let store = Elements::from_elements(&elements);

    // DC: the capacitor is open, the inductor a short.
    let mut dc_triplets = Vec::new();
    let mut dc_pairs = Vec::new();
    store
        .capacitors
        .time_variant_stamps(&CompanionCoeffs::dc(), &mut dc_triplets, &mut dc_pairs);
    assert_eq!(
        dc_triplets,
        vec![(0, 0, 0.0), (1, 1, 0.0), (0, 1, 0.0), (1, 0, 0.0)],
        "the DC capacitor is open: the stamp structure stays, every value is 0"
    );
    assert_eq!(dc_pairs, vec![(0, 0.0), (1, 0.0)]);

    let mut ind_dc_triplets = Vec::new();
    let mut ind_dc_pairs = Vec::new();
    store.inductors.time_variant_stamps(
        &CompanionCoeffs::dc(),
        &mut ind_dc_triplets,
        &mut ind_dc_pairs,
    );
    let short = 1e8;
    assert_eq!(
        ind_dc_triplets,
        vec![(0, 0, short), (1, 1, short), (0, 1, -short), (1, 0, -short)],
        "the DC inductor is a short at the fixed conductance"
    );
    assert_eq!(ind_dc_pairs, vec![(0, 0.0), (1, 0.0)]);

    // Backward Euler, dt = 1ms, empty history: g_C = C/dt = 1e-3,
    // g_L = dt/L = 1.0, history currents zero.
    let be = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-3);
    let mut be_triplets = Vec::new();
    let mut be_pairs = Vec::new();
    store
        .capacitors
        .time_variant_stamps(&be, &mut be_triplets, &mut be_pairs);
    assert_eq!(
        be_triplets,
        vec![(0, 0, 1e-3), (1, 1, 1e-3), (0, 1, -1e-3), (1, 0, -1e-3)],
        "g_C = C/dt = 1e-6/1e-3 = 1e-3"
    );
    assert_eq!(be_pairs, vec![(0, 0.0), (1, 0.0)]);

    let mut ind_be_triplets = Vec::new();
    let mut ind_be_pairs = Vec::new();
    store
        .inductors
        .time_variant_stamps(&be, &mut ind_be_triplets, &mut ind_be_pairs);
    assert_eq!(
        ind_be_triplets,
        vec![(0, 0, 1.0), (1, 1, 1.0), (0, 1, -1.0), (1, 0, -1.0)],
        "g_L = dt/L = 1e-3/1e-3 = 1.0"
    );
    assert_eq!(ind_be_pairs, vec![(0, 0.0), (1, 0.0)]);
}

/// Voltage Source And Current Source Stamps Pin The Source Rows
///
/// **Given** a floating 5V source (branch var 5, nodes 0-1), a source with
/// its positive node grounded (branch var 6, node1 = 1), and a floating
/// 3mA current source (nodes 0-1)
/// **When** the source families emit their constant stamps
/// **Then** the voltage sources stamp the polarized branch rows (+1 into
/// the positive node, -1 out of the negative; the grounded-positive source
/// flips to -1) with their values on the branch row, and the current
/// source injects -value on node0 and +value on node1
///
/// **Characterization**
/// - Textbook MNA source stamping, hand-computed; the retired source
///   oracles' value pins, store-direct.
///
/// Tags: [contract,models]
#[test]
fn vsource_and_isource_stamps_pin_the_source_rows() {
    let elements = [
        Element::VSource(VSourceBundle::new(
            Arc::from("V1"),
            Variable::new(Arc::from("V1#branch"), Unit::Ampere, 5),
            Some(var("1", 0)),
            Some(var("2", 1)),
            5.0,
            None,
        )),
        Element::VSource(VSourceBundle::new(
            Arc::from("V2"),
            Variable::new(Arc::from("V2#branch"), Unit::Ampere, 6),
            None,
            Some(var("2", 1)),
            2.0,
            None,
        )),
        Element::ISource(ISourceBundle::new(
            Arc::from("I1"),
            Some(var("1", 0)),
            Some(var("2", 1)),
            3e-3,
        )),
    ];
    let store = Elements::from_elements(&elements);

    let mut triplets = Vec::new();
    store.vsources.constant_triplets(&mut triplets);
    assert_eq!(
        triplets,
        vec![
            (5, 0, 1.0),
            (0, 5, 1.0),
            (5, 1, -1.0),
            (1, 5, -1.0),
            (6, 1, -1.0),
            (1, 6, -1.0),
        ],
        "V1 floats (4 entries), V2's grounded positive node stamps -1 only"
    );

    let mut pairs = Vec::new();
    store.vsources.constant_pairs(&mut pairs);
    assert_eq!(
        pairs,
        vec![(5, 5.0), (6, 2.0)],
        "the values ride the branch rows"
    );

    let mut i_pairs = Vec::new();
    store.isources.constant_pairs(&mut i_pairs);
    assert_eq!(
        i_pairs,
        vec![(0, -3e-3), (1, 3e-3)],
        "node0 takes -value, node1 +value"
    );
}

/// Gain And Summer Stamps Pin The Control-Block Rows
///
/// **Given** a gain block (input 0, output 1, gain 2.5) and a summer
/// (output 2, inputs (0, gain 1) and (1, gain 2))
/// **When** their constant triplets are emitted
/// **Then** the gain stamps the single row (output, input, -gain) and the
/// summer stamps (out, out, +1) plus (out, in_i, -gain_i) per input
///
/// **Characterization**
/// - The control-block equations `out = gain*in` and
///   `out - sum(gain_i*in_i) = 0`, hand-computed; store-direct.
///
/// Tags: [contract,models]
#[test]
fn gain_and_summer_stamps_pin_the_control_block_rows() {
    let elements = [
        Element::Gain(GainBundle::new(
            Arc::from("A1"),
            Some(var("1", 0)),
            Some(var("2", 1)),
            2.5,
        )),
        Element::Summer(SummerBundle::new(
            Arc::from("S1"),
            vec![var("1", 0), var("2", 1)],
            Some(var("3", 2)),
            Some(vec![1.0, 2.0]),
        )),
    ];
    let store = Elements::from_elements(&elements);

    let mut gain_triplets = Vec::new();
    store.gains.constant_triplets(&mut gain_triplets);
    assert_eq!(
        gain_triplets,
        vec![(1, 0, -2.5)],
        "out = gain*in as one entry"
    );

    let mut summer_triplets = Vec::new();
    store.summers.constant_triplets(&mut summer_triplets);
    assert_eq!(
        summer_triplets,
        vec![(2, 2, 1.0), (2, 0, -1.0), (2, 1, -2.0)],
        "the summer output row"
    );
}

/// Diode Nonlinear Stamps Pin The Jacobian At A Known Bias
///
/// **Given** a diode (Is = 1e-14, n = 1) biased at V = n*Vt*ln(2) with
/// the previous iterate equal to the solution (no pnjlim limiting) at DC
/// coefficients
/// **When** its nonlinear stamps are emitted
/// **Then** the conductance is g = Is/(n*Vt) and the current I = Is (the
/// Shockley equation at the ln(2) bias point), stamped as the 4-entry
/// conductance pattern plus the Norton companion currents g*V - I
///
/// **Characterization**
/// - The Shockley evaluation at V = n*Vt*ln(2) gives I = Is*(2-1) = Is and
///   g = I/(n*Vt) - hand-computed from the diode equation; the companion
///   current is g*V - I = Is*(ln2 - 1). Store-direct, no bundle oracle.
///
/// Tags: [contract,models]
#[test]
fn diode_nonlinear_stamps_pin_the_jacobian_at_a_known_bias() {
    let is = 1e-14;
    let n = 1.0;
    let vt = 0.025;
    // The bias point: V = n*Vt*ln(2) makes e^(V/nVt) = 2.
    let v_bias = n * vt * 2.0_f64.ln();
    let elements = [Element::Diode(DiodeBundle::new(
        Arc::from("D1"),
        Some(var("1", 0)),
        Some(var("2", 1)),
        Some(DiodeOptions {
            is,
            n,
            ..Default::default()
        }),
        None,
    ))];
    let store = Elements::from_elements(&elements);

    // x_vec carries the bias on the anode; previous = x_vec so pnjlim
    // does not limit (v_old == v).
    let x_vec = vec![v_bias, 0.0];
    let mut triplets = Vec::new();
    let mut pairs = Vec::new();
    store.diodes.nonlinear_stamps(
        &x_vec,
        vt,
        &CompanionCoeffs::dc(),
        &x_vec,
        &mut triplets,
        &mut pairs,
    );

    // Shockley at the ln(2) bias: I = Is, g = Is/(n*Vt). The store
    // evaluates e^(V/nVt) through a limited exponential, so the values
    // carry last-ulp noise - compare with a relative tolerance while the
    // positions and signs stay exact.
    let g = is / (n * vt);
    let current = is;
    let approx = |actual: Numeric, expected: Numeric| {
        assert!(
            (actual - expected).abs() <= 1e-9f64.mul_add(expected.abs(), 1e-24),
            "expected {expected}, got {actual}"
        );
    };
    assert_eq!(triplets.len(), 4, "the 4-entry conductance pattern");
    let positions: Vec<(usize, usize)> = triplets.iter().map(|&(r, c, _)| (r, c)).collect();
    assert_eq!(
        positions,
        vec![(0, 0), (1, 1), (0, 1), (1, 0)],
        "diagonals first, then the couplings"
    );
    let signs: Vec<Numeric> = triplets
        .iter()
        .map(|&(_, _, v)| if v > 0.0 { 1.0 } else { -1.0 })
        .collect();
    assert_eq!(
        signs,
        vec![1.0, 1.0, -1.0, -1.0],
        "+G on the diagonals, -G on the couplings"
    );
    triplets.iter().for_each(|&(_, _, v)| approx(v.abs(), g));

    // Norton companion: ca = g*V - I = Is*ln2 - Is on the anode.
    let ca = f64::mul_add(g, v_bias, -current);
    assert_eq!(pairs.len(), 2);
    assert_eq!(pairs[0].0, 0, "the anode carries ca");
    assert_eq!(pairs[1].0, 1, "the cathode carries -ca");
    approx(pairs[0].1, ca);
    approx(pairs[1].1, -ca);
}
/// Controlled Source Stamps Pin The E/G/F/H Rows
///
/// **Given** a VCVS (branch 7, output 0-1, control 2-3, gain 2.5), a VCCS
/// (output 0-1, control 2-3, gm 1e-3), a CCCS (output 0-1, control branch
/// 5, gain 10) and a CCVS (branch 6, output 0-1, control branch 5, gain
/// 100)
/// **When** their constant triplets are emitted
/// **Then** each matches its textbook MNA row set: the voltage-controlled
/// sources stamp KCL rows into the output nodes plus the branch equation
/// rows (output voltage minus the gain-scaled control), and the
/// current-controlled sources stamp the controlling-branch coupling
///
/// **Characterization**
/// - The controlled-source MNA rows, hand-computed from the defining
///   equations; store-direct.
///
/// Tags: [contract,models]
#[test]
fn controlled_source_stamps_pin_the_egfh_rows() {
    let vcvs_options = VCVSOptions { gain: 2.5 };
    let vccs_options = VCCSOptions {
        transconductance: 1e-3,
    };
    let cccs_options = CCCSOptions { gain: 10.0 };
    let ccvs_options = CCVSOptions { gain: 100.0 };
    let elements = [
        Element::VCVS(VCVSBundle::new(
            Arc::from("E1"),
            Variable::new(Arc::from("E1#branch"), Unit::Ampere, 7),
            Some(var("1", 0)),
            Some(var("2", 1)),
            Some(var("3", 2)),
            Some(var("4", 3)),
            Some(vcvs_options),
        )),
        Element::VCCS(VCCSBundle::new(
            Arc::from("G1"),
            Some(var("1", 0)),
            Some(var("2", 1)),
            Some(var("3", 2)),
            Some(var("4", 3)),
            Some(vccs_options),
        )),
        Element::CCCS(CCCSBundle::new(
            Arc::from("F1"),
            Some(var("1", 0)),
            Some(var("2", 1)),
            Some(Variable::new(Arc::from("V1#branch"), Unit::Ampere, 5)),
            Some(cccs_options),
        )),
        Element::CCVS(CCVSBundle::new(
            Arc::from("H1"),
            Variable::new(Arc::from("H1#branch"), Unit::Ampere, 6),
            Some(var("1", 0)),
            Some(var("2", 1)),
            Some(Variable::new(Arc::from("V1#branch"), Unit::Ampere, 5)),
            Some(ccvs_options),
        )),
    ];
    let store = Elements::from_elements(&elements);

    let mut e_triplets = Vec::new();
    store.vcvss.constant_triplets(&mut e_triplets);
    assert_eq!(
        e_triplets,
        vec![
            (0, 7, 1.0),
            (1, 7, -1.0),
            (7, 0, 1.0),
            (7, 1, -1.0),
            (7, 2, -2.5),
            (7, 3, 2.5),
        ],
        "VCVS: KCL rows then the branch equation"
    );

    let mut g_triplets = Vec::new();
    store.vccss.constant_triplets(&mut g_triplets);
    assert_eq!(
        g_triplets,
        vec![(0, 2, 1e-3), (0, 3, -1e-3), (1, 2, -1e-3), (1, 3, 1e-3)],
        "VCCS: gm coupling of the control voltage"
    );

    let mut f_triplets = Vec::new();
    store.cccss.constant_triplets(&mut f_triplets);
    assert_eq!(
        f_triplets,
        vec![(0, 5, 10.0), (1, 5, -10.0)],
        "CCCS: gain coupling of the controlling branch"
    );

    let mut h_triplets = Vec::new();
    store.ccvss.constant_triplets(&mut h_triplets);
    assert_eq!(
        h_triplets,
        vec![
            (0, 6, 1.0),
            (1, 6, -1.0),
            (6, 0, 1.0),
            (6, 1, -1.0),
            (6, 5, -100.0),
        ],
        "CCVS: KCL rows, output row, controlling-branch coupling"
    );
}

/// Switch Stamps Pin The Conductance At Both Control States
///
/// **Given** a voltage-controlled switch (ron 100, roff 1meg, vt 1V, no
/// hysteresis) across nodes 0-1 controlled by vars 2-3, and a
/// current-controlled switch (ron 50, roff 1meg, threshold 1mA) on nodes
/// 0-1 controlled by branch 5
/// **When** their nonlinear stamps are emitted at an above-threshold and
/// an below-threshold control
/// **Then** the conductance is exactly 1/ron when on and 1/roff when off,
/// stamped as the 4-entry conductance pattern with zero companion
/// currents
///
/// **Characterization**
/// - The sharp-transition switch model (vh = 0: gon above vt, goff
///   below), hand-computed; store-direct.
///
/// Tags: [contract,models]
#[test]
fn switch_stamps_pin_the_conductance_at_both_states() {
    let sw_options = SwitchOptions {
        on_resistance: 100.0,
        off_resistance: 1e6,
        vt: 1.0,
        vh: 0.0,
    };
    let mut sw = SwBundle::new(Arc::from("S1"), None, sw_options);
    sw.node1 = Some(var("1", 0));
    sw.node2 = Some(var("2", 1));
    sw.ctrl_p = Some(var("3", 2));
    sw.ctrl_n = Some(var("4", 3));

    let csw_options = SwitchOptions {
        on_resistance: 50.0,
        off_resistance: 1e6,
        vt: 1e-3,
        vh: 0.0,
    };
    let mut csw = CswBundle::new(Arc::from("W1"), None, csw_options);
    csw.node1 = Some(var("1", 0));
    csw.node2 = Some(var("2", 1));
    csw.control_branch_idx = Some(5);

    let store = Elements::from_elements(&[Element::Sw(sw), Element::Csw(csw)]);

    // ON: control voltage 2V > vt 1V -> g = 1/100; control current 10mA
    // > 1mA -> g = 1/50.
    let x_on = vec![0.0, 0.0, 2.0, 0.0, 0.0, 0.01];
    let mut sw_triplets = Vec::new();
    let mut sw_pairs = Vec::new();
    store
        .sws
        .nonlinear_stamps(&x_on, &mut sw_triplets, &mut sw_pairs);
    assert_eq!(
        sw_triplets,
        vec![(0, 0, 0.01), (0, 1, -0.01), (1, 0, -0.01), (1, 1, 0.01)],
        "the on switch stamps 1/ron"
    );
    sw_pairs
        .iter()
        .for_each(|&(_, v)| assert_eq!(v, 0.0, "a switch is a pure conductance"));

    let mut csw_triplets = Vec::new();
    let mut csw_pairs = Vec::new();
    store
        .csws
        .nonlinear_stamps(&x_on, &mut csw_triplets, &mut csw_pairs);
    assert_eq!(
        csw_triplets,
        vec![(0, 0, 0.02), (0, 1, -0.02), (1, 0, -0.02), (1, 1, 0.02)],
        "the on CSW stamps 1/ron"
    );

    // OFF: control voltage 0.5V < vt; control current 0.1mA < threshold.
    let x_off = vec![0.0, 0.0, 0.5, 0.0, 0.0, 1e-4];
    let mut sw_off = Vec::new();
    store
        .sws
        .nonlinear_stamps(&x_off, &mut sw_off, &mut Vec::new());
    assert_eq!(
        sw_off,
        vec![(0, 0, 1e-6), (0, 1, -1e-6), (1, 0, -1e-6), (1, 1, 1e-6)],
        "the off switch stamps 1/roff"
    );

    let mut csw_off = Vec::new();
    store
        .csws
        .nonlinear_stamps(&x_off, &mut csw_off, &mut Vec::new());
    assert_eq!(
        csw_off,
        vec![(0, 0, 1e-6), (0, 1, -1e-6), (1, 0, -1e-6), (1, 1, 1e-6)],
        "the off CSW stamps 1/roff"
    );
}
/// Integrator Time-Variant Stamps Pin The Companion Row
///
/// **Given** an integrator (input 0, output 1, gain 100)
/// **When** its time-variant triplets are emitted at DC and at backward
/// Euler (dt = 1ms, a0 = 1)
/// **Then** DC stamps nothing (the integrator is inert at the operating
/// point) and backward Euler stamps the companion row
/// `out - (dt/a0)*gain*in = history`: (out, out, +1) and
/// (out, in, -dt*gain/a0 = -0.1)
///
/// **Characterization**
/// - The integrator companion `out[n] - (dt/a0)*gain*in[n] = history`,
///   hand-computed; store-direct.
///
/// Tags: [contract,models]
#[test]
fn integrator_time_variant_stamps_pin_the_companion_row() {
    let elements = [Element::Integrator(IntegratorBundle::new(
        Arc::from("W1"),
        Some(var("1", 0)),
        Some(var("2", 1)),
        100.0,
        0.0,
    ))];
    let store = Elements::from_elements(&elements);

    let mut dc_triplets = Vec::new();
    store
        .integrators
        .time_variant_triplets(&CompanionCoeffs::dc(), &mut dc_triplets);
    assert!(dc_triplets.is_empty(), "the integrator is inert at DC");

    let be = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-3);
    let mut be_triplets = Vec::new();
    store
        .integrators
        .time_variant_triplets(&be, &mut be_triplets);
    assert_eq!(
        be_triplets,
        vec![(1, 1, 1.0), (1, 0, -0.1)],
        "out - (dt/a0)*gain*in with dt*gain/a0 = 1e-3*100 = 0.1"
    );
}

/// Waveform Source Time-Variant Pairs Pin The Sampled Values
///
/// **Given** a sine source (offset 1, amplitude 2, freq 1 Hz, phase 0),
/// a step source (0 -> 5 V at 1 ms) and a single pulse (0 -> 5 V, delay
/// 1 ms, rise/fall 0.1 ms, width 1 ms), all on branch rows
/// **When** their time-variant pairs are sampled with no time and at
/// chosen times
/// **Then** no time samples the DC term, the sine samples
/// offset + amplitude*sin(2*pi*f*t + phase), the step samples initial/final
/// across its transition, and the pulse samples initial before the delay,
/// the pulsed value on the flat top and initial again after the pulse
///
/// **Characterization**
/// - The waveform definitions (sinusoid, step, periodic pulse) evaluated
///   by hand at the chosen sample points; store-direct.
///
/// Tags: [contract,models]
#[test]
fn waveform_source_time_variant_pairs_pin_the_sampled_values() {
    let sin_source = VSourceSinBundle::builder(
        Arc::from("VS"),
        Variable::new(Arc::from("VS#branch"), Unit::Ampere, 5),
    )
    .nodes(Some(var("1", 0)), Some(var("2", 1)))
    .dc_offset(1.0)
    .amplitude(2.0)
    .frequency(1.0)
    .phase(0.0)
    .build();
    let step_source = VSourceStepBundle::builder(
        Arc::from("VST"),
        Variable::new(Arc::from("VST#branch"), Unit::Ampere, 6),
    )
    .nodes(Some(var("1", 0)), Some(var("2", 1)))
    .initial_value(0.0)
    .final_value(5.0)
    .step_time(1e-3)
    .build();
    let pulse_source = VSourcePulseBundle::builder(
        Arc::from("VP"),
        Variable::new(Arc::from("VP#branch"), Unit::Ampere, 7),
    )
    .nodes(Some(var("1", 0)), Some(var("2", 1)))
    .initial_value(0.0)
    .pulsed_value(5.0)
    .delay_time(1e-3)
    .rise_time(1e-4)
    .fall_time(1e-4)
    .pulse_width(1e-3)
    .period(0.0)
    .build();

    let store = Elements::from_elements(&[
        Element::VSourceSin(sin_source),
        Element::VSourceStep(step_source),
        Element::VSourcePulse(pulse_source),
    ]);

    // No time: every source samples its DC term.
    let mut pairs = Vec::new();
    store.vsource_sins.time_variant_pairs(None, &mut pairs);
    assert_eq!(pairs, vec![(5, 1.0)], "the sine samples its DC offset");
    let mut step_pairs = Vec::new();
    store
        .vsource_steps
        .time_variant_pairs(None, &mut step_pairs);
    assert_eq!(
        step_pairs,
        vec![(6, 0.0)],
        "the step samples its initial value"
    );
    let mut pulse_pairs = Vec::new();
    store
        .vsource_pulses
        .time_variant_pairs(None, &mut pulse_pairs);
    assert_eq!(
        pulse_pairs,
        vec![(7, 0.0)],
        "the pulse samples its initial value"
    );

    // Sine at t = 0.25 s: sin(2*pi*1*0.25) = sin(pi/2) = 1 -> 2*1 + 1 = 3.
    let t = 0.25;
    let mut sin_pairs = Vec::new();
    store
        .vsource_sins
        .time_variant_pairs(Some(&t), &mut sin_pairs);
    assert_eq!(sin_pairs.len(), 1);
    assert!(
        (sin_pairs[0].1 - 3.0).abs() < 1e-9,
        "sine at pi/2 phase samples 3.0, got {}",
        sin_pairs[0].1
    );

    // Step across the transition: before -> initial, at/after -> final.
    let before = 0.5e-3;
    let mut step_before = Vec::new();
    store
        .vsource_steps
        .time_variant_pairs(Some(&before), &mut step_before);
    assert_eq!(step_before, vec![(6, 0.0)]);
    let after = 2e-3;
    let mut step_after = Vec::new();
    store
        .vsource_steps
        .time_variant_pairs(Some(&after), &mut step_after);
    assert_eq!(step_after, vec![(6, 5.0)]);

    // Pulse: before the delay -> initial; on the flat top -> pulsed;
    // after the pulse -> initial again.
    let pre_delay = 0.5e-3;
    let mut pulse_pre = Vec::new();
    store
        .vsource_pulses
        .time_variant_pairs(Some(&pre_delay), &mut pulse_pre);
    assert_eq!(pulse_pre, vec![(7, 0.0)], "before the delay: initial");
    let flat_top = 1.5e-3;
    let mut pulse_top = Vec::new();
    store
        .vsource_pulses
        .time_variant_pairs(Some(&flat_top), &mut pulse_top);
    assert_eq!(pulse_top, vec![(7, 5.0)], "on the flat top: pulsed");
    let post_pulse = 3e-3;
    let mut pulse_post = Vec::new();
    store
        .vsource_pulses
        .time_variant_pairs(Some(&post_pulse), &mut pulse_post);
    assert_eq!(pulse_post, vec![(7, 0.0)], "after the pulse: initial");
}
/// Diode AC Stamps Pin The Admittance At A Known Bias - Floating Cathode
///
/// **Given** a diode (Is = 1e-14, n = 1) with BOTH terminals floating
/// (anode 0, cathode 1) - the terminal case the vendor deck never reaches
/// (its cathode is grounded, which made the AC index mutants equivalent) -
/// biased at V = n*Vt*ln(2), linearized at temp 300 K
/// **When** its AC constant and reactive triplets are emitted
/// **Then** the constant stamp is the real conductance g = Is/Vt in the
/// 4-entry two-terminal pattern (diagonals +g, couplings -g), and the
/// reactive stamp is the purely imaginary j*omega*C_d with
/// C_d = total_capacitance at the bias point
///
/// **Characterization**
/// - The small-signal diode at the ln(2) bias (i_d = Is, g = i_d/Vt from
///   the physical thermal voltage Vt = k_B*T/q), hand-computed; the
///   susceptance cross-checks the store's wiring against the public
///   capacitance formula. This is the floating-cathode equivalence class
///   the mutation campaign exposed.
///
/// Tags: [contract,models]
#[test]
fn diode_ac_stamps_pin_the_admittance_at_a_known_bias() {
    use crate::models::diode::total_capacitance;
    use crate::spot::ELE_CHRG;
    use crate::spot::KB;

    let temp = 300.0;
    let vt = KB * temp / ELE_CHRG;
    let is = 1e-14;
    let n = 1.0;
    let v_bias = n * vt * 2.0_f64.ln();
    let options = DiodeOptions {
        is,
        n,
        ..Default::default()
    };
    // Both terminals float - the case the vendor deck never reaches.
    let diode = Element::Diode(DiodeBundle::new(
        Arc::from("D1"),
        Some(var("1", 0)),
        Some(var("2", 1)),
        Some(options.clone()),
        None,
    ));
    let mut store = Elements::from_elements(&[diode]);

    // The operating point: anode at the bias, cathode at ground.
    let op_voltages = vec![v_bias, 0.0];
    store.extract_ac_modes(&op_voltages, &[], temp);

    // AC constant: the real conductance g = i_d/Vt = Is/Vt at the bias.
    let mut constant = Vec::new();
    store.diodes.ac_constant_triplets(&mut constant);
    let g = is / vt;
    assert_eq!(
        constant.len(),
        4,
        "the floating diode stamps all four positions"
    );
    let positions: Vec<(usize, usize)> = constant.iter().map(|&(r, c, _)| (r, c)).collect();
    assert_eq!(positions, vec![(0, 0), (1, 1), (0, 1), (1, 0)]);
    constant.iter().for_each(|&(r, c, y)| {
        let expected = if r == c { g } else { -g };
        assert!(
            (y.re - expected).abs() < 1e-9f64.mul_add(expected.abs(), 1e-24) && y.im.abs() < 1e-24,
            "at ({r}, {c}): expected real {expected}, got {y:?}"
        );
    });

    // AC reactive: j*omega*C_d, purely imaginary, same pattern.
    let freq = 1000.0;
    let mut reactive = Vec::new();
    store.diodes.ac_reactive_triplets(freq, &mut reactive);
    let c_d = total_capacitance(v_bias, &options, vt);
    let omega_c = 2.0 * std::f64::consts::PI * freq * c_d;
    assert_eq!(reactive.len(), 4);
    reactive.iter().for_each(|&(r, c, y)| {
        let expected = if r == c { omega_c } else { -omega_c };
        assert!(
            y.re.abs() < 1e-24 && (y.im - expected).abs() < 1e-9f64.mul_add(expected.abs(), 1e-24),
            "at ({r}, {c}): expected imaginary {expected}, got {y:?}"
        );
    });
}

/// Switch AC Stamps Pin The Frozen Conductance At Both States
///
/// **Given** a voltage-controlled switch (ron 100, roff 1meg, vt 1V) and
/// a current-controlled switch (ron 50, roff 1meg, threshold 1mA), both
/// linearized at an operating point that turns them on
/// **When** their AC constant triplets are emitted, then re-extracted at
/// an off operating point
/// **Then** the frozen conductance is exactly 1/ron when on and 1/roff
/// when off, in the 4-entry conductance pattern
///
/// **Characterization**
/// - The sharp-transition switch frozen at the operating point,
///   hand-computed; store-direct. The triage gap (no in-suite SW/CSW AC
///   value verification) closes here.
///
/// Tags: [contract,models]
#[test]
fn switch_ac_stamps_pin_the_frozen_conductance() {
    let mut sw = SwBundle::new(
        Arc::from("S1"),
        None,
        SwitchOptions {
            on_resistance: 100.0,
            off_resistance: 1e6,
            vt: 1.0,
            vh: 0.0,
        },
    );
    sw.node1 = Some(var("1", 0));
    sw.node2 = Some(var("2", 1));
    sw.ctrl_p = Some(var("3", 2));
    sw.ctrl_n = Some(var("4", 3));
    let mut csw = CswBundle::new(
        Arc::from("W1"),
        None,
        SwitchOptions {
            on_resistance: 50.0,
            off_resistance: 1e6,
            vt: 1e-3,
            vh: 0.0,
        },
    );
    csw.node1 = Some(var("1", 0));
    csw.node2 = Some(var("2", 1));
    csw.control_branch_idx = Some(5);

    let mut store = Elements::from_elements(&[Element::Sw(sw), Element::Csw(csw)]);

    // ON operating point: SW control 2V > vt, CSW control current 10mA.
    let mut op_voltages = vec![0.0; 6];
    op_voltages[2] = 2.0;
    let mut op_solution = vec![0.0; 6];
    op_solution[5] = 0.01;
    store.extract_ac_modes(&op_voltages, &op_solution, 300.0);

    let pattern = |g: Numeric| {
        vec![
            (0, 0, ComplexNumeric::new(g, 0.0)),
            (0, 1, ComplexNumeric::new(-g, 0.0)),
            (1, 0, ComplexNumeric::new(-g, 0.0)),
            (1, 1, ComplexNumeric::new(g, 0.0)),
        ]
    };

    let mut sw_ac = Vec::new();
    store.sws.ac_constant_triplets(&mut sw_ac);
    assert_eq!(sw_ac, pattern(1.0 / 100.0), "the on SW freezes 1/ron");

    let mut csw_ac = Vec::new();
    store.csws.ac_constant_triplets(&mut csw_ac);
    assert_eq!(csw_ac, pattern(1.0 / 50.0), "the on CSW freezes 1/ron");

    // OFF operating point: SW control 0.5V < vt, CSW control 0.1mA.
    op_voltages[2] = 0.5;
    op_solution[5] = 1e-4;
    store.extract_ac_modes(&op_voltages, &op_solution, 300.0);

    let mut sw_off = Vec::new();
    store.sws.ac_constant_triplets(&mut sw_off);
    assert_eq!(sw_off, pattern(1.0 / 1e6), "the off SW freezes 1/roff");

    let mut csw_off = Vec::new();
    store.csws.ac_constant_triplets(&mut csw_off);
    assert_eq!(csw_off, pattern(1.0 / 1e6), "the off CSW freezes 1/roff");
}

/// Capacitor And Inductor AC Reactive Stamps Pin The Susceptance
///
/// **Given** a 1uF capacitor and a 1mH inductor floating across vars 0-1
/// **When** their AC reactive triplets are emitted at 1 kHz
/// **Then** the capacitor stamps the purely imaginary j*omega*C and the
/// inductor the purely imaginary -j/(omega*L), each in the 4-entry
/// two-terminal pattern
///
/// **Characterization**
/// - The textbook AC admittances j*omega*C and 1/(j*omega*L),
///   hand-computed; store-direct.
///
/// Tags: [contract,models]
#[test]
fn capacitor_and_inductor_ac_reactive_pins() {
    let elements = [
        Element::Capacitor(CapacitorBundle::new(
            Arc::from("C1"),
            Some(var("1", 0)),
            Some(var("2", 1)),
            1e-6,
        )),
        Element::Inductor(InductorBundle::new(
            Arc::from("L1"),
            Some(var("1", 0)),
            Some(var("2", 1)),
            1e-3,
        )),
    ];
    let store = Elements::from_elements(&elements);
    let freq = 1000.0;
    let omega = 2.0 * std::f64::consts::PI * freq;

    let mut cap = Vec::new();
    store.capacitors.ac_reactive_triplets(freq, &mut cap);
    let y_c = omega * 1e-6;
    assert_eq!(cap.len(), 4);
    let cap_positions: Vec<(usize, usize)> = cap.iter().map(|&(r, c, _)| (r, c)).collect();
    assert_eq!(cap_positions, vec![(0, 0), (1, 1), (0, 1), (1, 0)]);
    cap.iter().for_each(|&(r, c, y)| {
        let expected = if r == c { y_c } else { -y_c };
        assert!(
            y.re.abs() < 1e-24 && (y.im - expected).abs() < 1e-12 * expected.abs(),
            "capacitor at ({r}, {c}): expected imaginary {expected}, got {y:?}"
        );
    });

    let mut ind = Vec::new();
    store.inductors.ac_reactive_triplets(freq, &mut ind);
    let y_l = -1.0 / (omega * 1e-3);
    assert_eq!(ind.len(), 4);
    ind.iter().for_each(|&(r, c, y)| {
        let expected = if r == c { y_l } else { -y_l };
        assert!(
            y.re.abs() < 1e-24 && (y.im - expected).abs() < 1e-12 * expected.abs(),
            "inductor at ({r}, {c}): expected imaginary {expected}, got {y:?}"
        );
    });
}

/// Waveform Source AC Pairs Pin The AC Excitation
///
/// **Given** a sine source with AC excitation 2.0, a step source without
/// and a pulse source with AC excitation 0.5
/// **When** their AC pairs are emitted
/// **Then** only the excited sources stamp, each (branch, ac + 0j)
///
/// **Characterization**
/// - The AC excitation rides the branch row of excited sources only;
///   store-direct.
///
/// Tags: [contract,models]
#[test]
fn waveform_ac_pairs_pin_the_ac_excitation() {
    let sin_source = VSourceSinBundle::builder(
        Arc::from("VS"),
        Variable::new(Arc::from("VS#branch"), Unit::Ampere, 5),
    )
    .nodes(Some(var("1", 0)), Some(var("2", 1)))
    .dc_offset(0.0)
    .amplitude(1.0)
    .frequency(1.0)
    .phase(0.0)
    .ac_value(Some(2.0))
    .build();
    let step_source = VSourceStepBundle::builder(
        Arc::from("VST"),
        Variable::new(Arc::from("VST#branch"), Unit::Ampere, 6),
    )
    .nodes(Some(var("1", 0)), Some(var("2", 1)))
    .initial_value(0.0)
    .final_value(5.0)
    .step_time(1e-3)
    .build();
    let pulse_source = VSourcePulseBundle::builder(
        Arc::from("VP"),
        Variable::new(Arc::from("VP#branch"), Unit::Ampere, 7),
    )
    .nodes(Some(var("1", 0)), Some(var("2", 1)))
    .initial_value(0.0)
    .pulsed_value(5.0)
    .delay_time(1e-3)
    .rise_time(1e-4)
    .fall_time(1e-4)
    .pulse_width(1e-3)
    .period(0.0)
    .ac_value(Some(0.5))
    .build();

    let store = Elements::from_elements(&[
        Element::VSourceSin(sin_source),
        Element::VSourceStep(step_source),
        Element::VSourcePulse(pulse_source),
    ]);

    let mut sin_pairs = Vec::new();
    store.vsource_sins.ac_pairs(&mut sin_pairs);
    assert_eq!(
        sin_pairs,
        vec![(5, ComplexNumeric::new(2.0, 0.0))],
        "the excited sine stamps its AC value on the branch row"
    );

    let mut step_pairs = Vec::new();
    store.vsource_steps.ac_pairs(&mut step_pairs);
    assert!(
        step_pairs.is_empty(),
        "a source without AC excitation stamps nothing"
    );

    let mut pulse_pairs = Vec::new();
    store.vsource_pulses.ac_pairs(&mut pulse_pairs);
    assert_eq!(
        pulse_pairs,
        vec![(7, ComplexNumeric::new(0.5, 0.0))],
        "the excited pulse stamps its AC value"
    );
}
/// Nonlinear Device AC Stamps Match The Reactive-Free Contract
///
/// **Given** a MOSFET, a JFET and a BJT, each in its own store with an
/// unrelated resistor on a far variable, linearized at valid biases - the
/// MOSFET and JFET once reactive-free (no capacitance parameter stated)
/// and once with capacitances stated
/// **When** their AC constant and reactive triplets are emitted
/// **Then** every device stamps a non-empty constant admittance confined
/// to its own terminals; a reactive-free MOSFET/JFET stamps NO reactive
/// triplets (its susceptances are exactly zero, so the store skips the
/// dead stamping), while a capacitance-stated MOSFET/JFET and the BJT
/// stamp non-empty reactive triplets that are purely imaginary and
/// terminal-confined
///
/// **Characterization**
/// - The mutation campaign missed the `ac_constant_triplets -> ()` mutants
///   of the MOSFET and JFET families (no in-suite AC value verification
///   for them). This pin guards the structural contract without
///   duplicating the level-dependent small-signal formulas (the
///   end-to-end suites verify the values for the families they cover).
/// - Updated 2026-12-29 (compute-savings O1): the former unconditional
///   reactive-non-empty premise legitimately changed - a reactive-free
///   device's susceptances are exactly zero, so the store skips the dead
///   stamping; the capacitance-stated variants take over the non-empty
///   reactive guard. BJT0 keeps the unconditional form (its reactive path
///   is outside the O1 scope).
///
/// Tags: [contract,models]
#[test]
fn nonlinear_device_ac_stamps_match_the_reactive_free_contract() {
    // An unrelated resistor on variable 10: the device stamps must never
    // reference it.
    let far_resistor = || {
        Element::Resistor(ResistorBundle::new(
            Arc::from("RFAR"),
            Some(var("10", 10)),
            None,
            1e3,
        ))
    };

    // MOSFET: gate 0, drain 1, source 2, bulk 3 - v_gs = 2 > vto = 1.
    // Reactive-free defaults vs a stated overlap/junction/inventory set.
    let mos_free = Element::Mos0(Mos0Bundle::new(
        Arc::from("M1"),
        Some(var("1", 0)),
        Some(var("2", 1)),
        Some(var("3", 2)),
        Some(var("4", 3)),
        Some(Mos0Options::new(1e-3, 1.0)),
    ));
    let mos_caps = Element::Mos0(Mos0Bundle::new(
        Arc::from("M2"),
        Some(var("1", 0)),
        Some(var("2", 1)),
        Some(var("3", 2)),
        Some(var("4", 3)),
        Some(Mos0Options {
            tox: Some(1e-8),
            cgso: Some(1e-10),
            cgdo: Some(1e-10),
            cbd: Some(2e-12),
            ..Mos0Options::new(1e-3, 1.0)
        }),
    ));
    // JFET: drain 0, gate 1, source 2 - v_gs = 1 (on for any vto <= 1).
    let jfet_free = Element::Jfet0(Jfet0Bundle {
        name: Arc::from("J1"),
        drain: Some(var("1", 0)),
        gate: Some(var("2", 1)),
        source: Some(var("3", 2)),
        model_name: None,
        options: JfetOptions::default(),
        channel: ChannelType::NChannel,
        ac_mode: None,
    });
    let jfet_caps = Element::Jfet0(Jfet0Bundle {
        name: Arc::from("J2"),
        drain: Some(var("1", 0)),
        gate: Some(var("2", 1)),
        source: Some(var("3", 2)),
        model_name: None,
        options: JfetOptions {
            cgs: 3e-12,
            cgd: 2e-12,
            ..JfetOptions::default()
        },
        channel: ChannelType::NChannel,
        ac_mode: None,
    });
    // BJT0: base 0, collector 1, emitter 2 - v_be = 0.7, active.
    let bjt = Element::Bjt0(Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(var("1", 0)),
        Some(var("2", 1)),
        Some(var("3", 2)),
        None,
        None,
    ));
    // BJT1 (Gummel-Poon, serde-reachable): same terminals and bias.
    let bjt1_free = Element::Bjt1(Bjt1Bundle::new(
        Arc::from("Q2"),
        Some(var("1", 0)),
        Some(var("2", 1)),
        Some(var("3", 2)),
        Some(Bjt1Options::default()),
        None,
    ));
    let bjt1_caps = Element::Bjt1(Bjt1Bundle::new(
        Arc::from("Q3"),
        Some(var("1", 0)),
        Some(var("2", 1)),
        Some(var("3", 2)),
        Some(Bjt1Options {
            cje: Some(1e-12),
            cjc: Some(5e-13),
            ..Bjt1Options::default()
        }),
        None,
    ));

    let checks: Vec<(&str, Element, Vec<Numeric>, usize, bool)> = vec![
        ("mos0", mos_free, vec![2.0, 3.0, 0.0, 0.0], 4, true),
        ("mos0", mos_caps, vec![2.0, 3.0, 0.0, 0.0], 4, false),
        ("jfet0", jfet_free, vec![3.0, 1.0, 0.0], 3, true),
        ("jfet0", jfet_caps, vec![3.0, 1.0, 0.0], 3, false),
        ("bjt0", bjt, vec![0.7, 5.0, 0.0], 3, false),
        ("bjt1", bjt1_free, vec![0.7, 5.0, 0.0], 3, true),
        ("bjt1", bjt1_caps, vec![0.7, 5.0, 0.0], 3, false),
    ];

    checks
        .into_iter()
        .for_each(|(family, device, biases, terminals, reactive_free)| {
            let mut store = Elements::from_elements(&[device, far_resistor()]);
            let mut op_voltages = vec![0.0; 11];
            biases
                .iter()
                .enumerate()
                .for_each(|(idx, &v)| op_voltages[idx] = v);
            store.extract_ac_modes(&op_voltages, &[], 300.0);

            let terminal_set: std::collections::HashSet<usize> = (0..terminals).collect();

            let mut constant = Vec::new();
            store_ac_constant(family, &store, &mut constant);
            assert!(
                !constant.is_empty(),
                "the {family} must stamp a non-empty AC admittance when linearized"
            );
            let strayer = constant
                .iter()
                .find(|&&(r, c, _)| !terminal_set.contains(&r) || !terminal_set.contains(&c));
            assert!(
                strayer.is_none(),
                "the {family} AC stamp references a non-terminal variable: {strayer:?}"
            );

            let mut reactive = Vec::new();
            store_ac_reactive(family, &store, 1000.0, &mut reactive);
            if reactive_free {
                assert_reactive_stamps_are_skipped(family, &reactive);
            } else {
                assert_reactive_stamps_are_live(family, &reactive, &terminal_set);
            }
        });
}

/// Asserts the reactive-free contract: the dead susceptance stamping is
/// skipped entirely.
fn assert_reactive_stamps_are_skipped(family: &str, reactive: &[(usize, usize, ComplexNumeric)]) {
    assert!(
        reactive.is_empty(),
        "the reactive-free {family} must skip the dead susceptance stamping, got {reactive:?}"
    );
}

/// Sums the stamped values at one matrix position (the companion entries
/// may repeat positions across the block and the capacitance stamps).
fn stamped_sum(entries: &[(usize, usize, Numeric)], row: usize, col: usize) -> Numeric {
    entries
        .iter()
        .filter(|&&(r, c, _)| r == row && c == col)
        .map(|&(_, _, v)| v)
        .sum()
}

/// Sums the stamped values at one RHS node.
fn pair_sum(entries: &[(usize, Numeric)], node: usize) -> Numeric {
    entries
        .iter()
        .filter(|&&(n, _)| n == node)
        .map(|&(_, v)| v)
        .sum()
}

/// JFET Transient Capacitance Companions Pin The C/dt Stamps
///
/// **Given** two JFET stores at the same reverse-biased operating point
/// (v_gs = -1, v_gd = -4) under Backward-Euler coefficients with dt = 1 ns,
/// one with CGS = 3 pF / CGD = 2 pF stated and one reactive-free
/// **When** the nonlinear stamps are emitted in transient mode
/// **Then** the position-wise stamp delta is exactly the capacitance
/// companion: the hand-derived junction capacitances (depletion formula,
/// c_gs = cgs/1.5, c_gd = cgd/sqrt(6)) scaled by 1/dt between gate and
/// source/drain, plus the companion history currents on the same nodes -
/// and the reactive-free store stamps bit-identically to the caps-stated
/// store under DC coefficients
///
/// **Characterization**
/// - The 2026-12-29 transient capacitance gap fix: the stated gate
///   capacitances previously reached the AC path only. The expected
///   capacitances come from the hand-computed depletion formula, never
///   from the store; the history-current formula is the companion model's
///   own public API (its integration math is pinned there).
///
/// Tags: [contract,models]
#[test]
fn jfet_tran_capacitance_companions_pin_the_c_over_dt_stamps() {
    let dt = 1e-9;
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, dt);
    let x = vec![3.0, -1.0, 0.0];
    let previous = vec![3.0, -1.0, 0.0];
    let jfet = |cgs: Numeric, cgd: Numeric| {
        Element::Jfet0(Jfet0Bundle {
            name: Arc::from("J1"),
            drain: Some(var("d", 0)),
            gate: Some(var("g", 1)),
            source: Some(var("s", 2)),
            model_name: None,
            options: JfetOptions {
                cgs,
                cgd,
                ..JfetOptions::default()
            },
            channel: ChannelType::NChannel,
            ac_mode: None,
        })
    };

    let mut free_triplets = Vec::new();
    let mut free_pairs = Vec::new();
    Elements::from_elements(&[jfet(0.0, 0.0)])
        .jfets
        .nonlinear_stamps(
            &x,
            VT,
            &coeffs,
            &previous,
            &mut free_triplets,
            &mut free_pairs,
        );

    let mut cap_triplets = Vec::new();
    let mut cap_pairs = Vec::new();
    Elements::from_elements(&[jfet(3e-12, 2e-12)])
        .jfets
        .nonlinear_stamps(
            &x,
            VT,
            &coeffs,
            &previous,
            &mut cap_triplets,
            &mut cap_pairs,
        );

    // The hand-derived depletion capacitances at this bias (pb = 0.8,
    // grading m = 0.5): c = cjo / (1 - v/pb)^0.5.
    let c_gs = 3e-12 / (1.0 - -1.0 / 0.8f64).sqrt();
    let c_gd = 2e-12 / (1.0 - -4.0 / 0.8f64).sqrt();
    let g_gs = coeffs.capacitor_conductance(c_gs);
    let g_gd = coeffs.capacitor_conductance(c_gd);

    // Conductance companions: position-wise stamp delta (drain 0, gate 1,
    // source 2). The (g, g) position carries both capacitances.
    let expected = [
        ((1, 1), g_gs + g_gd),
        ((2, 2), g_gs),
        ((0, 0), g_gd),
        ((1, 2), -g_gs),
        ((2, 1), -g_gs),
        ((1, 0), -g_gd),
        ((0, 1), -g_gd),
    ];
    expected.into_iter().for_each(|((row, col), value)| {
        let delta = stamped_sum(&cap_triplets, row, col) - stamped_sum(&free_triplets, row, col);
        assert!(
            (delta - value).abs() <= 1e-9 * value.abs().max(1e-30),
            "companion conductance at ({row}, {col}): expected {value}, got delta {delta}"
        );
    });

    // History companions: the gate node carries both history currents, the
    // source/drain nodes their negations.
    let v_gs_prev = previous[1] - previous[2];
    let v_gd_prev = previous[1] - previous[0];
    let i_gs = coeffs.capacitor_history_current(c_gs, &[v_gs_prev], 0.0);
    let i_gd = coeffs.capacitor_history_current(c_gd, &[v_gd_prev], 0.0);
    let pair_delta = |node: usize| pair_sum(&cap_pairs, node) - pair_sum(&free_pairs, node);
    assert!(
        (pair_delta(1) - (i_gs + i_gd)).abs() <= 1e-9 * (i_gs + i_gd).abs().max(1e-30),
        "history current on the gate: expected {}, got {}",
        i_gs + i_gd,
        pair_delta(1)
    );
    assert!(
        (pair_delta(2) + i_gs).abs() <= 1e-9 * i_gs.abs().max(1e-30),
        "history current on the source: expected {}, got {}",
        -i_gs,
        pair_delta(2)
    );
    assert!(
        (pair_delta(0) + i_gd).abs() <= 1e-9 * i_gd.abs().max(1e-30),
        "history current on the drain: expected {}, got {}",
        -i_gd,
        pair_delta(0)
    );

    // Value-neutrality at DC: the caps-stated store under DC coefficients
    // stamps bit-identically to the reactive-free store in transient.
    let mut dc_triplets = Vec::new();
    let mut dc_pairs = Vec::new();
    Elements::from_elements(&[jfet(3e-12, 2e-12)])
        .jfets
        .nonlinear_stamps(
            &x,
            VT,
            &CompanionCoeffs::dc(),
            &previous,
            &mut dc_triplets,
            &mut dc_pairs,
        );
    assert_eq!(dc_triplets, free_triplets, "DC stamps are cap-free");
    assert_eq!(dc_pairs, free_pairs, "DC pairs are cap-free");
}

/// BJT1 Transient Capacitance Companions Pin The C/dt Stamps
///
/// **Given** two Gummel-Poon BJT stores at the same active operating point
/// (v_be = 0.7, v_bc = -2.3, NPN) under Backward-Euler coefficients with
/// dt = 1 ns, one with CJE = 1 pF / CJC = 0.5 pF stated and one
/// reactive-free
/// **When** the nonlinear stamps are emitted in transient mode
/// **Then** the position-wise stamp delta is exactly the capacitance
/// companion: the hand-derived depletion capacitances (c_be limited to the
/// model's 0.9*vje forward bias, c_bc = cjc/(1 - v_bc/vjc)^mjc) scaled by
/// 1/dt between base and emitter/collector, plus the companion history
/// currents on the same nodes - and the reactive-free store stamps
/// bit-identically to the caps-stated store under DC coefficients
///
/// **Characterization**
/// - The 2026-12-29 Bjt1 reactive surface: the family previously had no
///   capacitance parameters at all. The expected capacitances come from the
///   hand-computed depletion formula with the model's forward-bias
///   limiting, never from the store; TF is left unstated so no diffusion
///   term enters the hand math.
///
/// Tags: [contract,models]
#[test]
fn bjt1_tran_capacitance_companions_pin_the_c_over_dt_stamps() {
    let dt = 1e-9;
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, dt);
    let x = vec![0.7, 3.0, 0.0];
    let previous = vec![0.7, 3.0, 0.0];
    let bjt1 = |cje: Numeric, cjc: Numeric| {
        Element::Bjt1(Bjt1Bundle::new(
            Arc::from("Q1"),
            Some(var("b", 0)),
            Some(var("c", 1)),
            Some(var("e", 2)),
            Some(Bjt1Options {
                cje: if cje <= 0.0 { None } else { Some(cje) },
                cjc: if cjc <= 0.0 { None } else { Some(cjc) },
                ..Bjt1Options::default()
            }),
            None,
        ))
    };

    let mut free_triplets = Vec::new();
    let mut free_pairs = Vec::new();
    Elements::from_elements(&[bjt1(0.0, 0.0)])
        .bjt1s
        .nonlinear_stamps(
            &x,
            VT,
            &coeffs,
            &previous,
            &mut free_triplets,
            &mut free_pairs,
        );

    let mut cap_triplets = Vec::new();
    let mut cap_pairs = Vec::new();
    Elements::from_elements(&[bjt1(1e-12, 5e-13)])
        .bjt1s
        .nonlinear_stamps(
            &x,
            VT,
            &coeffs,
            &previous,
            &mut cap_triplets,
            &mut cap_pairs,
        );

    // The hand-derived depletion capacitances at this bias (FC=0.5 default):
    // v_be=0.7 >= fc*vje=0.375 so the linearized extension applies;
    // v_bc=-2.3 < fc*vjc so the power law applies.
    let c_be = 1e-12 / (1.0 - 0.5f64).powf(1.0 + 0.33)
        * 0.5f64.mul_add(-(1.0 + 0.33), 1.0 + 0.33 * 0.7 / 0.75);
    let c_bc = 5e-13 / (1.0 - (-2.3f64) / 0.75).powf(0.33);
    let g_be = coeffs.capacitor_conductance(c_be);
    let g_bc = coeffs.capacitor_conductance(c_bc);

    // Conductance companions: position-wise stamp delta (base 0,
    // collector 1, emitter 2). The (b, b) position carries both.
    let expected = [
        ((0, 0), g_be + g_bc),
        ((2, 2), g_be),
        ((1, 1), g_bc),
        ((0, 2), -g_be),
        ((2, 0), -g_be),
        ((0, 1), -g_bc),
        ((1, 0), -g_bc),
    ];
    expected.into_iter().for_each(|((row, col), value)| {
        let delta = stamped_sum(&cap_triplets, row, col) - stamped_sum(&free_triplets, row, col);
        assert!(
            (delta - value).abs() <= 1e-9 * value.abs().max(1e-30),
            "companion conductance at ({row}, {col}): expected {value}, got delta {delta}"
        );
    });

    // History companions: the base node carries both history currents, the
    // emitter/collector nodes their negations.
    let v_be_prev = previous[0] - previous[2];
    let v_bc_prev = previous[0] - previous[1];
    let i_be = coeffs.capacitor_history_current(c_be, &[v_be_prev], 0.0);
    let i_bc = coeffs.capacitor_history_current(c_bc, &[v_bc_prev], 0.0);
    let pair_delta = |node: usize| pair_sum(&cap_pairs, node) - pair_sum(&free_pairs, node);
    assert!(
        (pair_delta(0) - (i_be + i_bc)).abs() <= 1e-9 * (i_be + i_bc).abs().max(1e-30),
        "history current on the base: expected {}, got {}",
        i_be + i_bc,
        pair_delta(0)
    );
    assert!(
        (pair_delta(2) + i_be).abs() <= 1e-9 * i_be.abs().max(1e-30),
        "history current on the emitter: expected {}, got {}",
        -i_be,
        pair_delta(2)
    );
    assert!(
        (pair_delta(1) + i_bc).abs() <= 1e-9 * i_bc.abs().max(1e-30),
        "history current on the collector: expected {}, got {}",
        -i_bc,
        pair_delta(1)
    );

    // Value-neutrality at DC: the caps-stated store under DC coefficients
    // stamps bit-identically to the reactive-free store in transient.
    let mut dc_triplets = Vec::new();
    let mut dc_pairs = Vec::new();
    Elements::from_elements(&[bjt1(1e-12, 5e-13)])
        .bjt1s
        .nonlinear_stamps(
            &x,
            VT,
            &CompanionCoeffs::dc(),
            &previous,
            &mut dc_triplets,
            &mut dc_pairs,
        );
    assert_eq!(dc_triplets, free_triplets, "DC stamps are cap-free");
    assert_eq!(dc_pairs, free_pairs, "DC pairs are cap-free");
}

/// BJT0 Transient Capacitance Companions Pin The C/dt Stamps
///
/// **Given** two BJT stores at the same active operating point
/// (v_be = 0.7, v_bc = -2.3) under Backward-Euler coefficients with
/// dt = 1 ns, one with CJE = 1 pF / CJC = 0.5 pF stated and one
/// reactive-free
/// **When** the nonlinear stamps are emitted in transient mode
/// **Then** the position-wise stamp delta is exactly the capacitance
/// companion: the hand-derived depletion capacitances (c_be limited to the
/// model's 0.9*vje forward bias, c_bc = cjc/(1 - v_bc/vjc)^mjc) scaled by
/// 1/dt between base and emitter/collector, plus the companion history
/// currents on the same nodes - and the reactive-free store stamps
/// bit-identically to the caps-stated store under DC coefficients
///
/// **Characterization**
/// - The 2026-12-29 transient capacitance gap fix: the stated junction
///   capacitances previously reached the AC path only. The expected
///   capacitances come from the hand-computed depletion formula with the
///   model's forward-bias limiting, never from the store; TF is left
///   unstated so no diffusion term enters the hand math.
///
/// Tags: [contract,models]
#[test]
fn bjt0_tran_capacitance_companions_pin_the_c_over_dt_stamps() {
    let dt = 1e-9;
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, dt);
    let x = vec![0.7, 3.0, 0.0];
    let previous = vec![0.7, 3.0, 0.0];
    let bjt = |cje: Numeric, cjc: Numeric| {
        Element::Bjt0(Bjt0Bundle::new(
            Arc::from("Q1"),
            Some(var("b", 0)),
            Some(var("c", 1)),
            Some(var("e", 2)),
            Some(Bjt0Options {
                cje: if cje <= 0.0 { None } else { Some(cje) },
                cjc: if cjc <= 0.0 { None } else { Some(cjc) },
                ..Bjt0Options::default()
            }),
            None,
        ))
    };

    let mut free_triplets = Vec::new();
    let mut free_pairs = Vec::new();
    Elements::from_elements(&[bjt(0.0, 0.0)])
        .bjt0s
        .nonlinear_stamps(
            &x,
            VT,
            &coeffs,
            &previous,
            &mut free_triplets,
            &mut free_pairs,
        );

    let mut cap_triplets = Vec::new();
    let mut cap_pairs = Vec::new();
    Elements::from_elements(&[bjt(1e-12, 5e-13)])
        .bjt0s
        .nonlinear_stamps(
            &x,
            VT,
            &coeffs,
            &previous,
            &mut cap_triplets,
            &mut cap_pairs,
        );

    // The hand-derived depletion capacitances at this bias (FC=0.5 default):
    // v_be=0.7 >= fc*vje=0.375 so the linearized extension applies;
    // v_bc=-2.3 < fc*vjc so the power law applies.
    let c_be = 1e-12 / (1.0 - 0.5f64).powf(1.0 + 0.33)
        * 0.5f64.mul_add(-(1.0 + 0.33), 1.0 + 0.33 * 0.7 / 0.75);
    let c_bc = 5e-13 / (1.0 - (-2.3f64) / 0.75).powf(0.33);
    let g_be = coeffs.capacitor_conductance(c_be);
    let g_bc = coeffs.capacitor_conductance(c_bc);

    // Conductance companions: position-wise stamp delta (base 0,
    // collector 1, emitter 2). The (b, b) position carries both.
    let expected = [
        ((0, 0), g_be + g_bc),
        ((2, 2), g_be),
        ((1, 1), g_bc),
        ((0, 2), -g_be),
        ((2, 0), -g_be),
        ((0, 1), -g_bc),
        ((1, 0), -g_bc),
    ];
    expected.into_iter().for_each(|((row, col), value)| {
        let delta = stamped_sum(&cap_triplets, row, col) - stamped_sum(&free_triplets, row, col);
        assert!(
            (delta - value).abs() <= 1e-9 * value.abs().max(1e-30),
            "companion conductance at ({row}, {col}): expected {value}, got delta {delta}"
        );
    });

    // History companions: the base node carries both history currents, the
    // emitter/collector nodes their negations.
    let v_be_prev = previous[0] - previous[2];
    let v_bc_prev = previous[0] - previous[1];
    let i_be = coeffs.capacitor_history_current(c_be, &[v_be_prev], 0.0);
    let i_bc = coeffs.capacitor_history_current(c_bc, &[v_bc_prev], 0.0);
    let pair_delta = |node: usize| pair_sum(&cap_pairs, node) - pair_sum(&free_pairs, node);
    assert!(
        (pair_delta(0) - (i_be + i_bc)).abs() <= 1e-9 * (i_be + i_bc).abs().max(1e-30),
        "history current on the base: expected {}, got {}",
        i_be + i_bc,
        pair_delta(0)
    );
    assert!(
        (pair_delta(2) + i_be).abs() <= 1e-9 * i_be.abs().max(1e-30),
        "history current on the emitter: expected {}, got {}",
        -i_be,
        pair_delta(2)
    );
    assert!(
        (pair_delta(1) + i_bc).abs() <= 1e-9 * i_bc.abs().max(1e-30),
        "history current on the collector: expected {}, got {}",
        -i_bc,
        pair_delta(1)
    );

    // Value-neutrality at DC: the caps-stated store under DC coefficients
    // stamps bit-identically to the reactive-free store in transient.
    let mut dc_triplets = Vec::new();
    let mut dc_pairs = Vec::new();
    Elements::from_elements(&[bjt(1e-12, 5e-13)])
        .bjt0s
        .nonlinear_stamps(
            &x,
            VT,
            &CompanionCoeffs::dc(),
            &previous,
            &mut dc_triplets,
            &mut dc_pairs,
        );
    assert_eq!(dc_triplets, free_triplets, "DC stamps are cap-free");
    assert_eq!(dc_pairs, free_pairs, "DC pairs are cap-free");
}

/// Asserts the reactive stamp set of a capacitance-stated device:
/// non-empty, confined to the device terminals, purely imaginary.
fn assert_reactive_stamps_are_live(
    family: &str,
    reactive: &[(usize, usize, ComplexNumeric)],
    terminal_set: &std::collections::HashSet<usize>,
) {
    assert!(
        !reactive.is_empty(),
        "the {family} must stamp a non-empty AC susceptance"
    );
    let strayer = reactive
        .iter()
        .find(|&&(r, c, _)| !terminal_set.contains(&r) || !terminal_set.contains(&c));
    assert!(
        strayer.is_none(),
        "the {family} AC susceptance references a non-terminal variable: {strayer:?}"
    );
    let real_part = reactive.iter().find(|&(_, _, y)| y.re.abs() >= 1e-24);
    assert!(
        real_part.is_none(),
        "the {family} AC susceptance must be imaginary, got {real_part:?}"
    );
}

/// Dispatches the per-family AC emitters for the sanity pin above.
fn store_ac_constant(
    family: &str,
    store: &Elements,
    out: &mut Vec<(usize, usize, ComplexNumeric)>,
) {
    match family {
        "mos0" => store.mosfets.ac_constant_triplets(out),
        "jfet0" => store.jfets.ac_constant_triplets(out),
        "bjt0" => store.bjt0s.ac_constant_triplets(out),
        "bjt1" => store.bjt1s.ac_constant_triplets(out),
        _ => unreachable!(),
    }
}

/// Dispatches the per-family AC reactive emitters for the sanity pin.
fn store_ac_reactive(
    family: &str,
    store: &Elements,
    freq: Numeric,
    out: &mut Vec<(usize, usize, ComplexNumeric)>,
) {
    match family {
        "mos0" => store.mosfets.ac_reactive_triplets(freq, out),
        "jfet0" => store.jfets.ac_reactive_triplets(freq, out),
        "bjt0" => store.bjt0s.ac_reactive_triplets(freq, out),
        "bjt1" => store.bjt1s.ac_reactive_triplets(freq, out),
        _ => unreachable!(),
    }
}
/// Every Stamped Position Is Declared In The Pattern
///
/// **Given** a 21-family parsed deck and a bundle-built store for the
/// families the SPICE grammar cannot express (gain, summer, integrator,
/// BJT1, coupled inductors)
/// **When** every family's stamp functions emit their triplets (constant,
/// nonlinear at a zero solution, time-variant at backward Euler) and the
/// store's declared sparsity pattern is read
/// **Then** every emitted position is declared in the pattern
///
/// **Characterization**
/// - The retired `pattern_completeness` invariant, store-side: a stamp
///   whose (row, col) is missing from the declared pattern is silently
///   dropped at assembly time, which can render the matrix singular. The
///   pattern the solver initializes from must cover every position the
///   families actually stamp. This is the store-level guard for the whole
///   surface (constant + nonlinear + time-variant), replacing the retired
///   per-element bundle test.
///
/// Tags: [invariant,models,pattern]
#[test]
fn every_stamped_position_is_declared_in_the_pattern() {
    let be = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-3);

    // Part 1: the 21-family parsed deck.
    let deck = "V1 1 0 5\nR1 1 2 1k\nR2 2 0 2k\nD1 2 0 DMOD\nM1 2 1 0 0 MMOD\nQ1 2 1 0 QMOD\nJ1 2 1 0 JMOD\nS1 2 0 1 0 SMOD\nW1 2 0 V1 WMOD\nC1 1 0 100n\nL1 2 0 1u\nVS 1 0 SIN 1 2 1k\nVST 2 0 STEP 0 5 1e-3\nVP 1 0 PULSE 0 3 0 1n 1n 2n 5n\nI1 2 0 1m\nIS 1 0 SIN 1m 2m 1k\nIST 2 0 STEP 0 5m 1e-3\nIP 1 0 PULSE 0 3m 0 1n 1n 2n 5n\nE1 2 0 1 0 10\nG1 2 0 1 0 1m\nF1 2 0 V1 10\nH1 2 0 V1 10\n.model DMOD D (is=1e-14 n=1)\n.model MMOD NMOS (level=1 vto=1 kp=1m)\n.model QMOD NPN (bf=100 is=1e-16)\n.model JMOD NJF (beta=1e-3 vto=-2)\n.model SMOD SW (ron=1 roff=1meg vt=1)\n.model WMOD CSW (ron=1 roff=1meg it=0.1)\n.op\n";
    let sim = parse_deck(deck);
    let store = &sim.store;
    let n_vars = sim.variables.len();
    let x_vec = vec![0.0; n_vars];
    let previous = vec![0.0; n_vars];
    let vt = 0.025;

    let mut actual: Vec<(usize, usize)> = Vec::new();
    let mut buf_triplets = Vec::new();
    let mut buf_pairs = Vec::new();

    store.resistors.constant_triplets(&mut buf_triplets);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();

    store.diodes.nonlinear_stamps(
        &x_vec,
        vt,
        &be,
        &previous,
        &mut buf_triplets,
        &mut buf_pairs,
    );
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();
    buf_pairs.clear();

    store.mosfets.nonlinear_stamps(
        &x_vec,
        vt,
        &be,
        &previous,
        &mut buf_triplets,
        &mut buf_pairs,
    );
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();
    buf_pairs.clear();

    store.bjt0s.nonlinear_stamps(
        &x_vec,
        vt,
        &be,
        &previous,
        &mut buf_triplets,
        &mut buf_pairs,
    );
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();
    buf_pairs.clear();

    store.jfets.nonlinear_stamps(
        &x_vec,
        vt,
        &be,
        &previous,
        &mut buf_triplets,
        &mut buf_pairs,
    );
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();
    buf_pairs.clear();

    store
        .sws
        .nonlinear_stamps(&x_vec, &mut buf_triplets, &mut buf_pairs);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();
    buf_pairs.clear();

    store
        .csws
        .nonlinear_stamps(&x_vec, &mut buf_triplets, &mut buf_pairs);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();
    buf_pairs.clear();

    store
        .capacitors
        .time_variant_stamps(&be, &mut buf_triplets, &mut buf_pairs);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();
    buf_pairs.clear();

    store
        .inductors
        .time_variant_stamps(&be, &mut buf_triplets, &mut buf_pairs);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();
    buf_pairs.clear();

    store.vsources.constant_triplets(&mut buf_triplets);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();

    store.vsource_sins.constant_triplets(&mut buf_triplets);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();

    store.vsource_steps.constant_triplets(&mut buf_triplets);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();

    store.vsource_pulses.constant_triplets(&mut buf_triplets);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();

    store.vcvss.constant_triplets(&mut buf_triplets);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();

    store.vccss.constant_triplets(&mut buf_triplets);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();

    store.cccss.constant_triplets(&mut buf_triplets);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();

    store.ccvss.constant_triplets(&mut buf_triplets);
    actual.extend(positions_of(&buf_triplets));
    buf_triplets.clear();

    assert!(
        !actual.is_empty(),
        "the deck must produce stamp positions to test"
    );
    assert_pattern_covers("21-family deck", store, &actual);

    // Part 2: the families the SPICE grammar cannot express - gain,
    // summer, integrator, BJT1 and the coupled pair - built from bundles.
    let elements = [
        Element::Inductor(InductorBundle::new(
            Arc::from("L1"),
            Some(var("1", 0)),
            Some(var("2", 1)),
            1e-3,
        )),
        Element::Inductor(InductorBundle::new(
            Arc::from("L2"),
            Some(var("3", 2)),
            Some(var("4", 3)),
            1e-3,
        )),
        Element::CoupledInductors(CoupledInductorsBundle::new(
            Arc::from("K1"),
            Arc::from("L1"),
            Arc::from("L2"),
            0.9,
        )),
        Element::Gain(GainBundle::new(
            Arc::from("A1"),
            Some(var("5", 4)),
            Some(var("6", 5)),
            2.0,
        )),
        Element::Summer(SummerBundle::new(
            Arc::from("SUM"),
            vec![var("7", 6), var("8", 7)],
            Some(var("9", 8)),
            Some(vec![1.0, 2.0]),
        )),
        Element::Integrator(IntegratorBundle::new(
            Arc::from("U1"),
            Some(var("10", 9)),
            Some(var("11", 10)),
            100.0,
            0.0,
        )),
        Element::Bjt1(Bjt1Bundle::new(
            Arc::from("Q2"),
            Some(var("1", 0)),
            Some(var("2", 1)),
            None,
            None,
            None,
        )),
    ];
    let store2 = Elements::from_elements(&elements);

    let mut actual2: Vec<(usize, usize)> = Vec::new();
    let mut t2 = Vec::new();
    let mut p2 = Vec::new();

    store2.inductors.time_variant_stamps(&be, &mut t2, &mut p2);
    actual2.extend(positions_of(&t2));
    t2.clear();
    p2.clear();

    store2
        .coupled_inductors
        .time_variant_stamps(&be, &mut t2, &mut p2);
    actual2.extend(positions_of(&t2));
    t2.clear();
    p2.clear();

    store2.gains.constant_triplets(&mut t2);
    actual2.extend(positions_of(&t2));
    t2.clear();

    store2.summers.constant_triplets(&mut t2);
    actual2.extend(positions_of(&t2));
    t2.clear();

    store2.integrators.time_variant_triplets(&be, &mut t2);
    actual2.extend(positions_of(&t2));
    t2.clear();

    store2
        .bjt1s
        .nonlinear_stamps(&[0.0; 11], vt, &be, &[0.0; 11], &mut t2, &mut p2);
    actual2.extend(positions_of(&t2));

    assert!(
        !actual2.is_empty(),
        "the extra store must produce stamp positions to test"
    );
    assert_pattern_covers("extra families", &store2, &actual2);
}

/// MOSFET AC Constant Stamps Pin The Hand-Derived Small-Signal Values
///
/// **Given** an NMOS (KP = 1e-3, VTO = 1.0, LAMBDA = 0.02) with
/// gate/drain/source/bulk on variables 0-3, biased at V_GS = 2.5, V_DS =
/// 3.0 with the body tied to the source (V_BS = 0, as the store assumes)
/// **When** it is linearized and its AC constant triplets are emitted
/// **Then** they stamp the Shichman-Hodges small-signal model with
/// hand-computed values: V_OV = V_GS - VTO = 1.5, CLM = 1 + LAMBDA*V_DS =
/// 1.06, I_D = KP/2 * V_OV^2 * CLM = 1.1925e-3, g_m = 2*I_D/V_OV =
/// 1.59e-3, g_ds = LAMBDA*I_D = 2.385e-5 - the g_ds conductance across
/// drain-source plus the g_m VCCS sensing gate-source and driving
/// drain-source, in the exact 4+4 pattern, all purely real
///
/// **Characterization**
/// - The textbook saturation small-signal (g_m = 2*I_D/V_OV, g_ds =
///   LAMBDA*I_D) at a fixed bias, hand-computed; store-direct. Closes the
///   MOS half of the criterion-2 AC value gap with independently derived
///   values (never store output). The reactive j*omega*C susceptances stay
///   with the structural non-emptiness pin.
///
/// Tags: [contract,models]
#[test]
fn mos_ac_stamps_pin_the_small_signal_values() {
    let mos = Element::Mos0(Mos0Bundle::new(
        Arc::from("M1"),
        Some(var("1", 0)),
        Some(var("2", 1)),
        Some(var("3", 2)),
        Some(var("4", 3)),
        Some(Mos0Options {
            kp: 1e-3,
            vt0: 1.0,
            lambda: Some(0.02),
            ..Default::default()
        }),
    ));
    let mut store = Elements::from_elements(&[mos]);
    let mut op_voltages = vec![0.0; 4];
    op_voltages[0] = 2.5; // gate
    op_voltages[1] = 3.0; // drain
    // source (idx 2) and bulk (idx 3) stay at ground -> V_BS = 0
    store.extract_ac_modes(&op_voltages, &[], 300.0);

    // Hand-derived Shichman-Hodges small-signal at this bias point:
    //   V_OV = 2.5 - 1.0 = 1.5;   CLM = 1 + 0.02 * 3.0 = 1.06
    //   I_D = (1e-3 / 2) * 1.5^2 * 1.06 = 1.1925e-3
    //   g_m = 2 * I_D / V_OV = 1.59e-3;   g_ds = LAMBDA * I_D = 2.385e-5
    let gm = 1.59e-3;
    let gds = 2.385e-5;

    let mut constant = Vec::new();
    store.mosfets.ac_constant_triplets(&mut constant);
    assert_eq!(constant.len(), 8, "g_ds (4 entries) + g_m VCCS (4)");

    // Stamp order: the g_ds conductance block, then the g_m VCCS block.
    let expected: [(usize, usize, f64); 8] = [
        (1, 1, gds),
        (2, 2, gds),
        (1, 2, -gds),
        (2, 1, -gds),
        (1, 0, gm),
        (1, 2, -gm),
        (2, 0, -gm),
        (2, 2, gm),
    ];
    constant.iter().zip(expected).for_each(|(entry, exp)| {
        let (r, c, y) = entry;
        let (er, ec, ev) = exp;
        assert_eq!((*r, *c), (er, ec), "stamp position");
        assert!(
            y.im.abs() < 1e-18,
            "the AC constant stamp must be real, got {y:?}"
        );
        assert!(
            (y.re - ev).abs() <= 1e-9 * ev.abs(),
            "at ({er}, {ec}): expected {ev}, got {y:?}"
        );
    });
}

/// JFET AC Constant Stamps Pin The Hand-Derived Small-Signal Values
///
/// **Given** an NJFET (BETA = 1e-4, VTO = -2.0, LAMBDA = 0.02) with
/// drain/gate/source on variables 0-2, biased at V_GS = -1.0 (gate junction
/// reverse-biased) and V_DS = 3.0 (saturation, since V_DS >= V_OV = 1.0)
/// **When** it is linearized and its AC constant triplets are emitted
/// **Then** the channel stamps the hand-computed Shichman-Hodges values
/// g_m = BETA * V_OV * CLM = 1.06e-4 and g_ds = LAMBDA * I_base = 1e-6
/// (I_base = BETA/2 * V_OV^2 = 5e-5, CLM = 1 + LAMBDA*V_DS = 1.06), while
/// the reverse-biased gate junctions contribute only ~1e-30 conductances
///
/// **Characterization**
/// - The textbook JFET saturation small-signal at a fixed bias,
///   hand-computed; store-direct. Closes the JFET half of the criterion-2
///   AC value gap. The negligible gate-junction conductances are filtered
///   out; the reactive j*omega*C gate susceptances stay with the structural
///   pin.
///
/// Tags: [contract,models]
#[test]
fn jfet_ac_stamps_pin_the_small_signal_values() {
    let jfet = Element::Jfet0(Jfet0Bundle {
        name: Arc::from("J1"),
        drain: Some(var("1", 0)),
        gate: Some(var("2", 1)),
        source: Some(var("3", 2)),
        model_name: None,
        options: JfetOptions {
            beta: 1e-4,
            vto: -2.0,
            lambda: 0.02,
            ..Default::default()
        },
        channel: ChannelType::NChannel,
        ac_mode: None,
    });
    let mut store = Elements::from_elements(&[jfet]);
    let mut op_voltages = vec![0.0; 3];
    op_voltages[0] = 3.0; // drain
    op_voltages[1] = -1.0; // gate (reverse-biased junction)
    // source (idx 2) at ground
    store.extract_ac_modes(&op_voltages, &[], 300.0);

    // Hand-derived Shichman-Hodges JFET small-signal (reverse-biased gate,
    // saturation):
    //   V_OV = V_GS - VTO = -1 - (-2) = 1.0;   CLM = 1 + 0.02 * 3.0 = 1.06
    //   I_base = BETA/2 * V_OV^2 = 5e-5
    //   g_m = BETA * V_OV * CLM = 1.06e-4;   g_ds = LAMBDA * I_base = 1e-6
    let gm = 1.06e-4;
    let gds = 1e-6;

    let mut constant = Vec::new();
    store.jfets.ac_constant_triplets(&mut constant);
    // The reverse-biased gate junctions stamp ~1e-30 conductances; drop them
    // so the channel entries (g_ds + g_m) stand alone.
    let significant: Vec<(usize, usize, ComplexNumeric)> = constant
        .iter()
        .copied()
        .filter(|entry| entry.2.re.abs() > 1e-15)
        .collect();
    assert_eq!(significant.len(), 8, "g_ds (4) + g_m VCCS (4)");

    // Stamp order: the g_ds conductance block (drain-source), then the g_m
    // VCCS block. drain=0, gate=1, source=2.
    let expected: [(usize, usize, f64); 8] = [
        (0, 0, gds),
        (2, 2, gds),
        (0, 2, -gds),
        (2, 0, -gds),
        (0, 1, gm),
        (0, 2, -gm),
        (2, 1, -gm),
        (2, 2, gm),
    ];
    significant.iter().zip(expected).for_each(|(entry, exp)| {
        let (r, c, y) = entry;
        let (er, ec, ev) = exp;
        assert_eq!((*r, *c), (er, ec), "stamp position");
        assert!(
            y.im.abs() < 1e-18,
            "the AC constant stamp must be real, got {y:?}"
        );
        assert!(
            (y.re - ev).abs() <= 1e-9 * ev.abs(),
            "at ({er}, {ec}): expected {ev}, got {y:?}"
        );
    });
}

/// The (row, col) positions of a triplet list.
fn positions_of(triplets: &[(usize, usize, Numeric)]) -> Vec<(usize, usize)> {
    triplets.iter().map(|&(r, c, _)| (r, c)).collect()
}

/// Assert every actual position is declared in the store's real pattern.
fn assert_pattern_covers(label: &str, store: &Elements, actual: &[(usize, usize)]) {
    let mut real = Vec::new();
    let mut cplx = Vec::new();
    store.stamp_patterns(&mut real, &mut cplx);
    let declared: std::collections::HashSet<(usize, usize)> = real.into_iter().collect();
    actual.iter().for_each(|&(r, c)| {
        assert!(
            declared.contains(&(r, c)),
            "{label}: stamp at ({r}, {c}) is missing from the declared pattern - \
             a pattern-based solver would drop this entry"
        );
    });
}
