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
