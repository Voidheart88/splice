//! Store tests: the per-family SoA device store.

use std::sync::Arc;

use crate::models::bjt::{Bjt1Bundle, Bjt1Options, TransistorType};
use crate::models::switch::{CswBundle, SwitchOptions};
use crate::models::{
    Element, Elements, GainBundle, IntegratorBundle, SummerBundle, Unit, Variable,
};
use crate::sim::integration::CompanionCoeffs;
use crate::sim::options::IntegrationMethodEnum;
use crate::spot::Numeric;

/// Resistor Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with resistors in different connection states (two
/// nodes, node0 grounded) collected into the store
/// **When** the family emits its constant triplets
/// **Then** they are exactly the bundles' `triples()`, concatenated in
/// family order.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path:
///   same entries, same per-element order.
///
/// Tags: [contract,models]
#[test]
fn resistor_store_stamps_match_bundle_stamps() {
    let deck = "\
V1 1 0 5
R1 1 2 1k
R2 2 0 2k
.op
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));
    let mut triplets = Vec::new();
    store.resistors.constant_triplets(&mut triplets);

    let expected: Vec<_> = simulation
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Resistor(resistor) => Some(resistor.triples().as_slice().to_vec()),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(triplets, expected, "store stamps must match bundle stamps");
}

/// Store Collection Picks Only The Migrated Families
///
/// **Given** a mixed element slice (resistors, a diode, a MOSFET, a BJT, a
/// JFET, two switches, three voltage and three current waveform sources, a
/// plain current source, four controlled sources, a capacitor, an
/// inductor, a plain source)
/// **When** the store is collected from it
/// **Then** the migrated families enter their family arrays in deck order
/// (the plain voltage source included - its sweep-mutated value lives in
/// the store).
///
/// Tags: [contract,models]
#[test]
fn store_collection_picks_only_migrated_families() {
    let deck = "\
V1 1 0 5
R1 1 2 1k
R2 2 0 2k
D1 2 0 DMOD
M1 2 1 0 0 MMOD
Q1 2 1 0 QMOD
J1 2 1 0 JMOD
S1 2 0 1 0 SMOD
W1 2 0 V1 WMOD
C1 1 0 100n
L1 2 0 1u
VS 1 0 SIN 1 2 1k
VST 2 0 STEP 0 5 1e-3
VP 1 0 PULSE 0 3 0 1n 1n 2n 5n
I1 2 0 1m
IS 1 0 SIN 1m 2m 1k
IST 2 0 STEP 0 5m 1e-3
IP 1 0 PULSE 0 3m 0 1n 1n 2n 5n
E1 2 0 1 0 10
G1 2 0 1 0 1m
F1 2 0 V1 10
H1 2 0 V1 10
.model DMOD D (is=1e-14 n=1)
.model MMOD NMOS (level=1 vto=1 kp=1m)
.model QMOD NPN (bf=100 is=1e-16)
.model JMOD NJF (beta=1e-3 vto=-2)
.model SMOD SW (ron=1 roff=1meg vt=1)
.model WMOD SW (ron=1 roff=1meg it=0.1)
.op
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));
    let mut triplets = Vec::new();
    store.resistors.constant_triplets(&mut triplets);
    // R1 (1 kOhm, 4 triplets) first, then R2 (2 kOhm, 1 diagonal) - deck order.
    assert_eq!(
        triplets.len(),
        5,
        "only the resistors migrate, in deck order"
    );
    assert_eq!(triplets.first().map(|(_, _, value)| *value), Some(1e-3));
    assert_eq!(triplets.last().map(|(_, _, value)| *value), Some(5e-4));

    // The diode also migrates: exactly one device, cathode grounded, so one
    // diagonal triplet and one history pair (stamp counts are value-
    // independent).
    let x_vec: Vec<Numeric> = (0..simulation.variables.len())
        .map(|idx| 0.1f64.mul_add(-(idx as f64), 0.6))
        .collect();
    let previous: Vec<Numeric> = vec![0.0; simulation.variables.len()];
    let mut diode_triplets = Vec::new();
    let mut diode_pairs = Vec::new();
    store.diodes.nonlinear_stamps(
        &x_vec,
        25.9e-3,
        &CompanionCoeffs::dc(),
        &previous,
        &mut diode_triplets,
        &mut diode_pairs,
    );
    assert_eq!(
        diode_triplets.len(),
        1,
        "the single diode enters the diode family"
    );
    assert_eq!(diode_pairs.len(), 1);

    // The MOSFET also migrates: one device with gate+drain on nodes and
    // source+bulk grounded stamps 2 triplets and 2 pairs in DC (the stamp
    // counts depend only on the present terminals).
    let mut mos_triplets = Vec::new();
    let mut mos_pairs = Vec::new();
    store.mosfets.nonlinear_stamps(
        &x_vec,
        25.9e-3,
        &CompanionCoeffs::dc(),
        &previous,
        &mut mos_triplets,
        &mut mos_pairs,
    );
    assert_eq!(
        mos_triplets.len(),
        2,
        "the single MOSFET enters the MOSFET family"
    );
    assert_eq!(mos_pairs.len(), 2);

    // The BJT also migrates: one device with base+collector on nodes and
    // the emitter grounded stamps 4 triplets (the present-terminal cross
    // product) and 2 pairs in DC.
    let mut bjt_triplets = Vec::new();
    let mut bjt_pairs = Vec::new();
    store.bjt0s.nonlinear_stamps(
        &x_vec,
        25.9e-3,
        &previous,
        &mut bjt_triplets,
        &mut bjt_pairs,
    );
    assert_eq!(
        bjt_triplets.len(),
        4,
        "the single BJT enters the BJT family"
    );
    assert_eq!(bjt_pairs.len(), 2);

    // The JFET also migrates: one device with drain+gate on nodes and the
    // source grounded stamps 4 triplets (the drain/gate block) and 2 pairs.
    let mut jfet_triplets = Vec::new();
    let mut jfet_pairs = Vec::new();
    store.jfets.nonlinear_stamps(
        &x_vec,
        25.9e-3,
        &previous,
        &mut jfet_triplets,
        &mut jfet_pairs,
    );
    assert_eq!(
        jfet_triplets.len(),
        4,
        "the single JFET enters the JFET family"
    );
    assert_eq!(jfet_pairs.len(), 2);

    // Both switch kinds also migrate: one device each, node2 grounded, so
    // one diagonal triplet and one zero pair apiece.
    let mut sw_triplets = Vec::new();
    let mut sw_pairs = Vec::new();
    store
        .sws
        .nonlinear_stamps(&x_vec, &mut sw_triplets, &mut sw_pairs);
    assert_eq!(sw_triplets.len(), 1, "the single Sw enters the Sw family");
    assert_eq!(sw_pairs.len(), 1);

    let mut csw_triplets = Vec::new();
    let mut csw_pairs = Vec::new();
    store
        .csws
        .nonlinear_stamps(&x_vec, &mut csw_triplets, &mut csw_pairs);
    assert_eq!(
        csw_triplets.len(),
        1,
        "the single Csw enters the Csw family"
    );
    assert_eq!(csw_pairs.len(), 1);

    // The waveform sources also migrate: each has one device with node1
    // grounded, so 2 branch-row triplets and 1 pair apiece.
    let mut sin_triplets = Vec::new();
    store.vsource_sins.constant_triplets(&mut sin_triplets);
    let mut sin_pairs = Vec::new();
    store.vsource_sins.time_variant_pairs(None, &mut sin_pairs);
    assert_eq!(
        sin_triplets.len(),
        2,
        "the single sinusoidal source enters its family"
    );
    assert_eq!(sin_pairs.len(), 1);

    let mut step_triplets = Vec::new();
    store.vsource_steps.constant_triplets(&mut step_triplets);
    let mut step_pairs = Vec::new();
    store
        .vsource_steps
        .time_variant_pairs(None, &mut step_pairs);
    assert_eq!(
        step_triplets.len(),
        2,
        "the single step source enters its family"
    );
    assert_eq!(step_pairs.len(), 1);

    let mut pulse_triplets = Vec::new();
    store.vsource_pulses.constant_triplets(&mut pulse_triplets);
    let mut pulse_pairs = Vec::new();
    store
        .vsource_pulses
        .time_variant_pairs(None, &mut pulse_pairs);
    assert_eq!(
        pulse_triplets.len(),
        2,
        "the single pulse source enters its family"
    );
    assert_eq!(pulse_pairs.len(), 1);

    // The current sources also migrate: each has one device with node1
    // grounded, so one pair apiece (the constant pair for the plain
    // source, the DC-offset pair for the waveform sources).
    let mut isource_pairs_buf = Vec::new();
    store.isources.constant_pairs(&mut isource_pairs_buf);
    assert_eq!(
        isource_pairs_buf.len(),
        1,
        "the single current source enters its family"
    );

    let mut isin_pairs = Vec::new();
    store.isource_sins.time_variant_pairs(None, &mut isin_pairs);
    assert_eq!(
        isin_pairs.len(),
        1,
        "the sinusoidal current source migrates"
    );

    let mut istep_pairs = Vec::new();
    store
        .isource_steps
        .time_variant_pairs(None, &mut istep_pairs);
    assert_eq!(istep_pairs.len(), 1, "the step current source migrates");

    let mut ipulse_pairs = Vec::new();
    store
        .isource_pulses
        .time_variant_pairs(None, &mut ipulse_pairs);
    assert_eq!(ipulse_pairs.len(), 1, "the pulse current source migrates");

    // The controlled sources also migrate. E1/H1 stamp 3 triplets (the
    // negative output node is grounded), G1/F1 stamp 1 each.
    let mut vcvts = Vec::new();
    store.vcvss.constant_triplets(&mut vcvts);
    assert_eq!(vcvts.len(), 3, "the VCVS enters its family");

    let mut vccss = Vec::new();
    store.vccss.constant_triplets(&mut vccss);
    assert_eq!(vccss.len(), 1, "the VCCS enters its family");

    let mut cccss = Vec::new();
    store.cccss.constant_triplets(&mut cccss);
    assert_eq!(cccss.len(), 1, "the CCCS enters its family");

    let mut ccvss = Vec::new();
    store.ccvss.constant_triplets(&mut ccvss);
    assert_eq!(ccvss.len(), 3, "the CCVS enters its family");

    // The plain voltage source also migrates (the sweep-mutated value
    // lives in the store): V1 has node1 grounded, so 2 branch-row triplets
    // and 1 value pair.
    let mut vsources = Vec::new();
    store.vsources.constant_triplets(&mut vsources);
    let mut vsource_pairs = Vec::new();
    store.vsources.constant_pairs(&mut vsource_pairs);
    assert_eq!(vsources.len(), 2, "the plain source enters its family");
    assert_eq!(vsource_pairs.len(), 1);

    // The standalone reactive families also migrate: C1/L1 have node1
    // grounded, so one companion entry each (the values pin nothing here -
    // the equivalence tests do).
    let mut cap_triplets = Vec::new();
    let mut cap_pairs = Vec::new();
    store
        .capacitors
        .time_variant_stamps(&CompanionCoeffs::dc(), &mut cap_triplets, &mut cap_pairs);
    assert_eq!(cap_triplets.len(), 1, "the capacitor enters its family");
    assert_eq!(cap_pairs.len(), 1);

    let mut ind_triplets = Vec::new();
    let mut ind_pairs = Vec::new();
    store
        .inductors
        .time_variant_stamps(&CompanionCoeffs::dc(), &mut ind_triplets, &mut ind_pairs);
    assert_eq!(ind_triplets.len(), 1, "the inductor enters its family");
    assert_eq!(ind_pairs.len(), 1);
}

/// Diode Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with diodes in different connection states (two nodes,
/// cathode grounded) collected into the store
/// **When** the family and the bundles each emit their nonlinear stamps,
/// in DC and in a transient regime with junction capacitance
/// **Then** the entries are exactly equal, concatenated in family order.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path:
///   same entries, same per-element order, for both coefficient regimes.
///   The distinct node voltages catch any NodeRef index round-trip error.
///
/// Tags: [contract,models]
#[test]
fn diode_store_stamps_match_bundle_stamps() {
    let deck = "\
V1 1 0 5
R1 1 2 1k
D1 2 3 DMOD
D2 3 0 DMOD
.model DMOD D (is=1e-14 n=1 isr=1e-12 nr=2 cjo=2e-12 bv=100 ibv=1e-11)
.op
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    // Nodes 1, 2, 3 plus the V1 branch current.
    assert_eq!(simulation.variables.len(), 4);
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    // Distinct node voltages: any NodeRef index round-trip error changes the
    // evaluated stamps.
    let x_vec: Vec<Numeric> = (0..simulation.variables.len())
        .map(|idx| 0.15f64.mul_add(idx as f64, 0.1))
        .collect();
    let previous: Vec<Numeric> = (0..simulation.variables.len())
        .map(|idx| 0.05 * idx as f64)
        .collect();
    let vt: Numeric = 25.9e-3;
    let regimes = [
        CompanionCoeffs::dc(),
        CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-6),
    ];
    regimes.iter().for_each(|coeffs| {
        let mut triplets = Vec::new();
        let mut pairs = Vec::new();
        store
            .diodes
            .nonlinear_stamps(&x_vec, vt, coeffs, &previous, &mut triplets, &mut pairs);

        let mut expected_triplets = Vec::new();
        let mut expected_pairs = Vec::new();
        simulation.elements.iter().for_each(|element| {
            if let Element::Diode(diode) = element {
                let (triple, pair) = diode.nonlinear_stamps(&x_vec, vt, coeffs, &previous);
                expected_triplets.extend_from_slice(triple.as_slice());
                expected_pairs.extend_from_slice(pair.as_slice());
            }
        });

        assert_eq!(triplets, expected_triplets, "store vs bundle triplets");
        assert_eq!(pairs, expected_pairs, "store vs bundle pairs");
    });
}

/// MOSFET Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with MOSFETs in different terminal configurations
/// (bulk grounded, bulk tied to source, LEVEL 1 and LEVEL 2) collected into
/// the store
/// **When** the family and the bundles each emit their nonlinear stamps, in
/// DC and in a transient regime with junction capacitances
/// **Then** the entries are exactly equal, concatenated in family order.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path:
///   same entries, same per-element order, for both coefficient regimes.
///   The distinct node voltages catch any NodeRef index round-trip error.
///
/// Tags: [contract,models]
#[test]
fn mos0_store_stamps_match_bundle_stamps() {
    let deck = "\
VDD vdd 0 10
VIN in 0 5
RG in g 1meg
RD vdd d 2.2k
M1 d g s 0 NMOS
M2 d g s s PMOD2
.model NMOS NMOS (LEVEL=1 VTO=1 KP=1m LAMBDA=0.01 IS=1e-14 CBD=1p CBS=1p)
.model PMOD2 NMOS (LEVEL=2 VTO=1 KP=1m GAMMA=0.5 PHI=0.7)
.op
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    // Distinct node voltages: any NodeRef index round-trip error changes the
    // evaluated stamps.
    let x_vec: Vec<Numeric> = (0..simulation.variables.len())
        .map(|idx| 0.15f64.mul_add(idx as f64, 0.1))
        .collect();
    let previous: Vec<Numeric> = (0..simulation.variables.len())
        .map(|idx| 0.05f64.mul_add(idx as f64, 0.02))
        .collect();
    let vt: Numeric = 25.9e-3;
    let regimes = [
        CompanionCoeffs::dc(),
        CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-6),
    ];
    regimes.iter().for_each(|coeffs| {
        let mut triplets = Vec::new();
        let mut pairs = Vec::new();
        store
            .mosfets
            .nonlinear_stamps(&x_vec, vt, coeffs, &previous, &mut triplets, &mut pairs);

        let mut expected_triplets = Vec::new();
        let mut expected_pairs = Vec::new();
        simulation.elements.iter().for_each(|element| {
            if let Element::Mos0(mosfet) = element {
                let (triple, pair) = mosfet.nonlinear_stamps(&x_vec, vt, coeffs, &previous);
                expected_triplets.extend_from_slice(triple.as_slice());
                expected_pairs.extend_from_slice(pair.as_slice());
            }
        });

        assert!(
            !expected_triplets.is_empty(),
            "the MOSFETs stamp in both regimes"
        );
        assert_eq!(triplets, expected_triplets, "store vs bundle triplets");
        assert_eq!(pairs, expected_pairs, "store vs bundle pairs");
    });
}

/// BJT Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with BJTs in different terminal configurations (all
/// three terminals on nodes with leakage diodes, emitter grounded) and both
/// transistor polarities, collected into the store
/// **When** the family and the bundles each emit their nonlinear stamps, in
/// DC and in a transient regime
/// **Then** the entries are exactly equal, concatenated in family order.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path:
///   same entries, same per-element order, for both coefficient regimes
///   (the BJT0 Newton stamps ignore the companion coefficients, so both
///   regimes agree - the equivalence still pins the store wiring).
///   The distinct node voltages catch any NodeRef index round-trip error.
///
/// Tags: [contract,models]
#[test]
fn bjt0_store_stamps_match_bundle_stamps() {
    let deck = "\
V1 b 0 2
V2 c 0 10
Q1 c b e QMOD
Q2 c b 0 QPNP
.model QMOD NPN (bf=100 is=1e-16 ise=1e-15 isc=1e-16)
.model QPNP PNP (bf=50 is=1e-16)
.op
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    // Nodes b, c, e plus the V1/V2 branch currents.
    assert_eq!(simulation.variables.len(), 5);
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    // Distinct node voltages: any NodeRef index round-trip error changes the
    // evaluated stamps. The previous iterate differs from `x_vec` so the
    // pnjlim limiting engages.
    let x_vec: Vec<Numeric> = (0..simulation.variables.len())
        .map(|idx| 0.15f64.mul_add(idx as f64, 0.1))
        .collect();
    let previous: Vec<Numeric> = (0..simulation.variables.len())
        .map(|idx| 0.07f64.mul_add(idx as f64, 0.02))
        .collect();
    let vt: Numeric = 25.9e-3;
    let regimes = [
        CompanionCoeffs::dc(),
        CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-6),
    ];
    regimes.iter().for_each(|coeffs| {
        let mut triplets = Vec::new();
        let mut pairs = Vec::new();
        store
            .bjt0s
            .nonlinear_stamps(&x_vec, vt, &previous, &mut triplets, &mut pairs);

        let mut expected_triplets = Vec::new();
        let mut expected_pairs = Vec::new();
        simulation.elements.iter().for_each(|element| {
            if let Element::Bjt0(bjt) = element {
                let (triple, pair) = bjt.nonlinear_stamps(&x_vec, vt, coeffs, &previous);
                expected_triplets.extend_from_slice(triple.as_slice());
                expected_pairs.extend_from_slice(pair.as_slice());
            }
        });

        assert!(
            !expected_triplets.is_empty(),
            "the BJTs stamp in both regimes"
        );
        assert_eq!(triplets, expected_triplets, "store vs bundle triplets");
        assert_eq!(pairs, expected_pairs, "store vs bundle pairs");
    });
}

/// BJT1 Store Stamps Match The Bundle Stamps
///
/// **Given** hand-built Gummel-Poon bundles (the spice frontend produces
/// Bjt0; Bjt1 arrives via the serde/network path) - an all-terminal NPN
/// with leakage diodes and an emitter-grounded PNP
/// **When** the family and the bundles each emit their nonlinear stamps,
/// in DC and in a transient regime
/// **Then** the entries are exactly equal, concatenated in family order.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path for
///   the second BJT model, including the collection from a hand-built
///   element slice. The BJT1 Newton stamps ignore the companion
///   coefficients, so both regimes agree - the equivalence still pins the
///   store wiring. The distinct node voltages catch any NodeRef index
///   round-trip error.
///
/// Tags: [contract,models]
#[test]
fn bjt1_store_stamps_match_bundle_stamps() {
    let npn = Bjt1Bundle::new(
        Arc::from("Q1"),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("C"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("E"), Unit::Volt, 2)),
        Some(Bjt1Options {
            ise: Some(1e-15),
            ..Bjt1Options::default()
        }),
    );
    let pnp = Bjt1Bundle::new(
        Arc::from("Q2"),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 3)),
        None,
        Some(Variable::new(Arc::from("E"), Unit::Volt, 1)),
        Some(Bjt1Options {
            transistor_type: TransistorType::Pnp,
            ..Bjt1Options::default()
        }),
    );
    let elements = [Element::Bjt1(npn), Element::Bjt1(pnp)];
    let mut store = Elements::default();
    elements
        .iter()
        .for_each(|element| store.push_element(element));

    // Distinct node voltages: any NodeRef index round-trip error changes the
    // evaluated stamps. The previous iterate differs from `x_vec` so the
    // pnjlim limiting engages.
    let x_vec: Vec<Numeric> = (0..4).map(|idx| 0.15f64.mul_add(idx as f64, 0.1)).collect();
    let previous: Vec<Numeric> = (0..4)
        .map(|idx| 0.07f64.mul_add(idx as f64, 0.02))
        .collect();
    let vt: Numeric = 25.9e-3;
    let regimes = [
        CompanionCoeffs::dc(),
        CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-6),
    ];
    regimes.iter().for_each(|coeffs| {
        let mut triplets = Vec::new();
        let mut pairs = Vec::new();
        store
            .bjt1s
            .nonlinear_stamps(&x_vec, vt, &previous, &mut triplets, &mut pairs);

        let mut expected_triplets = Vec::new();
        let mut expected_pairs = Vec::new();
        elements.iter().for_each(|element| {
            if let Element::Bjt1(bjt) = element {
                let (triple, pair) = bjt.nonlinear_stamps(&x_vec, vt, coeffs, &previous);
                expected_triplets.extend_from_slice(triple.as_slice());
                expected_pairs.extend_from_slice(pair.as_slice());
            }
        });

        assert!(
            !expected_triplets.is_empty(),
            "the BJTs stamp in both regimes"
        );
        assert_eq!(triplets, expected_triplets, "store vs bundle triplets");
        assert_eq!(pairs, expected_pairs, "store vs bundle pairs");
    });
}

/// JFET Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with JFETs in different terminal configurations
/// (source on a node, source grounded) and both channel polarities,
/// collected into the store
/// **When** the family and the bundles each emit their nonlinear stamps, in
/// DC and in a transient regime
/// **Then** the entries are exactly equal, concatenated in family order.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path:
///   same entries, same per-element order, for both coefficient regimes
///   (the JFET0 Newton stamps ignore the companion coefficients, so both
///   regimes agree - the equivalence still pins the store wiring).
///   The distinct node voltages catch any NodeRef index round-trip error.
///
/// Tags: [contract,models]
#[test]
fn jfet0_store_stamps_match_bundle_stamps() {
    let deck = "\
VDD d 0 10
VGG g 0 -3
RS s 0 1k
J1 d g s JMOD
J2 d g 0 JMOD2
.model JMOD NJF (beta=1e-3 vto=-2)
.model JMOD2 PJF (beta=5e-4 vto=2)
.op
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    // Nodes d, g, s plus the VDD/VGG branch currents.
    assert_eq!(simulation.variables.len(), 5);
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    // Distinct node voltages: any NodeRef index round-trip error changes the
    // evaluated stamps. The previous iterate differs from `x_vec` so the
    // pnjlim limiting engages.
    let x_vec: Vec<Numeric> = (0..simulation.variables.len())
        .map(|idx| 0.15f64.mul_add(idx as f64, 0.1))
        .collect();
    let previous: Vec<Numeric> = (0..simulation.variables.len())
        .map(|idx| 0.07f64.mul_add(idx as f64, 0.02))
        .collect();
    let vt: Numeric = 25.9e-3;
    let regimes = [
        CompanionCoeffs::dc(),
        CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-6),
    ];
    regimes.iter().for_each(|coeffs| {
        let mut triplets = Vec::new();
        let mut pairs = Vec::new();
        store
            .jfets
            .nonlinear_stamps(&x_vec, vt, &previous, &mut triplets, &mut pairs);

        let mut expected_triplets = Vec::new();
        let mut expected_pairs = Vec::new();
        simulation.elements.iter().for_each(|element| {
            if let Element::Jfet0(jfet) = element {
                let (triple, pair) = jfet.nonlinear_stamps(&x_vec, vt, coeffs, &previous);
                expected_triplets.extend_from_slice(triple.as_slice());
                expected_pairs.extend_from_slice(pair.as_slice());
            }
        });

        assert!(
            !expected_triplets.is_empty(),
            "the JFETs stamp in both regimes"
        );
        assert_eq!(triplets, expected_triplets, "store vs bundle triplets");
        assert_eq!(pairs, expected_pairs, "store vs bundle pairs");
    });
}

/// Sw Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with voltage-controlled switches in different
/// connection states (both nodes on nodes, node2 grounded) and with and
/// without hysteresis, collected into the store
/// **When** the family and the bundles each emit their nonlinear stamps, in
/// DC and in a transient regime
/// **Then** the entries are exactly equal, concatenated in family order.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path:
///   same entries, same per-element order, for both coefficient regimes
///   (the switch stamps ignore the companion coefficients, so both regimes
///   agree - the equivalence still pins the store wiring).
///   The distinct node voltages catch any NodeRef index round-trip error.
///
/// Tags: [contract,models]
#[test]
fn sw_store_stamps_match_bundle_stamps() {
    let deck = "\
V1 1 0 5
V2 ctrl 0 3
S1 1 2 ctrl 0 SMOD
S2 2 0 1 0 SMOD2
.model SMOD SW (ron=1 roff=1meg vt=1 vh=0.5)
.model SMOD2 SW (ron=10 roff=1meg vt=2)
.op
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    // Nodes 1, 2, ctrl plus the V1/V2 branch currents.
    assert_eq!(simulation.variables.len(), 5);
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    // Distinct node voltages: any NodeRef index round-trip error changes the
    // evaluated stamps.
    let x_vec: Vec<Numeric> = (0..simulation.variables.len())
        .map(|idx| 0.15f64.mul_add(idx as f64, 0.1))
        .collect();
    let previous: Vec<Numeric> = vec![0.0; simulation.variables.len()];
    let regimes = [
        CompanionCoeffs::dc(),
        CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-6),
    ];
    regimes.iter().for_each(|coeffs| {
        let mut triplets = Vec::new();
        let mut pairs = Vec::new();
        store
            .sws
            .nonlinear_stamps(&x_vec, &mut triplets, &mut pairs);

        let mut expected_triplets = Vec::new();
        let mut expected_pairs = Vec::new();
        simulation.elements.iter().for_each(|element| {
            if let Element::Sw(sw) = element {
                let (triple, pair) = sw.nonlinear_stamps(&x_vec, coeffs, &previous);
                expected_triplets.extend_from_slice(triple.as_slice());
                expected_pairs.extend_from_slice(pair.as_slice());
            }
        });

        assert!(
            !expected_triplets.is_empty(),
            "the switches stamp in both regimes"
        );
        assert_eq!(triplets, expected_triplets, "store vs bundle triplets");
        assert_eq!(pairs, expected_pairs, "store vs bundle pairs");
    });
}

/// Csw Store Stamps Match The Bundle Stamps
///
/// **Given** hand-built current-controlled switches with explicit control
/// branch indices (the index is resolved during preparation, so the test
/// sets it to pin the round-trip) and different conductance laws
/// **When** the family and the bundles each emit their nonlinear stamps, in
/// DC and in a transient regime
/// **Then** the entries are exactly equal, concatenated in family order.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path for
///   the current-controlled switch, including the control-branch index
///   round-trip. The distinct node voltages catch any NodeRef index
///   round-trip error.
///
/// Tags: [contract,models]
#[test]
fn csw_store_stamps_match_bundle_stamps() {
    let mut first = CswBundle::with_indices(
        Arc::from("W1"),
        Some(Variable::new(Arc::from("N1"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("N2"), Unit::Volt, 1)),
        Some(Arc::from("V1")),
        Some(Arc::from("WMOD")),
        SwitchOptions {
            on_resistance: 1.0,
            vt: 0.1,
            vh: 0.05,
            ..SwitchOptions::default()
        },
    );
    first.set_control_branch(Some(2));
    let mut second = CswBundle::with_indices(
        Arc::from("W2"),
        None,
        Some(Variable::new(Arc::from("N3"), Unit::Volt, 3)),
        Some(Arc::from("V1")),
        Some(Arc::from("WMOD2")),
        SwitchOptions {
            on_resistance: 100.0,
            vt: 0.5,
            ..SwitchOptions::default()
        },
    );
    second.set_control_branch(Some(2));
    let elements = [Element::Csw(first), Element::Csw(second)];
    let mut store = Elements::default();
    elements
        .iter()
        .for_each(|element| store.push_element(element));

    // Distinct node voltages: any NodeRef index round-trip error changes the
    // evaluated stamps (the control branch reads entry 2).
    let x_vec: Vec<Numeric> = (0..4).map(|idx| 0.15f64.mul_add(idx as f64, 0.1)).collect();
    let previous: Vec<Numeric> = vec![0.0; 4];
    let regimes = [
        CompanionCoeffs::dc(),
        CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-6),
    ];
    regimes.iter().for_each(|coeffs| {
        let mut triplets = Vec::new();
        let mut pairs = Vec::new();
        store
            .csws
            .nonlinear_stamps(&x_vec, &mut triplets, &mut pairs);

        let mut expected_triplets = Vec::new();
        let mut expected_pairs = Vec::new();
        elements.iter().for_each(|element| {
            if let Element::Csw(csw) = element {
                let (triple, pair) = csw.nonlinear_stamps(&x_vec, coeffs, &previous);
                expected_triplets.extend_from_slice(triple.as_slice());
                expected_pairs.extend_from_slice(pair.as_slice());
            }
        });

        assert!(
            !expected_triplets.is_empty(),
            "the switches stamp in both regimes"
        );
        assert_eq!(triplets, expected_triplets, "store vs bundle triplets");
        assert_eq!(pairs, expected_pairs, "store vs bundle pairs");
    });
}

/// Sin Source Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with a sinusoidal voltage source collected into the
/// store
/// **When** the family and the bundle each emit their constant triplets and
/// their time-variant pairs (DC offset and waveform value)
/// **Then** the entries are exactly equal.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path:
///   the branch rows and the waveform value, at `None` and at a transient
///   time. The branch index round-trip is pinned by the distinct voltages
///   of the deck's variable table.
///
/// Tags: [contract,models]
#[test]
fn vsource_sin_store_stamps_match_bundle_stamps() {
    let deck = "\
V1 1 0 SIN 1 2 1k
R1 1 0 1k
.op
.tran 1u 10u
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    let mut triplets = Vec::new();
    store.vsource_sins.constant_triplets(&mut triplets);
    let mut expected_triplets = Vec::new();
    simulation.elements.iter().for_each(|element| {
        if let Element::VSourceSin(source) = element {
            expected_triplets.extend_from_slice(source.triples().as_slice());
        }
    });
    assert!(
        !expected_triplets.is_empty(),
        "the source stamps its branch rows"
    );
    assert_eq!(triplets, expected_triplets, "store vs bundle triplets");

    let t_wave: Numeric = 3e-3;
    let times: [Option<&Numeric>; 2] = [None, Some(&t_wave)];
    times.iter().for_each(|time| {
        let mut pairs = Vec::new();
        store.vsource_sins.time_variant_pairs(*time, &mut pairs);
        let mut expected_pairs = Vec::new();
        simulation.elements.iter().for_each(|element| {
            if let Element::VSourceSin(source) = element {
                expected_pairs.extend_from_slice(source.pairs(*time).as_slice());
            }
        });
        assert_eq!(pairs, expected_pairs, "store vs bundle pairs");
    });
}

/// Step Source Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with a step voltage source collected into the store
/// **When** the family and the bundle each emit their constant triplets and
/// their time-variant pairs (initial value and post-step value)
/// **Then** the entries are exactly equal.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path;
///   the transient time lands after the step so the switched branch of the
///   waveform is exercised.
///
/// Tags: [contract,models]
#[test]
fn vsource_step_store_stamps_match_bundle_stamps() {
    let deck = "\
V1 1 0 STEP 0 10 2e-3
R1 1 0 1k
.op
.tran 1u 10u
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    let mut triplets = Vec::new();
    store.vsource_steps.constant_triplets(&mut triplets);
    let mut expected_triplets = Vec::new();
    simulation.elements.iter().for_each(|element| {
        if let Element::VSourceStep(source) = element {
            expected_triplets.extend_from_slice(source.triples().as_slice());
        }
    });
    assert!(
        !expected_triplets.is_empty(),
        "the source stamps its branch rows"
    );
    assert_eq!(triplets, expected_triplets, "store vs bundle triplets");

    let t_wave: Numeric = 3e-3;
    let times: [Option<&Numeric>; 2] = [None, Some(&t_wave)];
    times.iter().for_each(|time| {
        let mut pairs = Vec::new();
        store.vsource_steps.time_variant_pairs(*time, &mut pairs);
        let mut expected_pairs = Vec::new();
        simulation.elements.iter().for_each(|element| {
            if let Element::VSourceStep(source) = element {
                expected_pairs.extend_from_slice(source.pairs(*time).as_slice());
            }
        });
        assert_eq!(pairs, expected_pairs, "store vs bundle pairs");
    });
}

/// Pulse Source Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with a periodic pulse voltage source collected into the
/// store
/// **When** the family and the bundle each emit their constant triplets and
/// their time-variant pairs (initial value and a mid-period waveform value)
/// **Then** the entries are exactly equal.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path;
///   the transient time lands mid-period so the periodic branch of the
///   waveform is exercised.
///
/// Tags: [contract,models]
#[test]
fn vsource_pulse_store_stamps_match_bundle_stamps() {
    let deck = "\
V1 1 0 PULSE 0 3 0 1n 1n 2n 5n
R1 1 0 1k
.op
.tran 1u 10u
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    let mut triplets = Vec::new();
    store.vsource_pulses.constant_triplets(&mut triplets);
    let mut expected_triplets = Vec::new();
    simulation.elements.iter().for_each(|element| {
        if let Element::VSourcePulse(source) = element {
            expected_triplets.extend_from_slice(source.triples().as_slice());
        }
    });
    assert!(
        !expected_triplets.is_empty(),
        "the source stamps its branch rows"
    );
    assert_eq!(triplets, expected_triplets, "store vs bundle triplets");

    let t_wave: Numeric = 1.5e-3;
    let times: [Option<&Numeric>; 2] = [None, Some(&t_wave)];
    times.iter().for_each(|time| {
        let mut pairs = Vec::new();
        store.vsource_pulses.time_variant_pairs(*time, &mut pairs);
        let mut expected_pairs = Vec::new();
        simulation.elements.iter().for_each(|element| {
            if let Element::VSourcePulse(source) = element {
                expected_pairs.extend_from_slice(source.pairs(*time).as_slice());
            }
        });
        assert_eq!(pairs, expected_pairs, "store vs bundle pairs");
    });
}

/// ISource Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with a current source collected into the store
/// **When** the family and the bundle each emit their constant pairs
/// **Then** the entries are exactly equal.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path:
///   the node injection of the source value.
///
/// Tags: [contract,models]
#[test]
fn isource_store_stamps_match_bundle_stamps() {
    let deck = "\
I1 1 0 2m
R1 1 0 1k
.op
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    let mut pairs = Vec::new();
    store.isources.constant_pairs(&mut pairs);
    let mut expected_pairs = Vec::new();
    simulation.elements.iter().for_each(|element| {
        if let Element::ISource(source) = element {
            expected_pairs.extend_from_slice(source.pairs().as_slice());
        }
    });
    assert!(
        !expected_pairs.is_empty(),
        "the source stamps its node injection"
    );
    assert_eq!(pairs, expected_pairs, "store vs bundle pairs");
}

/// ISourceSin Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with a sinusoidal current source collected into the
/// store
/// **When** the family and the bundle each emit their time-variant pairs
/// (DC offset and waveform value)
/// **Then** the entries are exactly equal.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path;
///   the phase is in degrees for current sources (unlike voltage sources),
///   so the free function's conversion is pinned here.
///
/// Tags: [contract,models]
#[test]
fn isource_sin_store_stamps_match_bundle_stamps() {
    let deck = "\
I1 1 0 SIN 1m 2m 1k 45
R1 1 0 1k
.op
.tran 1u 10u
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    let t_wave: Numeric = 3e-3;
    let times: [Option<&Numeric>; 2] = [None, Some(&t_wave)];
    times.iter().for_each(|time| {
        let mut pairs = Vec::new();
        store.isource_sins.time_variant_pairs(*time, &mut pairs);
        let mut expected_pairs = Vec::new();
        simulation.elements.iter().for_each(|element| {
            if let Element::ISourceSin(source) = element {
                expected_pairs.extend_from_slice(source.pairs_at_time(*time).as_slice());
            }
        });
        assert_eq!(pairs, expected_pairs, "store vs bundle pairs");
    });
}

/// ISourceStep Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with a step current source collected into the store
/// **When** the family and the bundle each emit their time-variant pairs
/// (initial value and post-step value)
/// **Then** the entries are exactly equal.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path;
///   the transient time lands after the step so the switched branch is
///   exercised.
///
/// Tags: [contract,models]
#[test]
fn isource_step_store_stamps_match_bundle_stamps() {
    let deck = "\
I1 1 0 STEP 0 5m 2e-3
R1 1 0 1k
.op
.tran 1u 10u
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    let t_wave: Numeric = 3e-3;
    let times: [Option<&Numeric>; 2] = [None, Some(&t_wave)];
    times.iter().for_each(|time| {
        let mut pairs = Vec::new();
        store.isource_steps.time_variant_pairs(*time, &mut pairs);
        let mut expected_pairs = Vec::new();
        simulation.elements.iter().for_each(|element| {
            if let Element::ISourceStep(source) = element {
                expected_pairs.extend_from_slice(source.pairs_at_time(*time).as_slice());
            }
        });
        assert_eq!(pairs, expected_pairs, "store vs bundle pairs");
    });
}

/// ISourcePulse Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with a periodic pulse current source collected into the
/// store
/// **When** the family and the bundle each emit their time-variant pairs
/// (initial value and a mid-period waveform value)
/// **Then** the entries are exactly equal.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path;
///   the current pulse keeps its own guarded waveform (the guards differ
///   from the voltage pulse's), so this test pins the current-source math
///   independently.
///
/// Tags: [contract,models]
#[test]
fn isource_pulse_store_stamps_match_bundle_stamps() {
    let deck = "\
I1 1 0 PULSE 0 3m 0 1n 1n 2n 5n
R1 1 0 1k
.op
.tran 1u 10u
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    let t_wave: Numeric = 1.5e-3;
    let times: [Option<&Numeric>; 2] = [None, Some(&t_wave)];
    times.iter().for_each(|time| {
        let mut pairs = Vec::new();
        store.isource_pulses.time_variant_pairs(*time, &mut pairs);
        let mut expected_pairs = Vec::new();
        simulation.elements.iter().for_each(|element| {
            if let Element::ISourcePulse(source) = element {
                expected_pairs.extend_from_slice(source.pairs_at_time(*time).as_slice());
            }
        });
        assert_eq!(pairs, expected_pairs, "store vs bundle pairs");
    });
}

/// VCVS Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with a voltage-controlled voltage source collected
/// into the store
/// **When** the family and the bundle each emit their constant triplets
/// **Then** the entries are exactly equal.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path:
///   the KCL rows plus the branch equation, with the negative output node
///   grounded.
///
/// Tags: [contract,models]
#[test]
fn vcvs_store_stamps_match_bundle_stamps() {
    let deck = "\
V1 in 0 5
E1 out 0 in 0 10
R1 out 0 1k
.op
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    let mut triplets = Vec::new();
    store.vcvss.constant_triplets(&mut triplets);
    let mut expected_triplets = Vec::new();
    simulation.elements.iter().for_each(|element| {
        if let Element::VCVS(source) = element {
            expected_triplets.extend_from_slice(source.triples().as_slice());
        }
    });
    assert!(
        !expected_triplets.is_empty(),
        "the VCVS stamps its KCL and branch rows"
    );
    assert_eq!(triplets, expected_triplets, "store vs bundle triplets");
}

/// VCCS Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with a voltage-controlled current source collected
/// into the store
/// **When** the family and the bundle each emit their constant triplets
/// **Then** the entries are exactly equal.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path:
///   the transconductance entries with the negative output node grounded.
///
/// Tags: [contract,models]
#[test]
fn vccs_store_stamps_match_bundle_stamps() {
    let deck = "\
V1 in 0 5
G1 out 0 in 0 1m
R1 out 0 1k
.op
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    let mut triplets = Vec::new();
    store.vccss.constant_triplets(&mut triplets);
    let mut expected_triplets = Vec::new();
    simulation.elements.iter().for_each(|element| {
        if let Element::VCCS(source) = element {
            expected_triplets.extend_from_slice(source.triples().as_slice());
        }
    });
    assert!(
        !expected_triplets.is_empty(),
        "the VCCS stamps its transconductance entries"
    );
    assert_eq!(triplets, expected_triplets, "store vs bundle triplets");
}

/// CCCS Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with a current-controlled current source on a
/// controlling voltage source, collected into the store
/// **When** the family and the bundle each emit their constant triplets
/// **Then** the entries are exactly equal.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path:
///   the gain entries from the controlling branch current, with the
///   negative output node grounded.
///
/// Tags: [contract,models]
#[test]
fn cccs_store_stamps_match_bundle_stamps() {
    let deck = "\
V1 in 0 5
F1 out 0 V1 10
R1 out 0 1k
.op
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    let mut triplets = Vec::new();
    store.cccss.constant_triplets(&mut triplets);
    let mut expected_triplets = Vec::new();
    simulation.elements.iter().for_each(|element| {
        if let Element::CCCS(source) = element {
            expected_triplets.extend_from_slice(source.triples().as_slice());
        }
    });
    assert!(
        !expected_triplets.is_empty(),
        "the CCCS stamps its gain entries"
    );
    assert_eq!(triplets, expected_triplets, "store vs bundle triplets");
}

/// CCVS Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with a current-controlled voltage source on a
/// controlling voltage source, collected into the store
/// **When** the family and the bundle each emit their constant triplets
/// **Then** the entries are exactly equal.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path:
///   the KCL rows plus the branch equation with the controlling branch
///   current, the negative output node grounded.
///
/// Tags: [contract,models]
#[test]
fn ccvs_store_stamps_match_bundle_stamps() {
    let deck = "\
V1 in 0 5
H1 out 0 V1 10
R1 out 0 1k
.op
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    let mut triplets = Vec::new();
    store.ccvss.constant_triplets(&mut triplets);
    let mut expected_triplets = Vec::new();
    simulation.elements.iter().for_each(|element| {
        if let Element::CCVS(source) = element {
            expected_triplets.extend_from_slice(source.triples().as_slice());
        }
    });
    assert!(
        !expected_triplets.is_empty(),
        "the CCVS stamps its KCL and branch rows"
    );
    assert_eq!(triplets, expected_triplets, "store vs bundle triplets");
}

/// Gain Store Stamps Match The Bundle Stamps
///
/// **Given** hand-built gain blocks (they arrive via the serde/network
/// path - no deck syntax): one fully connected, one without an output
/// **When** the family and the bundles each emit their constant triplets
/// **Then** the entries are exactly equal and only the full block stamps.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path and
///   the collection from a hand-built element slice.
///
/// Tags: [contract,models]
#[test]
fn gain_store_stamps_match_bundle_stamps() {
    let full = GainBundle::new(
        Arc::from("G1"),
        Some(Variable::new(Arc::from("in"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("out"), Unit::Volt, 1)),
        2.5,
    );
    let outputless = GainBundle::new(
        Arc::from("G2"),
        Some(Variable::new(Arc::from("in"), Unit::Volt, 0)),
        None,
        2.5,
    );
    let elements = [Element::Gain(full), Element::Gain(outputless)];
    let mut store = Elements::default();
    elements
        .iter()
        .for_each(|element| store.push_element(element));

    let mut triplets = Vec::new();
    store.gains.constant_triplets(&mut triplets);
    let mut expected_triplets = Vec::new();
    elements.iter().for_each(|element| {
        if let Element::Gain(gain) = element {
            expected_triplets.extend_from_slice(gain.triples().as_slice());
        }
    });
    assert_eq!(triplets, expected_triplets, "store vs bundle triplets");
    assert_eq!(triplets.len(), 1, "only the fully connected gain stamps");
}

/// Summer Store Stamps Match The Bundle Stamps
///
/// **Given** hand-built summer blocks (they arrive via the serde/network
/// path - no deck syntax): one with an output and two weighted inputs, one
/// without an output
/// **When** the family and the bundles each emit their constant triplets
/// **Then** the entries are exactly equal and only the full block stamps.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path and
///   the collection from a hand-built element slice; the variable-length
///   input shape is exercised with two weighted inputs.
///
/// Tags: [contract,models]
#[test]
fn summer_store_stamps_match_bundle_stamps() {
    let full = SummerBundle::new(
        Arc::from("S1"),
        vec![
            Variable::new(Arc::from("a"), Unit::Volt, 0),
            Variable::new(Arc::from("b"), Unit::Volt, 1),
        ],
        Some(Variable::new(Arc::from("out"), Unit::Volt, 2)),
        Some(vec![2.0, 3.0]),
    );
    let outputless = SummerBundle::new(
        Arc::from("S2"),
        vec![Variable::new(Arc::from("a"), Unit::Volt, 0)],
        None,
        None,
    );
    let elements = [Element::Summer(full), Element::Summer(outputless)];
    let mut store = Elements::default();
    elements
        .iter()
        .for_each(|element| store.push_element(element));

    let mut triplets = Vec::new();
    store.summers.constant_triplets(&mut triplets);
    let mut expected_triplets = Vec::new();
    elements.iter().for_each(|element| {
        if let Element::Summer(summer) = element {
            expected_triplets.extend_from_slice(summer.triples().as_slice());
        }
    });
    assert_eq!(triplets, expected_triplets, "store vs bundle triplets");
    assert_eq!(
        triplets.len(),
        3,
        "the full summer stamps output plus both inputs"
    );
}

/// VSource Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with voltage sources in the three connection states
/// (node1 grounded, both nodes on nodes, node0 grounded - the polarized
/// flip case) collected into the store
/// **When** the family and the bundles each emit their constant triplets
/// and value pairs
/// **Then** the entries are exactly equal.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path,
///   including the polarized branch rows (the grounded-n+ case flips the
///   sign, unlike the waveform sources' shared stamp).
///
/// Tags: [contract,models]
#[test]
fn vsource_store_stamps_match_bundle_stamps() {
    let deck = "\
V1 1 0 5
V2 2 3 -3
V3 0 2 7
R1 1 2 1k
.op
";
    let simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    let mut triplets = Vec::new();
    store.vsources.constant_triplets(&mut triplets);
    let mut expected_triplets = Vec::new();
    let mut pairs = Vec::new();
    let mut expected_pairs = Vec::new();
    simulation.elements.iter().for_each(|element| {
        if let Element::VSource(source) = element {
            expected_triplets.extend_from_slice(source.triples().as_slice());
            expected_pairs.extend_from_slice(source.pairs().as_slice());
        }
    });
    assert_eq!(
        expected_triplets.len(),
        8,
        "the three sources stamp 2 + 4 + 2 branch rows"
    );
    assert_eq!(triplets, expected_triplets, "store vs bundle triplets");

    store.vsources.constant_pairs(&mut pairs);
    assert_eq!(pairs, expected_pairs, "store vs bundle pairs");
}

/// Capacitor Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with capacitors in different connection states, whose
/// states are advanced identically on the bundle and the store
/// **When** the family and the bundles each emit their time-variant
/// companion stamps, in DC and in a transient regime
/// **Then** the entries are exactly equal.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path and
///   the dual-write state update parity (history + previous current), for
///   both coefficient regimes.
///
/// Tags: [contract,models]
#[test]
fn capacitor_store_stamps_match_bundle_stamps() {
    let deck = "\
V1 1 0 5
R1 1 2 1k
C1 2 0 100n
C2 1 2 1u
.op
";
    let mut simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    // Advance both states identically (the dual-write update parity).
    let mut device = 0;
    simulation.elements.iter_mut().for_each(|element| {
        if let Element::Capacitor(cap) = element {
            cap.update_state(1.5, 0.25);
            store.capacitors.update_state(device, 1.5, 0.25);
            device += 1;
        }
    });

    let regimes = [
        CompanionCoeffs::dc(),
        CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-6),
    ];
    regimes.iter().for_each(|coeffs| {
        let mut triplets = Vec::new();
        let mut pairs = Vec::new();
        store
            .capacitors
            .time_variant_stamps(coeffs, &mut triplets, &mut pairs);

        let mut expected_triplets = Vec::new();
        let mut expected_pairs = Vec::new();
        simulation.elements.iter().for_each(|element| {
            if let Element::Capacitor(cap) = element {
                let (triple, pair) = (cap.triples(coeffs), cap.pairs(coeffs));
                expected_triplets.extend_from_slice(triple.as_slice());
                expected_pairs.extend_from_slice(pair.as_slice());
            }
        });
        assert!(
            !expected_triplets.is_empty(),
            "the capacitors stamp in both regimes"
        );
        assert_eq!(triplets, expected_triplets, "store vs bundle triplets");
        assert_eq!(pairs, expected_pairs, "store vs bundle pairs");
    });
}

/// Inductor Store Stamps Match The Bundle Stamps
///
/// **Given** a deck with inductors in different connection states, whose
/// states are advanced identically on the bundle and the store
/// **When** the family and the bundles each emit their time-variant
/// companion stamps, in DC and in a transient regime
/// **Then** the entries are exactly equal.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path and
///   the dual-write state update parity (history + previous voltage), for
///   both coefficient regimes.
///
/// Tags: [contract,models]
#[test]
fn inductor_store_stamps_match_bundle_stamps() {
    let deck = "\
V1 1 0 5
R1 1 2 1k
L1 2 0 1u
L2 1 2 10u
.op
";
    let mut simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    // Advance both states identically (the dual-write update parity).
    let mut device = 0;
    simulation.elements.iter_mut().for_each(|element| {
        if let Element::Inductor(ind) = element {
            ind.set_previous_voltage(0.75);
            ind.update_previous_current(0.5);
            store.inductors.update_state(device, 0.75, 0.5);
            device += 1;
        }
    });

    let regimes = [
        CompanionCoeffs::dc(),
        CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-6),
    ];
    regimes.iter().for_each(|coeffs| {
        let mut triplets = Vec::new();
        let mut pairs = Vec::new();
        store
            .inductors
            .time_variant_stamps(coeffs, &mut triplets, &mut pairs);

        let mut expected_triplets = Vec::new();
        let mut expected_pairs = Vec::new();
        simulation.elements.iter().for_each(|element| {
            if let Element::Inductor(ind) = element {
                let (triple, pair) = (ind.triples(coeffs), ind.pairs(coeffs));
                expected_triplets.extend_from_slice(triple.as_slice());
                expected_pairs.extend_from_slice(pair.as_slice());
            }
        });
        assert!(
            !expected_triplets.is_empty(),
            "the inductors stamp in both regimes"
        );
        assert_eq!(triplets, expected_triplets, "store vs bundle triplets");
        assert_eq!(pairs, expected_pairs, "store vs bundle pairs");
    });
}

/// Coupled Inductors Store Stamps Match The Bundle Stamps
///
/// **Given** a deck whose K element is completed by the coupled-inductor
/// setup (the preparation step), with both states advanced identically
/// **When** the family and the bundle each emit their time-variant
/// companion stamps, in DC and in a transient regime
/// **Then** the entries are exactly equal.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path and
///   the dual-write state update parity (both histories, both previous
///   voltages), for both coefficient regimes.
///
/// Tags: [contract,models]
#[test]
fn coupled_inductors_store_stamps_match_bundle_stamps() {
    let deck = "\
V1 1 0 5
R1 1 2 1k
L1 2 0 1u
L2 3 0 1u
K1 L1 L2 0.5
.op
";
    let mut simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    // The K element is completed during preparation (node indices,
    // inductance values, mutual inductance) - mirror that step.
    let errors = Element::setup_coupled_inductors(&mut simulation.elements);
    assert!(
        errors.is_empty(),
        "the K element sets up cleanly: {errors:?}"
    );
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    // Advance both states identically (the dual-write update parity).
    let mut device = 0;
    simulation.elements.iter_mut().for_each(|element| {
        if let Element::CoupledInductors(coupled) = element {
            coupled.update_previous_voltages(0.75, 0.25);
            coupled.update_previous_currents(0.5, 0.1);
            store
                .coupled_inductors
                .update_state_voltages(device, 0.75, 0.25);
            store
                .coupled_inductors
                .update_state_currents(device, 0.5, 0.1);
            device += 1;
        }
    });

    let regimes = [
        CompanionCoeffs::dc(),
        CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-6),
    ];
    regimes.iter().for_each(|coeffs| {
        let mut triplets = Vec::new();
        let mut pairs = Vec::new();
        store
            .coupled_inductors
            .time_variant_stamps(coeffs, &mut triplets, &mut pairs);

        let mut expected_triplets = Vec::new();
        let mut expected_pairs = Vec::new();
        simulation.elements.iter().for_each(|element| {
            if let Element::CoupledInductors(coupled) = element {
                let triple = coupled.get_time_variant_triples(coeffs);
                let pair = coupled.get_pairs(coeffs);
                expected_triplets.extend_from_slice(triple.as_slice());
                expected_pairs.extend_from_slice(pair.as_slice());
            }
        });
        assert!(
            !expected_triplets.is_empty(),
            "the coupled pair stamps in both regimes"
        );
        assert_eq!(triplets, expected_triplets, "store vs bundle triplets");
        assert_eq!(pairs, expected_pairs, "store vs bundle pairs");
    });
}

/// Integrator Store Stamps Match The Bundle Stamps
///
/// **Given** a hand-built integrator (it arrives via the serde/network
/// path - the grammar has no integrator rule)
/// **When** the family and the bundle each emit their time-variant stamps
/// **Then** DC is empty for both and the transient BDF companion is equal.
///
/// **Characterization**
/// - Pins the store's stamp semantics against the original bundle path;
///   the integrator's `pairs` are not part of the production time-variant
///   dispatch, so the family serves triplets only.
///
/// Tags: [contract,models]
#[test]
fn integrator_store_stamps_match_bundle_stamps() {
    let integrator = IntegratorBundle::new(
        Arc::from("E1"),
        Some(Variable::new(Arc::from("in"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("out"), Unit::Volt, 1)),
        2.5,
        0.0,
    );
    let elements = [Element::Integrator(integrator)];
    let mut store = Elements::default();
    elements
        .iter()
        .for_each(|element| store.push_element(element));

    // DC: the integrator stamps nothing.
    let mut dc_triplets = Vec::new();
    store
        .integrators
        .time_variant_triplets(&CompanionCoeffs::dc(), &mut dc_triplets);
    assert!(dc_triplets.is_empty(), "the integrator is open in DC");

    // Transient: the BDF companion stamps.
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-6);
    let mut triplets = Vec::new();
    store
        .integrators
        .time_variant_triplets(&coeffs, &mut triplets);
    let mut expected_triplets = Vec::new();
    elements.iter().for_each(|element| {
        if let Element::Integrator(integrator) = element {
            expected_triplets.extend_from_slice(integrator.triples(&coeffs).as_slice());
        }
    });
    assert!(
        !expected_triplets.is_empty(),
        "the integrator stamps in tran"
    );
    assert_eq!(triplets, expected_triplets, "store vs bundle triplets");
}

/// Store Model Resolution Matches The Bundle Model Resolution
///
/// **Given** a deck with one device of every model-carrying family (diode,
/// BJT0, JFET0, MOS0, SW, CSW), each referencing a `.model`
/// **When** the bundles and the store each resolve the models and apply the
/// temperature scaling (the dual-write setup of slice 1)
/// **Then** the resolved options are exactly equal, family by family - the
/// JFET channel polarity included - and the diode picked up its model's
/// breakdown voltage (the resolution is not vacuous).
///
/// **Characterization**
/// - Pins the store setup path (`Elements::resolve_models` /
///   `apply_temperature`) against the bundle path: the same free resolution
///   functions and the same per-device `model_name` <-> `options` pairing.
///
/// Tags: [contract,models]
#[test]
fn store_model_resolution_matches_bundle_model_resolution() {
    let deck = "\
V1 1 0 5
R1 1 2 1k
D1 2 0 DMOD
Q1 3 1 0 QMOD
J1 4 1 0 JMOD
M1 5 1 2 0 MMOD
S1 6 7 1 0 SMOD
W1 8 9 V1 CMOD
.model DMOD D (is=1e-14 n=1.5 bv=12 ibv=1m)
.model QMOD NPN (bf=150 nf=1.2 vaf=80)
.model JMOD NJF (beta=2e-3 vto=-3 lambda=0.02)
.model MMOD NMOS (vto=1.2 kp=150u lambda=0.01)
.model SMOD SW (ron=50 roff=1meg von=1.5 voff=1.0)
.model CMOD CSW (ron=75 roff=2meg it=2m ih=1m)
.op
";
    let mut simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");
    let models = simulation.models.clone();
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    // Bundle setup: the resolve_models! + apply_temperature path.
    let temp = 300.0;
    simulation
        .elements
        .iter_mut()
        .for_each(|element| match element {
            Element::Diode(diode) => {
                diode.resolve_model(&models);
                diode.apply_temperature(temp);
            }
            Element::Bjt0(bjt) => bjt.resolve_model(&models),
            Element::Jfet0(jfet) => jfet.resolve_model(&models),
            Element::Mos0(mos) => mos.resolve_model(&models),
            Element::Sw(sw) => sw.resolve_model(&models),
            Element::Csw(csw) => csw.resolve_model(&models),
            _ => {}
        });
    // Store setup: the dual-write twin.
    store.resolve_models(&models);
    store.apply_temperature(temp);

    // Collect the bundles' resolved options, family by family (deck order).
    let mut bundle_diodes = Vec::new();
    let mut bundle_bjt0 = Vec::new();
    let mut bundle_jfet_options = Vec::new();
    let mut bundle_jfet_channels = Vec::new();
    let mut bundle_mos0 = Vec::new();
    let mut bundle_sw = Vec::new();
    let mut bundle_csw = Vec::new();
    simulation
        .elements
        .iter()
        .for_each(|element| match element {
            Element::Diode(diode) => bundle_diodes.push(diode.options().clone()),
            Element::Bjt0(bjt) => bundle_bjt0.push(bjt.options().clone()),
            Element::Jfet0(jfet) => {
                bundle_jfet_options.push(jfet.options.clone());
                bundle_jfet_channels.push(jfet.channel);
            }
            Element::Mos0(mos) => bundle_mos0.push(mos.options().clone()),
            Element::Sw(sw) => bundle_sw.push(sw.options.clone()),
            Element::Csw(csw) => bundle_csw.push(csw.options.clone()),
            _ => {}
        });

    let store_options = store.resolved_options();
    assert_eq!(store_options.diodes, bundle_diodes, "diode options");
    assert_eq!(store_options.bjt0, bundle_bjt0, "bjt0 options");
    assert_eq!(
        store_options.jfet_options, bundle_jfet_options,
        "jfet options"
    );
    assert_eq!(
        store_options.jfet_channels, bundle_jfet_channels,
        "jfet channels"
    );
    assert_eq!(store_options.mos0, bundle_mos0, "mos0 options");
    assert_eq!(store_options.sw, bundle_sw, "sw options");
    assert_eq!(store_options.csw, bundle_csw, "csw options");
    assert!(
        store_options.diodes.iter().any(|d| d.bv == Some(12.0)),
        "the diode model resolved (bv=12 applied)"
    );
}

/// Store Coupled/Switch Setup Matches The Bundle Setup
///
/// **Given** a deck with a coupled-inductor pair (`K1` over `L1`/`L2`) and
/// a current-controlled switch (`W1`) controlling `V1`
/// **When** the bundle setup (`Element::setup_coupled_inductors` plus the
/// branch resolution) and the store setup
/// (`Elements::setup_coupled_inductors` / `setup_switch_control_branches`)
/// each run on their own representation - the store built at parse time,
/// before the setup, as the frontends do
/// **Then** the resolved K node references and inductances, the owned
/// inductor flags and the switch control branches agree exactly - and the
/// mutual inductance picked up the coupling factor (the setup is not
/// vacuous).
///
/// **Characterization**
/// - Pins the dual-write in preparation: both paths share the
///   `resolve_coupled_inductor` validation core, so they cannot diverge.
///
/// Tags: [contract,models]
#[test]
fn store_coupled_and_switch_setup_matches_bundle_setup() {
    let deck = "\
V1 1 0 5
L1 1 2 1m
L2 2 0 2m
K1 L1 L2 0.9
R1 2 3 100
W1 3 0 V1 CMOD
.model CMOD CSW (ron=75 roff=2meg it=2m ih=1m)
.op
";
    let mut simulation =
        crate::frontends::spice::SpiceFrontend::parse_spice_code_at(deck, "").expect("parse");

    // The parse-time store: the frontends push elements before any setup.
    let mut store = Elements::default();
    simulation
        .elements
        .iter()
        .for_each(|element| store.push_element(element));

    // Bundle setup: the preparation twin passes.
    let errors = Element::setup_coupled_inductors(&mut simulation.elements);
    assert!(errors.is_empty(), "bundle setup errors: {errors:?}");
    let branch_indices: std::collections::HashMap<Arc<str>, usize> = simulation
        .variables
        .iter()
        .enumerate()
        .map(|(idx, var)| (var.name(), idx))
        .collect();
    simulation.elements.iter_mut().for_each(|element| {
        if let Element::Csw(csw) = element {
            let branch_idx = csw.control_vsource.as_ref().and_then(|source| {
                let branch_name = format!("{source}#branch");
                branch_indices.get(branch_name.as_str()).copied()
            });
            csw.set_control_branch(branch_idx);
        }
    });

    // Store setup: the dual-write twin.
    let store_errors = store.setup_coupled_inductors();
    assert!(
        store_errors.is_empty(),
        "store setup errors: {store_errors:?}"
    );
    store.setup_switch_control_branches(&branch_indices);

    // Collect the bundles' resolved setup data, family by family.
    let bundle_k: Vec<([Option<usize>; 4], [Numeric; 3])> = simulation
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::CoupledInductors(coupled) => {
                Some((coupled.node_indices(), coupled.inductances()))
            }
            _ => None,
        })
        .collect();
    let bundle_owned: Vec<bool> = simulation
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Inductor(inductor) => Some(inductor.coupled),
            _ => None,
        })
        .collect();
    let bundle_control: Vec<Option<usize>> = simulation
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::Csw(csw) => Some(csw.control_branch_idx),
            _ => None,
        })
        .collect();

    let snapshot = store.setup_snapshot();
    assert_eq!(snapshot.coupled, bundle_k, "K nodes and inductances");
    assert_eq!(snapshot.inductor_coupled, bundle_owned, "owned inductors");
    assert_eq!(snapshot.csw_control, bundle_control, "csw control branch");
    assert!(
        snapshot
            .coupled
            .iter()
            .any(|(_, inductances)| inductances[2] > 0.0),
        "the mutual inductance resolved (k=0.9 applied)"
    );
}
