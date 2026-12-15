/// Pattern-completeness tests: every position an element actually stamps
/// must be declared in `get_triple_indices()`.
///
/// The SpliceSolver (and any pattern-based solver) initializes its sparsity
/// structure exclusively from `get_triple_indices()`. A stamp whose `(row, col)`
/// is missing from that declaration is silently dropped at assembly time,
/// which can render the matrix singular. These tests pin the invariant
/// `actual stamp positions ⊆ declared pattern` for every element type.
use std::sync::Arc;

use crate::frontends::create_simulation_from_spice;
use crate::models::*;
use crate::sim::integration::CompanionCoeffs;
use crate::sim::options::IntegrationMethodEnum;
use crate::sim::prepare_simulation;
use crate::spot::Numeric;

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
M1 n7 n1 0 0 NMOSMOD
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

/// Operating point with moderate forward bias so nonlinear models stamp
/// their full Jacobian pattern (a zero vector can zero-out branches).
fn biased_x(len: usize) -> Vec<Numeric> {
    (0..len)
        .map(|i| 0.01f64.mul_add(i as Numeric, 0.6))
        .collect()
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

    if let Some(triples) = element.get_nonlinear_triples(x_vec) {
        positions.extend(triples.iter().map(|&(r, c, _)| (r, c)));
    }

    positions
}

/// Verify one element's declared pattern covers its actual stamps.
fn assert_pattern_covers_stamps(element: &Element, x_vec: &[Numeric], label: &str) {
    let declared: std::collections::HashSet<(usize, usize)> = element
        .get_triple_indices()
        .map(|indices| indices.into_iter().collect())
        .unwrap_or_default();

    let actual = actual_stamp_positions(element, x_vec);

    actual.iter().for_each(|&(row, col)| {
        assert!(
            declared.contains(&(row, col)),
            "{label}: stamp at ({row}, {col}) is missing from get_triple_indices() \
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
#[test]
fn test_stamp_pattern_is_complete_superset() {
    let sim = create_simulation_from_spice(ALL_ELEMENTS_NETLIST).expect("parse");
    let sim = prepare_simulation(sim, false).expect("prepare");
    let x_vec = biased_x(sim.variables.len() + 4);

    assert!(
        !sim.elements.is_empty(),
        "netlist must produce elements to test"
    );

    sim.elements
        .iter()
        .for_each(|element| assert_pattern_covers_stamps(element, &x_vec, element.name().as_ref()));
}

/// Element pattern covers actual stamps for non-SPICE element types
///
/// **Given** Integrator, Summer and Bjt1 elements constructed directly
///         (these have no SPICE frontend syntax)
/// **When** the declared pattern is compared with the actual stamps
/// **Then** every stamped position is declared in the pattern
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
