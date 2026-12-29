//! Store tests: the per-family SoA device store.
//!
//! The slice-1..3 equivalence oracles (the 26 `*_store_stamps_match_bundle_stamps`
//! tests plus the model-resolution and coupled/switch setup comparisons) are
//! retired with slice 4: their bundle-side oracle died with the `Vec<Element>`
//! the frontends no longer produce. Store stamp and setup correctness is now
//! pinned by the end-to-end suite (the vendor ngspice references, the netlist
//! corpus and the sim test suites solve real decks through the store's stamp
//! paths), the family assignment by the collection test below, and the setup
//! snapshots by the regression tests. The durable store-direct stamp-value
//! pins are tracked as a follow-up (goal plan: open items).

use crate::sim::integration::CompanionCoeffs;
use crate::spot::Numeric;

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
    // The frontend built the store as it parsed (slice 4) - the test reads
    // it directly instead of collecting a second time.
    let store = &simulation.store;
    // The exact device count pins every family term of `Elements::len`:
    // this 21-family deck leaves no all-zero adjacent pair except the
    // gains/summers and coupled/integrator tails (no SPICE rule populates
    // them), so the sum junctions are not equivalent under `+ -> -` /
    // `+ -> *` the way resistor-only stores leave them.
    assert_eq!(store.len(), 22, "22 devices across 21 families");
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
    // product) and 2 pairs in DC. Spice Q instances are Gummel-Poon
    // (Bjt1) since the GP surface migration.
    let mut bjt_triplets = Vec::new();
    let mut bjt_pairs = Vec::new();
    store.bjt1s.nonlinear_stamps(
        &x_vec,
        25.9e-3,
        &CompanionCoeffs::dc(),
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
        &CompanionCoeffs::dc(),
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
    // grounded, so one companion entry each.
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
