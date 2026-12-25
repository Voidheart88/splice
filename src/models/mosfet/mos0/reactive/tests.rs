//! Unit tests for the mos0 reactive (AC) stamps.

use super::*;

/// [Mos0Bundle] the numeric AC stamps are exact
///
/// **Given** a MOSFET with gate=0, drain=1, source=2 and gm=0.5, gds=0.2
/// **When** `ac_triples_numeric` is called
/// **Then** the gds block is [[0.2, -0.2], [-0.2, 0.2]] and the gm block is
/// [[0.5, -0.5], [-0.5, 0.5]] between (d, g) and (d, s)
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/reactive.rs` -
///   `Mos0Bundle::ac_triples_numeric`
///   (kills the `-` deletions on the off-diagonal stamps)
///
/// **Characterization**
/// - Exact gm/gds stamp table for known parameters; catches sign deletions
/// - on the off-diagonals.
///
/// Tags: [contract,models,numerical]
#[test]
fn ac_triples_numeric_stamps_exact() {
    let mos = Mos0Bundle::new(
        Arc::from("M1"),
        Some(Variable::new(Arc::from("G"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("D"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("S"), Unit::Volt, 2)),
        None,
        None,
    );
    let params = MOSFETACParams {
        gm: 0.5,
        gds: 0.2,
        ..Default::default()
    };
    assert_eq!(
        mos.ac_triples_numeric(&params).as_slice(),
        &[
            (1, 1, 0.2),
            (2, 2, 0.2),
            (1, 2, -0.2),
            (2, 1, -0.2),
            (1, 0, 0.5),
            (1, 2, -0.5),
            (2, 0, -0.5),
            (2, 2, 0.5),
        ]
    );
}

/// [Mos0Bundle] AC mode state round-trips through set and clear
///
/// **Given** a MOSFET bundle
/// **When** AC mode is set and then cleared
/// **Then** `is_in_ac_mode` reports the stored state faithfully
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/reactive.rs` - `Mos0Bundle::set_ac_mode`,
///   `clear_ac_mode`, `is_in_ac_mode`
///   (kills the no-op body replacement and the constant-true mutant)
///
/// Tags: [contract,models]
#[test]
fn ac_mode_state_round_trips() {
    let mut mos = Mos0Bundle::new(
        Arc::from("M1"),
        Some(Variable::new(Arc::from("G"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("D"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("S"), Unit::Volt, 2)),
        None,
        None,
    );
    assert!(!mos.is_in_ac_mode());
    mos.set_ac_mode(MOSFETACParams::default());
    assert!(mos.is_in_ac_mode());
    mos.clear_ac_mode();
    assert!(!mos.is_in_ac_mode());
}

/// [Mos0Bundle] the gate/drain-only AC stamp omits the source terms
///
/// **Given** a MOSFET with source left unconnected
/// **When** `ac_triples_numeric` and `ac_triples` are called
/// **Then** only the drain diagonal and the (d, g) transconductance entry
/// are stamped
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/reactive.rs` - `Mos0Bundle::ac_triples_numeric`,
///   `Mos0Bundle::ac_triples`
///   (pins the partial-connection branch after the unreachable source
///   stamp was deleted)
///
/// Tags: [contract,models]
#[test]
fn ac_triples_partial_connection_exact() {
    let mut mos = Mos0Bundle::new(
        Arc::from("M1"),
        Some(Variable::new(Arc::from("G"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("D"), Unit::Volt, 1)),
        None,
        None,
        None,
    );
    let params = MOSFETACParams {
        gm: 0.5,
        gds: 0.2,
        ..Default::default()
    };
    assert_eq!(
        mos.ac_triples_numeric(&params).as_slice(),
        &[(1, 1, 0.2), (1, 0, 0.5)]
    );

    mos.set_ac_mode(params);
    let complex = mos.ac_triples();
    let complex = complex.as_slice();
    assert_eq!(complex.len(), 2);
    assert_eq!(complex[0], (1, 1, Complex::new(0.2, 0.0)));
    assert_eq!(complex[1], (1, 0, Complex::new(0.5, 0.0)));
}

/// [Mos0Bundle] the AC susceptance stamps accumulate shared terminals
///
/// **Given** all four terminals connected and five terminal capacitances
/// **When** `ac_reactive_triples` runs at a known frequency
/// **Then** every entry equals `j·ω·C` with repeated positions summed,
/// in first-insertion order
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/reactive.rs` - `Mos0Bundle::ac_reactive_triples`,
///   `push_admittance`, `accumulate`, `accumulate_entries`
///   (kills the off-diagonal sign deletion and the accumulation logic)
///
/// Tags: [contract,models,numerical]
#[test]
fn ac_reactive_triples_accumulate_exactly() {
    let mut mos = Mos0Bundle::new(
        Arc::from("M1"),
        Some(Variable::new(Arc::from("G"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("D"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("S"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 3)),
        None,
    );
    let (cgs, cgd, cgb, cbd, cbs) = (2e-12, 3e-12, 5e-12, 7e-12, 11e-12);
    mos.set_ac_mode(MOSFETACParams {
        c_gs: cgs,
        c_gd: cgd,
        c_gb: cgb,
        c_bd: cbd,
        c_bs: cbs,
        ..MOSFETACParams::default()
    });
    let freq = 1e9;
    let omega = std::f64::consts::TAU * freq;
    let sus = |c: f64| Complex::new(0.0, omega * c);

    let t = mos.ac_reactive_triples(freq);
    assert_eq!(
        t.as_slice(),
        &[
            (0, 0, sus(cgs + cgd + cgb)),
            (2, 2, sus(cgs + cbs)),
            (0, 2, sus(-cgs)),
            (2, 0, sus(-cgs)),
            (1, 1, sus(cgd + cbd)),
            (0, 1, sus(-cgd)),
            (1, 0, sus(-cgd)),
            (3, 3, sus(cgb + cbd + cbs)),
            (0, 3, sus(-cgb)),
            (3, 0, sus(-cgb)),
            (3, 1, sus(-cbd)),
            (1, 3, sus(-cbd)),
            (3, 2, sus(-cbs)),
            (2, 3, sus(-cbs)),
        ]
    );
}
