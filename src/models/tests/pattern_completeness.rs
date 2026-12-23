/// Pattern-completeness tests: every position an element actually stamps
/// must be declared in `get_stamp_indices()`.
///
/// The SpliceSolver (and any pattern-based solver) initializes its sparsity
/// structure exclusively from `get_stamp_indices()`. A stamp whose `(row, col)`
/// is missing from that declaration is silently dropped at assembly time,
/// which can render the matrix singular. These tests pin the invariant
/// `actual stamp positions ⊆ declared pattern` for every element type.
use std::sync::Arc;

use crate::frontends::create_simulation_from_spice;
use crate::models::bjt::BJTACParams;
use crate::models::mosfet::MOSFETACParams;
use crate::models::*;
use crate::sim::PreparedSimulation;
use crate::sim::integration::CompanionCoeffs;
use crate::sim::options::IntegrationMethodEnum;
use crate::spot::Numeric;
use crate::spot::UT;

/// Netlist covering every element type supported by the SPICE frontend.
const ALL_ELEMENTS_NETLIST: &str = r#"
* pattern-completeness circuit
V1 n1 0 5
V2 n2 0 SINE 0 10 100 0
V3 n3 0 STEP 0 10 0.001
V4 n4 0 PULSE 0 5 0 1u 1u 5u 10u
I1 n5 0 0.01
R1 n1 n5 1000
C1 n5 0 1u
L1 n5 0 1m
L2 n6 0 1m
K1 L1 L2 0.9
D1 n6 0 DMOD
M1 n7 n1 n20 n21 NMOSMOD
Q1 n8 n1 0 QNPN
J1 n9 n1 0 JMOD
S1 n10 n11 n1 0 SMOD
W1 n12 n13 V1 CSWMOD
A1 n14 n15 gain 2.0
E1 n16 0 n1 0 2.0
G1 n17 0 n1 0 0.001
F1 n18 0 V1 2.0
H1 n19 0 V1 1000.0
.model DMOD D (is=1e-14 n=1)
.model NMOSMOD NMOS (vto=1.0 kp=100u)
.model QNPN NPN (bf=100)
.model JMOD NJF (beta=1e-3)
.model SMOD SW (ron=1k roff=1meg)
.model CSWMOD CSW (ron=1k roff=1meg)
.op
"#;

/// Netlist for AC pattern checks: every element with a working AC path.
///
/// JFET, SW and CSW are excluded because the AC pipeline does not
/// linearize them (see `linearize_circuit_for_ac` in `sim::ac`): calling
/// `get_ac_triples` on them panics in every backend since their stamp
/// evaluation needs an operating-point vector that AC dispatch does not
/// provide.
const AC_ELEMENTS_NETLIST: &str = r#"
* AC pattern-completeness circuit
V1 n1 0 5
R1 n1 n5 1000
C1 n5 0 1u
L1 n5 0 1m
L2 n6 0 1m
K1 L1 L2 0.9
D1 n6 0 DMOD
M1 n7 n1 n20 n21 NMOSMOD
Q1 n8 n1 0 QNPN
A1 n14 n15 gain 2.0
E1 n16 0 n1 0 2.0
G1 n17 0 n1 0 0.001
F1 n18 0 V1 2.0
H1 n19 0 V1 1000.0
I1 n5 0 0.01
.model DMOD D (is=1e-14 n=1)
.model NMOSMOD NMOS (vto=1.0 kp=100u)
.model QNPN NPN (bf=100)
.op
"#;

/// Operating point with moderate forward bias so nonlinear models stamp
/// their full Jacobian pattern (a zero vector can zero-out branches).
fn biased_x(len: usize) -> Vec<Numeric> {
    (0..len)
        .map(|i| 0.01f64.mul_add(i as Numeric, 0.6))
        .collect()
}

/// Switch the linearizable nonlinear devices into AC mode.
///
/// Mirrors `linearize_circuit_for_ac` in the AC analysis pipeline so
/// `get_ac_triples` exercises the small-signal stamp paths instead of the
/// nonlinear Jacobian (which needs an operating-point vector).
fn linearize_for_pattern_test(elements: &mut [Element]) {
    elements.iter_mut().for_each(|element| match element {
        Element::Diode(diode) => diode.set_ac_mode(1e-3, 1e-12),
        Element::Bjt0(bjt) => bjt.set_ac_mode(BJTACParams {
            gm: 1e-3,
            gpi: 1e-5,
            go: 1e-6,
            ..BJTACParams::default()
        }),
        Element::Mos0(mos) => mos.set_ac_mode(MOSFETACParams {
            gm: 1e-3,
            gds: 1e-6,
            gmb: 1e-5,
            ..MOSFETACParams::default()
        }),
        _ => {}
    });
}

/// Collect all positions an element actually stamps into A, across every
/// stamp path (constant, time-variant with all integration families,
/// nonlinear at a biased operating point).
fn actual_stamp_positions(element: &Element, x_vec: &[Numeric]) -> Vec<(usize, usize)> {
    let mut positions = Vec::new();

    let mut extend = |triples: &Option<Triples<Numeric, 16>>| {
        if let Some(triples) = triples {
            positions.extend(triples.as_slice().iter().map(|&(r, c, _)| (r, c)));
        }
    };

    extend(&element.get_constant_triples());

    // Time-variant stamps: exercise DC, backward Euler and trapezoidal
    // companion models so every reactive path reports its positions.
    [
        CompanionCoeffs::dc(),
        CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-6),
        CompanionCoeffs::for_method(&IntegrationMethodEnum::Trapezoidal, 1e-6),
        CompanionCoeffs::for_method(&IntegrationMethodEnum::GearBdf { order: 2 }, 1e-6),
    ]
    .iter()
    .for_each(|coeffs| extend(&element.get_time_variant_triples(coeffs)));

    if let Some(triples) = element.get_nonlinear_triples(x_vec, UT) {
        positions.extend(triples.iter().map(|&(r, c, _)| (r, c)));
    }

    positions
}

/// Verify one element's declared pattern covers its actual stamps.
fn assert_pattern_covers_stamps(element: &Element, x_vec: &[Numeric], label: &str) {
    let declared: std::collections::HashSet<(usize, usize)> = element
        .get_stamp_indices()
        .map(|indices| indices.into_iter().collect())
        .unwrap_or_default();

    let actual = actual_stamp_positions(element, x_vec);

    actual.iter().for_each(|&(row, col)| {
        assert!(
            declared.contains(&(row, col)),
            "{label}: stamp at ({row}, {col}) is missing from get_stamp_indices() \
             pattern {declared:?} - a pattern-based solver would drop this entry"
        );
    });
}

/// Element pattern covers its actual stamps (all element types)
///
/// **Given** a circuit containing every SPICE-supported element type
/// **When** the declared triple-index pattern is compared with the positions
///         each element actually stamps (constant, time-variant under all
///         integration methods, nonlinear at a biased operating point)
/// **Then** every stamped position is declared in the pattern, so
///         pattern-based solvers never silently drop a stamp
///
/// **Characterization**
/// - Catches a stamp position missing from the declared pattern (which a
///   pattern solver would silently drop); the oracle is the subset
///   invariant over every element type and stamp path, independent of any
///   expected matrix values.
///
/// Tags: [invariant,pattern,integration]
#[test]
fn test_stamp_pattern_is_complete_superset() {
    let sim = create_simulation_from_spice(ALL_ELEMENTS_NETLIST).expect("parse");
    let sim = PreparedSimulation::try_from(sim)
        .expect("prepare")
        .into_inner();
    let x_vec = biased_x(sim.variables.len() + 4);

    assert!(
        !sim.elements.is_empty(),
        "netlist must produce elements to test"
    );

    sim.elements
        .iter()
        .for_each(|element| assert_pattern_covers_stamps(element, &x_vec, element.name().as_ref()));
}

/// Complex pattern covers the element's AC stamp positions (all element types)
///
/// **Given** a circuit containing every element type with a working AC path,
///         with the nonlinear devices linearized into small-signal mode
///         (mirroring the AC analysis pipeline)
/// **When** the declared complex triple-index pattern is compared with the
///         positions each element stamps through `get_ac_triples` at
///         multiple frequencies
/// **Then** every AC-stamped position is declared in the complex pattern,
///         so pattern-based solvers never silently drop an AC admittance
///
/// **Characterization**
/// - Same subset invariant for AC admittances across three frequencies,
///   with devices linearized as the AC pipeline does.
///
/// Tags: [invariant,pattern,integration]
#[test]
fn test_ac_stamp_pattern_is_complete_superset() {
    let sim = create_simulation_from_spice(AC_ELEMENTS_NETLIST).expect("parse");
    let mut sim = PreparedSimulation::try_from(sim)
        .expect("prepare")
        .into_inner();
    linearize_for_pattern_test(&mut sim.elements);

    sim.elements.iter().for_each(|element| {
        [1.0, 159.15, 1e6].iter().for_each(|&freq| {
            assert_ac_pattern_covers_stamps(element, freq);
        });
    });
}

/// Assert one element's AC stamps at `freq` stay inside its declared
/// complex pattern.
fn assert_ac_pattern_covers_stamps(element: &Element, freq: Numeric) {
    let declared: std::collections::HashSet<(usize, usize)> = element
        .get_cplx_stamp_indices()
        .map(|indices| indices.into_iter().collect())
        .unwrap_or_default();

    let stamps: Vec<(usize, usize)> = element
        .get_ac_constant_triples()
        .into_iter()
        .chain(element.get_ac_reactive_triples(freq))
        .flat_map(|triples| triples.as_slice().to_vec())
        .map(|(row, col, _)| (row, col))
        .collect();
    stamps.iter().for_each(|&(row, col)| {
        assert!(
            declared.contains(&(row, col)),
            "{}: AC stamp at ({row}, {col}) at {freq} Hz is missing \
             from get_cplx_stamp_indices() pattern {declared:?} - a \
             pattern-based solver would drop this entry",
            element.name()
        );
    });
}

/// Linearized diode's AC stamps are covered by the complex pattern
///
/// **Given** a diode switched into small-signal AC mode (as done by the AC
///         analysis linearization), stamping admittance `g + jωC`
/// **When** the diode's `ac_triples` positions are compared with the
///         positions it declares via `get_cplx_stamp_indices`
/// **Then** every AC-stamped position is declared, so the complex pattern
///         survives the nonlinear → small-signal transition
///
/// **Characterization**
/// - Catches a complex pattern that loses entries in the
///   nonlinear -> small-signal transition of a diode.
///
/// Tags: [invariant,pattern,boundary]
#[test]
fn test_diode_ac_mode_pattern_covers_stamps() {
    let anode = Variable::new(Arc::from("a"), Unit::Volt, 1);
    let cathode = Variable::new(Arc::from("c"), Unit::Volt, 2);
    let mut diode = DiodeBundle::new(Arc::from("D1"), Some(anode), Some(cathode), None, None);
    diode.set_ac_mode(1e-3, 1e-12);
    let element = Element::Diode(diode);

    let declared: std::collections::HashSet<(usize, usize)> = element
        .get_cplx_stamp_indices()
        .map(|indices| indices.into_iter().collect())
        .unwrap_or_default();

    [1.0, 1e6].iter().for_each(|&freq| {
        let parts = [
            element.get_ac_constant_triples(),
            element.get_ac_reactive_triples(freq),
        ];
        assert!(
            parts.iter().any(Option::is_some),
            "AC-mode diode must stamp admittance"
        );
        let positions: Vec<(usize, usize)> = parts
            .iter()
            .flatten()
            .flat_map(|triples| triples.as_slice())
            .map(|&(row, col, _)| (row, col))
            .collect();
        positions.iter().for_each(|&(row, col)| {
            assert!(
                declared.contains(&(row, col)),
                "AC-mode diode stamp at ({row}, {col}) at {freq} Hz is missing \
                 from the complex pattern {declared:?}"
            );
        });
    });
}

/// Element pattern covers actual stamps for non-SPICE element types
///
/// **Given** Integrator, Summer and Bjt1 elements constructed directly
///         (these have no SPICE frontend syntax)
/// **When** the declared pattern is compared with the actual stamps
/// **Then** every stamped position is declared in the pattern
///
/// **Characterization**
/// - Covers element types with no SPICE syntax (Integrator, Summer,
///   Bjt1) under the same subset invariant.
///
/// Tags: [invariant,pattern,integration]
#[test]
fn test_stamp_pattern_is_complete_superset_non_spice_elements() {
    let input = Variable::new(Arc::from("vin"), Unit::Volt, 10);
    let output = Variable::new(Arc::from("vout"), Unit::Volt, 11);
    let base = Variable::new(Arc::from("vb"), Unit::Volt, 12);
    let collector = Variable::new(Arc::from("vc"), Unit::Volt, 13);
    let emitter = Variable::new(Arc::from("ve"), Unit::Volt, 14);
    let x_vec = biased_x(20);

    let integrator = Element::Integrator(IntegratorBundle::new(
        Arc::from("INT1"),
        Some(input.clone()),
        Some(output.clone()),
        1.0,
        0.0,
    ));
    assert_pattern_covers_stamps(&integrator, &x_vec, "Integrator");

    let summer = Element::Summer(SummerBundle::new(
        Arc::from("SUM1"),
        vec![input, output],
        Some(emitter.clone()),
        None,
    ));
    assert_pattern_covers_stamps(&summer, &x_vec, "Summer");

    let bjt1 = Element::Bjt1(Bjt1Bundle::new(
        Arc::from("Q1"),
        Some(base),
        Some(collector),
        Some(emitter),
        None,
    ));
    assert_pattern_covers_stamps(&bjt1, &x_vec, "Bjt1");
}
