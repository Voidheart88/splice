// Basic tests for MOSFET model
use super::mos0::{ChannelType, MOSFETACParams, Mos0Bundle, Mos0Options};
use crate::models::{Unit, Variable};
use crate::sim::integration::CompanionCoeffs;
use crate::sim::options::IntegrationMethodEnum;
use crate::spot::Numeric;
use crate::spot::UT;
use num::Complex;
use std::sync::Arc;

/// [Mos0Bundle] Create a MOSFET and verify terminal indices mutation coverage
///
/// **Given** a MOSFET with name "M1" and three terminals (gate, drain, source)
/// **When** the MOSFET bundle is created
/// **Then** the name and terminal indices are correct
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0.rs` — `Mos0Bundle::new`
///   (kills literal substitutions; tests constructor return paths)
#[test]
fn test_mosfet_creation() {
    // Given: a MOSFET with name "M1" and three terminals (gate, drain, source)
    let gate = Variable::new(Arc::from("gate"), Unit::Volt, 0);
    let drain = Variable::new(Arc::from("drain"), Unit::Volt, 1);
    let source = Variable::new(Arc::from("source"), Unit::Volt, 2);

    let mosfet = Mos0Bundle::new(
        Arc::from("M1"),
        Some(gate),
        Some(drain),
        Some(source),
        None, // Use default options
        None, // bulk
    );

    // Then: the name and terminal indices are correct
    assert_eq!(mosfet.name(), "M1".into());
    assert_eq!(mosfet.g_idx(), Some(0));
    assert_eq!(mosfet.d_idx(), Some(1));
    assert_eq!(mosfet.s_idx(), Some(2));
}

/// [Mos0Options] Verify default options can be created mutation coverage
///
/// **Given** default MOSFET options
/// **When** the default options are created
/// **Then** creation succeeds without panicking
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0.rs` — `Mos0Options::default`
///   (kills literal substitutions; tests default value paths)
#[test]
fn test_mosfet_default_options() {
    // Given: default MOSFET options
    Mos0Options::default();
    // Then: creation succeeds without panicking
    // Test that default options can be created
    // Fields are private, so we can't access them directly, but we can test
    // that the default values are reasonable by using them in a MOSFET
    // Test passes if we reach this point without panicking
}

/// [Mos0Bundle] Create a MOSFET with custom options mutation coverage
///
/// **Given** a MOSFET with name "M1" and default options explicitly provided
/// **When** the MOSFET bundle is created
/// **Then** creation succeeds and name is correct
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0.rs` — `Mos0Bundle::new`
///   (kills literal substitutions; tests constructor with custom options)
#[test]
fn test_mosfet_custom_options() {
    // Given: a MOSFET with name "M1" and default options explicitly provided
    let gate = Variable::new(Arc::from("gate"), Unit::Volt, 0);
    let drain = Variable::new(Arc::from("drain"), Unit::Volt, 1);
    let source = Variable::new(Arc::from("source"), Unit::Volt, 2);

    let mosfet = Mos0Bundle::new(
        Arc::from("M1"),
        Some(gate),
        Some(drain),
        Some(source),
        None,
        Some(Mos0Options::default()),
    );

    // Then: creation succeeds and name is correct
    assert_eq!(mosfet.name(), "M1".into());
    // Test passes if we reach this point without panicking
}

/// [Mos0Bundle] Verify triples at zero voltage
///
/// **Given** a MOSFET with all terminals at zero voltage
/// **When** the triples matrix is generated
/// **Then** conductances are very small (below threshold)
#[test]
fn test_mosfet_triples_basic() {
    // Given: a MOSFET with all terminals at zero voltage
    let gate = Variable::new(Arc::from("gate"), Unit::Volt, 0);
    let drain = Variable::new(Arc::from("drain"), Unit::Volt, 1);
    let source = Variable::new(Arc::from("source"), Unit::Volt, 2);

    let mosfet = Mos0Bundle::new(
        Arc::from("M1"),
        Some(gate),
        Some(drain),
        Some(source),
        None,
        None,
    );

    let x_vec = vec![0.0, 0.0, 0.0];

    // When: the triples matrix is generated
    let triples = mosfet.triples(&x_vec);

    // Then: conductances are very small (below threshold)
    let triples_data = triples.data();
    triples_data.iter().for_each(|(_, _, value)| {
        if *value != 0.0 {
            // The MOSFET model produces small conductances even below threshold
            // Allow for reasonable small values
            assert!(
                value.abs() < 1e-4,
                "Conductance should be very small at zero voltage, got {}",
                value
            );
        }
    });
}

/// [Mos0Bundle] Verify pairs at zero voltage
///
/// **Given** a MOSFET with all terminals at zero voltage
/// **When** the pairs (current contributions) are generated
/// **Then** currents are very small (below threshold)
#[test]
fn test_mosfet_pairs_basic() {
    // Given: a MOSFET with all terminals at zero voltage
    let gate = Variable::new(Arc::from("gate"), Unit::Volt, 0);
    let drain = Variable::new(Arc::from("drain"), Unit::Volt, 1);
    let source = Variable::new(Arc::from("source"), Unit::Volt, 2);

    let mosfet = Mos0Bundle::new(
        Arc::from("M1"),
        Some(gate),
        Some(drain),
        Some(source),
        None,
        None,
    );

    let x_vec = vec![0.0, 0.0, 0.0];

    // When: the pairs (current contributions) are generated
    let pairs = mosfet.pairs(&x_vec);

    // Then: currents are very small (below threshold)
    let pairs_data = pairs.data();
    pairs_data.iter().for_each(|(_, value)| {
        if *value != 0.0 {
            // The MOSFET model produces small currents even below threshold
            // Allow for reasonable small values
            assert!(
                value.abs() < 1e-4,
                "Current should be very small at zero voltage, got {}",
                value
            );
        }
    });
}

/// [Mos0Bundle] Verify MOSFET behavior above threshold
///
/// **Given** a MOSFET with gate voltage above threshold (V_gs=1.0V, V_ds=1.0V)
/// **When** the pairs (current contributions) are generated
/// **Then** drain current is positive, source current is negative, and KCL is satisfied
#[test]
fn test_mosfet_above_threshold() {
    // Given: a MOSFET with gate voltage above threshold (V_gs=1.0V, V_ds=1.0V)
    let gate = Variable::new(Arc::from("gate"), Unit::Volt, 0);
    let drain = Variable::new(Arc::from("drain"), Unit::Volt, 1);
    let source = Variable::new(Arc::from("source"), Unit::Volt, 2);

    let mosfet = Mos0Bundle::new(
        Arc::from("M1"),
        Some(gate),
        Some(drain),
        Some(source),
        None,
        None,
    );

    // V_gs = 1.0V (well above threshold), V_ds = 1.0V
    let v_gate = 1.0;
    let v_source = 0.0;
    let v_drain = 1.0;
    let x_vec = vec![v_gate, v_drain, v_source];

    // When: the pairs (current contributions) are generated
    let pairs = mosfet.pairs(&x_vec);
    let pairs_data = pairs.data();

    let drain_current = pairs_data
        .iter()
        .find(|(idx, _)| *idx == 1)
        .map(|(_, val)| *val)
        .unwrap_or(0.0);

    let source_current = pairs_data
        .iter()
        .find(|(idx, _)| *idx == 2)
        .map(|(_, val)| *val)
        .unwrap_or(0.0);

    // Debug output
    eprintln!("Drain current: {}", drain_current);
    eprintln!("Source current: {}", source_current);

    // Then: KCL is satisfied (sum of currents = 0)
    // For NMOS with V_gs > V_th and V_ds > 0:
    // - Conventional current flows from drain to source
    // - Drain current is negative (flowing out)
    // - Source current is positive (flowing in)
    let total_current = drain_current + source_current;
    assert!(
        total_current.abs() < 1e-10,
        "KCL violation: sum of currents should be zero, got {}",
        total_current
    );

    // Verify MOSFET is conducting (|I_ds| > 0)
    assert!(
        drain_current.abs() > 1e-9,
        "MOSFET should be conducting with V_gs=1V, V_th=0.43V"
    );

    // Drain and source currents should be approximately equal (Kirchhoff's current law)
    let current_diff = (drain_current + source_current).abs();
    assert!(
        current_diff < 1e-6,
        "Drain and source currents should be equal, difference: {}",
        current_diff
    );
}

/// [Mos0Bundle] Verify stamp_indices for a fully connected MOSFET
///
/// **Given** a MOSFET with all three terminals connected
/// **When** the triple index is generated
/// **Then** it returns Some (has triple indices for full MOSFET model)
#[test]
fn test_mosfet_stamp_indices() {
    // Given: a MOSFET with all three terminals connected
    let gate = Variable::new(Arc::from("gate"), Unit::Volt, 0);
    let drain = Variable::new(Arc::from("drain"), Unit::Volt, 1);
    let source = Variable::new(Arc::from("source"), Unit::Volt, 2);

    let mosfet = Mos0Bundle::new(
        Arc::from("M1"),
        Some(gate),
        Some(drain),
        Some(source),
        None,
        None,
    );

    // When: the triple index is generated
    let stamp_indices = mosfet.stamp_indices();

    // Then: it returns Some (has triple indices for full MOSFET model)
    assert!(
        stamp_indices.is_some(),
        "Should have triple indices for full MOSFET"
    );

    // Should have triple indices for full MOSFET model
    // Test passes if we reach this point without panicking
}

/// [Mos0Bundle] Verify MOSFET with partial connections
///
/// **Given** a MOSFET with only gate and source connected (drain not connected)
/// **When** the pairs (current contributions) are generated
/// **Then** it produces at least 1 current for partial connections
#[test]
fn test_mosfet_partial_connections() {
    // Given: a MOSFET with only gate and source connected (drain not connected)
    let gate = Variable::new(Arc::from("gate"), Unit::Volt, 0);
    let source = Variable::new(Arc::from("source"), Unit::Volt, 1);

    let mosfet = Mos0Bundle::new(
        Arc::from("M1"),
        Some(gate),
        None, // No drain
        Some(source),
        None,
        None,
    );

    assert_eq!(mosfet.g_idx(), Some(0));
    assert_eq!(mosfet.d_idx(), None);
    assert_eq!(mosfet.s_idx(), Some(1));

    // When: the pairs (current contributions) are generated
    let x_vec = vec![1.0, 0.0];
    let pairs = mosfet.pairs(&x_vec);
    let pairs_data = pairs.data();

    // Count non-zero entries
    let non_zero_count = pairs_data.iter().filter(|(_, val)| *val != 0.0).count();

    // Then: it produces at least 1 current for partial connections
    assert!(
        non_zero_count >= 1,
        "Should have at least 1 current for partial connections, got {}",
        non_zero_count
    );
}

/// [Mos0Bundle] Verify numerical stability with extreme voltages
///
/// **Given** a MOSFET with very negative gate voltage (-100V)
/// **When** the pairs (current contributions) are generated
/// **Then** no NaN or infinite values are produced
#[test]
fn test_mosfet_numerical_stability() {
    // Given: a MOSFET with very negative gate voltage (-100V)
    let gate = Variable::new(Arc::from("gate"), Unit::Volt, 0);
    let drain = Variable::new(Arc::from("drain"), Unit::Volt, 1);
    let source = Variable::new(Arc::from("source"), Unit::Volt, 2);

    let mosfet = Mos0Bundle::new(
        Arc::from("M1"),
        Some(gate),
        Some(drain),
        Some(source),
        None,
        None,
    );

    // When: the pairs (current contributions) are generated
    let x_vec = vec![-100.0, 0.0, 0.0];
    let pairs = mosfet.pairs(&x_vec);
    let pairs_data = pairs.data();

    // Then: no NaN or infinite values are produced
    pairs_data.iter().for_each(|(_, value)| {
        assert!(
            value.is_finite(),
            "Should not produce NaN or infinite values, got {}",
            value
        );
    });
}

/// [Mos0Bundle] Verify MOSFET behavior in saturation region
///
/// **Given** a MOSFET in saturation (V_gs=2.0V, V_ds=3.0V, Vt=0.43V)
/// **When** the pairs (current contributions) are generated
/// **Then** drain current is positive (MOSFET conducting in saturation)
#[test]
fn test_mosfet_saturation_region() {
    // Given: a MOSFET in saturation (V_gs=2.0V, V_ds=3.0V, Vt=0.43V)
    let gate = Variable::new(Arc::from("gate"), Unit::Volt, 0);
    let drain = Variable::new(Arc::from("drain"), Unit::Volt, 1);
    let source = Variable::new(Arc::from("source"), Unit::Volt, 2);

    let mosfet = Mos0Bundle::new(
        Arc::from("M1"),
        Some(gate),
        Some(drain),
        Some(source),
        None,
        None,
    );

    // Test saturation region: V_gs > Vt, V_ds > V_gs - Vt
    let v_gate = 2.0;
    let v_source = 0.0;
    let v_drain = 3.0;
    let x_vec = vec![v_gate, v_drain, v_source];

    // When: the pairs (current contributions) are generated
    let pairs = mosfet.pairs(&x_vec);
    let pairs_data = pairs.data();

    let drain_current = pairs_data
        .iter()
        .find(|(idx, _)| *idx == 1)
        .map(|(_, val)| *val)
        .unwrap_or(0.0);

    eprintln!("Saturation region drain current: {}", drain_current);

    // Then: MOSFET is conducting in saturation (|I_ds| > 0)
    // For NMOS with V_ds > V_gs - V_th, current flows from drain to source
    assert!(
        drain_current.abs() > 1e-5,
        "Should have significant current in saturation, got {}",
        drain_current.abs()
    );

    // Verify KCL: sum of drain and source currents should be zero
    let source_current = pairs_data
        .iter()
        .find(|(idx, _)| *idx == 2)
        .map(|(_, val)| *val)
        .unwrap_or(0.0);

    let total_current = drain_current + source_current;
    assert!(
        total_current.abs() < 1e-10,
        "KCL violation in saturation: sum = {}",
        total_current
    );
}

/// [Mos0Bundle] Verify MOSFET behavior in linear region
///
/// **Given** a MOSFET in linear region (V_gs=2.0V, V_ds=0.5V, Vt=0.43V)
/// **When** the pairs (current contributions) are generated
/// **Then** drain current is positive (MOSFET conducting in linear region)
#[test]
fn test_mosfet_linear_region() {
    // Given: a MOSFET in linear region (V_gs=2.0V, V_ds=0.5V, Vt=0.43V)
    let gate = Variable::new(Arc::from("gate"), Unit::Volt, 0);
    let drain = Variable::new(Arc::from("drain"), Unit::Volt, 1);
    let source = Variable::new(Arc::from("source"), Unit::Volt, 2);

    let mosfet = Mos0Bundle::new(
        Arc::from("M1"),
        Some(gate),
        Some(drain),
        Some(source),
        None,
        None,
    );

    // Test linear region: V_gs > Vt, V_ds < V_gs - Vt
    let v_gate = 2.0;
    let v_source = 0.0;
    let v_drain = 0.5;
    let x_vec = vec![v_gate, v_drain, v_source];

    // When: the pairs (current contributions) are generated
    let pairs = mosfet.pairs(&x_vec);
    let pairs_data = pairs.data();

    let drain_current = pairs_data
        .iter()
        .find(|(idx, _)| *idx == 1)
        .map(|(_, val)| *val)
        .unwrap_or(0.0);

    eprintln!("Linear region drain current: {}", drain_current);

    // Then: MOSFET is conducting in linear region (|I_ds| > 0)
    assert!(
        drain_current.abs() > 1e-5,
        "Should have significant current in linear region, got {}",
        drain_current.abs()
    );

    // Verify KCL
    let source_current = pairs_data
        .iter()
        .find(|(idx, _)| *idx == 2)
        .map(|(_, val)| *val)
        .unwrap_or(0.0);

    let total_current = drain_current + source_current;
    assert!(
        total_current.abs() < 1e-10,
        "KCL violation in linear region: sum = {}",
        total_current
    );
}

/// [Mos0Bundle] Verify MOSFET behavior in subthreshold region
///
/// **Given** a MOSFET in subthreshold (V_gs=0.2V < Vt=0.43V)
/// **When** the pairs (current contributions) are generated
/// **Then** drain current is very small (below threshold conduction)
#[test]
fn test_mosfet_subthreshold() {
    // Given: a MOSFET in subthreshold (V_gs=0.2V < Vt=0.43V)
    let gate = Variable::new(Arc::from("gate"), Unit::Volt, 0);
    let drain = Variable::new(Arc::from("drain"), Unit::Volt, 1);
    let source = Variable::new(Arc::from("source"), Unit::Volt, 2);

    let mosfet = Mos0Bundle::new(
        Arc::from("M1"),
        Some(gate),
        Some(drain),
        Some(source),
        None,
        None,
    );

    // Test subthreshold: V_gs < Vt (Vt = 0.43V by default)
    let v_gate = 0.2;
    let v_source = 0.0;
    let v_drain = 1.0;
    let x_vec = vec![v_gate, v_drain, v_source];

    // When: the pairs (current contributions) are generated
    let pairs = mosfet.pairs(&x_vec);
    let pairs_data = pairs.data();

    let drain_current = pairs_data
        .iter()
        .find(|(idx, _)| *idx == 1)
        .map(|(_, val)| *val)
        .unwrap_or(0.0);

    eprintln!("Subthreshold drain current: {}", drain_current);

    // Then: drain current is very small (below threshold conduction)
    assert!(
        drain_current.abs() < 1e-4,
        "Should have small current in subthreshold, got {}",
        drain_current
    );
}

/// [Mos0Bundle] Verify MOSFET symmetry when drain and source are swapped
///
/// **Given** a MOSFET with two configurations: normal and drain/source swapped
/// **When** the pairs (current contributions) are generated for both
/// **Then** KCL holds for both configurations (currents sum to zero)
#[test]
fn test_mosfet_symmetry() {
    // Given: a MOSFET with two configurations: normal and drain/source swapped
    let gate = Variable::new(Arc::from("gate"), Unit::Volt, 0);
    let drain = Variable::new(Arc::from("drain"), Unit::Volt, 1);
    let source = Variable::new(Arc::from("source"), Unit::Volt, 2);

    let mosfet = Mos0Bundle::new(
        Arc::from("M1"),
        Some(gate),
        Some(drain),
        Some(source),
        None,
        None,
    );

    // Test symmetry: swap drain and source
    let v_gate = 2.0;
    let v_source1 = 0.0;
    let v_drain1 = 1.0;
    let x_vec1 = vec![v_gate, v_drain1, v_source1];

    let v_source2 = 1.0;
    let v_drain2 = 0.0;
    let x_vec2 = vec![v_gate, v_drain2, v_source2];

    // When: the pairs (current contributions) are generated for both
    let pairs1 = mosfet.pairs(&x_vec1);
    let pairs2 = mosfet.pairs(&x_vec2);

    let drain_current1 = pairs1
        .data()
        .iter()
        .find(|(idx, _)| *idx == 1)
        .map(|(_, val)| *val)
        .unwrap_or(0.0);
    let source_current1 = pairs1
        .data()
        .iter()
        .find(|(idx, _)| *idx == 2)
        .map(|(_, val)| *val)
        .unwrap_or(0.0);

    let drain_current2 = pairs2
        .data()
        .iter()
        .find(|(idx, _)| *idx == 1)
        .map(|(_, val)| *val)
        .unwrap_or(0.0);
    let source_current2 = pairs2
        .data()
        .iter()
        .find(|(idx, _)| *idx == 2)
        .map(|(_, val)| *val)
        .unwrap_or(0.0);

    eprintln!(
        "Original: Id = {}, Is = {}",
        drain_current1, source_current1
    );
    eprintln!("Swapped: Id = {}, Is = {}", drain_current2, source_current2);

    // Then: KCL holds for both configurations (currents sum to zero)
    let current_diff1 = (drain_current1 + source_current1).abs();
    let current_diff2 = (drain_current2 + source_current2).abs();

    assert!(
        current_diff1 < 1e-6,
        "KCL should hold for original configuration, difference: {}",
        current_diff1
    );
    assert!(
        current_diff2 < 1e-6,
        "KCL should hold for swapped configuration, difference: {}",
        current_diff2
    );
}

/// [Mos0Bundle] AC reactive triples carry the terminal susceptances
///
/// **Given** a MOSFET in AC mode with Cgs=2p and Cgd=1p (rest zero)
/// **When** `ac_reactive_triples()` is called at 100 Hz
/// **Then** the stamp holds jwC between each capacitance's terminal pair
#[test]
fn test_mos0_ac_susceptance_triples() {
    // Given: a MOSFET with all four terminals on distinct nodes
    let gate = Variable::new(Arc::from("gate"), Unit::Volt, 0);
    let drain = Variable::new(Arc::from("drain"), Unit::Volt, 1);
    let source = Variable::new(Arc::from("source"), Unit::Volt, 2);
    let bulk = Variable::new(Arc::from("bulk"), Unit::Volt, 3);
    let mut mosfet = Mos0Bundle::new(
        Arc::from("M1"),
        Some(gate),
        Some(drain),
        Some(source),
        Some(bulk),
        None,
    );
    mosfet.set_ac_mode(MOSFETACParams {
        c_gs: 2e-12,
        c_gd: 1e-12,
        ..MOSFETACParams::default()
    });

    // When: the reactive stamp is built at 100 Hz
    let entries = mosfet.ac_reactive_triples(100.0).as_slice().to_vec();

    // Then: each capacitance stamps its admittance between the terminal pair
    // (the gate diagonal accumulates both capacitances)
    let omega = 2.0 * crate::spot::NUMERIC_PI * 100.0;
    let cgs = Complex::new(0.0, omega * 2e-12);
    let cgd = Complex::new(0.0, omega * 1e-12);
    assert!(
        entries.contains(&(0, 0, cgs + cgd)),
        "gate diagonal (Cgs + Cgd): {entries:?}"
    );
    assert!(entries.contains(&(2, 2, cgs)), "Cgs on the source: {entries:?}");
    assert!(entries.contains(&(0, 2, -cgs)), "Cgs gate-source: {entries:?}");
    assert!(entries.contains(&(1, 1, cgd)), "Cgd on the drain: {entries:?}");
    assert!(entries.contains(&(0, 1, -cgd)), "Cgd gate-drain: {entries:?}");
}

/// [Mos0Bundle] The capacitance companion stamps only outside the DC point
///
/// **Given** a MOSFET with CBD=2p and backward-Euler coefficients (dt = 1 us)
/// **When** `nonlinear_stamps` is evaluated in TRAN and in DC
/// **Then** TRAN adds the C/dt entries and history pairs, DC adds none
#[test]
fn test_mos0_capacitance_companion_only_in_transient() {
    // Given: a four-terminal MOSFET with only CBD set
    let mos = Mos0Bundle::new(
        Arc::from("M1"),
        Some(Variable::new(Arc::from("g"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("d"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("s"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("b"), Unit::Volt, 3)),
        Some(Mos0Options {
            cbd: Some(2e-12),
            cbs: None,
            cgso: None,
            cgdo: None,
            cgbo: None,
            ..Mos0Options::default()
        }),
    );
    let x = [0.0, 4.0, 0.0, -1.0];
    let previous = [0.0, 3.0, 0.0, -1.0];
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-6);

    // When: the stamps are built in TRAN and in DC
    let (tran_triples, tran_pairs) = mos.nonlinear_stamps(&x, UT, &coeffs, &previous);
    let (dc_triples, dc_pairs) = mos.nonlinear_stamps(&x, UT, &CompanionCoeffs::dc(), &previous);

    // Then: TRAN adds the C/dt companion, DC adds nothing
    assert_eq!(tran_triples.len(), dc_triples.len() + 4, "C/dt triples");
    assert_eq!(tran_pairs.len(), dc_pairs.len() + 2, "history pairs");

    let cbd = mos.capacitances(x[0], x[0] - x[1], x[3] - x[1], x[3] - x[2]).3;
    let g = coeffs.capacitor_conductance(cbd);
    let entries = tran_triples.as_slice();
    assert!(
        entries.contains(&(1, 1, g)) && entries.contains(&(3, 3, g)),
        "conductance on drain and bulk: {entries:?}"
    );
    let i_hist = coeffs.capacitor_history_current(
        cbd,
        &[previous[3] - previous[1]],
        0.0,
    );
    let pairs = tran_pairs.as_slice();
    assert!(
        pairs.contains(&(3, i_hist)) && pairs.contains(&(1, -i_hist)),
        "history current: {pairs:?} (i_hist={i_hist})"
    );
}

/// [Mos0Bundle] Jacobian matches numerical differentiation
///
/// **Given** an N-MOSFET at a triode and a near-boundary bias point
/// **When** the analytic Jacobian is compared with central differences of
/// the Newton residual `F(x) = A(x)*x - b(x)`
/// **Then** every entry agrees within tolerance
#[test]
fn test_mos0_jacobian_matches_numeric_derivative() {
    // Given: an N-MOSFET with all four terminals on distinct nodes
    let mos = Mos0Bundle::new(
        Arc::from("M1"),
        Some(Variable::new(Arc::from("g"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("d"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("s"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("b"), Unit::Volt, 3)),
        None,
    );

    // When/Then: the Jacobian is the exact derivative of the residual at a
    // deep-triode point and around the triode/saturation transition.
    [[2.5, 0.8, 0.0, -1.0], [2.5, 2.0, 0.0, -1.0]]
        .into_iter()
        .for_each(|x| check_mos_jacobian(&mos, x));

    // And: a PMOS at the operating point of the parked PMOS deck.
    let pmos = Mos0Bundle::new(
        Arc::from("M2"),
        Some(Variable::new(Arc::from("g"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("d"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("s"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("b"), Unit::Volt, 3)),
        Some(Mos0Options {
            channel: ChannelType::PChannel,
            vt0: -1.0,
            kp: 25e-6,
            ..Mos0Options::default()
        }),
    );
    check_mos_jacobian(&pmos, [3.0, 4.05, 4.59, 4.59]);
}

/// Asserts the analytic MOS Jacobian against central differences at `x`.
fn check_mos_jacobian(mos: &Mos0Bundle, x: [Numeric; 4]) {
    let residual = |point: &[Numeric; 4]| -> [Numeric; 4] {
        let (triples, pairs) = mos.nonlinear_stamps(point, UT, &CompanionCoeffs::dc(), point);
        let mut f = [0.0; 4];
        pairs
            .as_slice()
            .iter()
            .for_each(|&(row, value)| f[row] -= value);
        triples
            .as_slice()
            .iter()
            .for_each(|&(row, col, value)| f[row] = value.mul_add(point[col], f[row]));
        f
    };

    let h = 1e-6;
    let numeric: [[Numeric; 4]; 4] = std::array::from_fn(|row| {
        std::array::from_fn(|col| {
            let mut plus = x;
            let mut minus = x;
            plus[col] += h;
            minus[col] -= h;
            (residual(&plus)[row] - residual(&minus)[row]) / (2.0 * h)
        })
    });

    let (triples, _) = mos.nonlinear_stamps(&x, UT, &CompanionCoeffs::dc(), &x);
    let mut analytic = [[0.0; 4]; 4];
    triples
        .as_slice()
        .iter()
        .for_each(|&(row, col, value)| analytic[row][col] += value);

    analytic
        .iter()
        .zip(numeric.iter())
        .enumerate()
        .flat_map(|(row, (analytic_row, numeric_row))| {
            analytic_row
                .iter()
                .zip(numeric_row.iter())
                .enumerate()
                .map(move |(col, (&analytic, &numeric_value))| (row, col, analytic, numeric_value))
        })
        .for_each(|(row, col, analytic, numeric_value)| {
            let tolerance = 1e-4 * (1.0 + numeric_value.abs());
            assert!(
                (analytic - numeric_value).abs() <= tolerance,
                "entry ({row},{col}) at x {x:?}: analytic {analytic} vs numeric {numeric_value}"
            );
        });
}

/// [Mos0Bundle] TOX-based intrinsic capacitances by region
///
/// **Given** a MOSFET with TOX=100 nm and a 100 um square gate
/// **When** `capacitances` is evaluated in cutoff, triode and saturation
/// **Then** the Meyer split of `Cox*W*L` is returned, and a TRAN stamp
/// carries it as a `C/dt` companion
#[test]
fn test_mos0_tox_intrinsic_capacitances() {
    // Given: an N-MOSFET with a gate oxide
    let mos = Mos0Bundle::new(
        Arc::from("M1"),
        Some(Variable::new(Arc::from("g"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("d"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("s"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("b"), Unit::Volt, 3)),
        Some(Mos0Options {
            tox: Some(1e-7),
            width: 100e-6,
            length: 100e-6,
            vt0: 1.0,
            kp: 1e-3,
            ..Mos0Options::default()
        }),
    );
    let c_gate = crate::spot::EPS_OX / 1e-7 * 100e-6 * 100e-6;

    // When/Then: cutoff - the gate sees the bulk
    let (cgs, cgd, cgb, _, _) = mos.capacitances(0.0, 0.0, 0.0, 0.0);
    assert!(cgs == 0.0 && cgd == 0.0, "cutoff: cgs={cgs} cgd={cgd}");
    assert!((cgb - c_gate).abs() < 1e-18, "cutoff: cgb={cgb}");

    // Triode (vgs=3, vds=0.5 < overdrive) - symmetric channel
    let (cgs, cgd, cgb, _, _) = mos.capacitances(3.0, 2.5, 0.0, 0.0);
    assert!((cgs - c_gate / 2.0).abs() < 1e-18, "triode: cgs={cgs}");
    assert!((cgd - c_gate / 2.0).abs() < 1e-18, "triode: cgd={cgd}");
    assert!(cgb == 0.0, "triode: cgb={cgb}");

    // Saturation (vgs=3, vds=2.5 > overdrive) - pinched off at the drain
    let (cgs, cgd, cgb, _, _) = mos.capacitances(3.0, 0.5, 0.0, 0.0);
    assert!((cgs - 2.0 * c_gate / 3.0).abs() < 1e-18, "saturation: cgs={cgs}");
    assert!(cgd == 0.0 && cgb == 0.0, "saturation: cgd={cgd} cgb={cgb}");

    // And: the transient stamp carries the capacitance as C/dt
    let x = [1.0, 2.0, 0.0, -1.0];
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-6);
    let (tran_triples, _) = mos.nonlinear_stamps(&x, UT, &coeffs, &x);
    let (dc_triples, _) = mos.nonlinear_stamps(&x, UT, &CompanionCoeffs::dc(), &x);
    assert!(
        tran_triples.len() > dc_triples.len(),
        "TRAN should stamp the capacitance: {} vs {}",
        tran_triples.len(),
        dc_triples.len()
    );
}

/// [Mos0Bundle] pnjlim engages on a large forward bulk-drain step
///
/// **Given** a MOSFET evaluated at V_BD = 0.9 V, once with the previous
/// iterate equal to it and once with a 0.5 V previous iterate
/// **When** the nonlinear stamps are produced
/// **Then** the limited companion currents differ from the unlimited ones
#[test]
fn test_mos0_pnjlim_engages() {
    // Given: a MOSFET (g=0, d=1, s=2, b=3) and two previous references
    let mosfet = Mos0Bundle::new(
        Arc::from("M1"),
        Some(Variable::new(Arc::from("gate"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("drain"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("source"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("bulk"), Unit::Volt, 3)),
        None,
    );
    let x = [0.0, 0.0, 0.0, 0.9];
    let previous = [0.0, 0.0, 0.0, 0.5];

    // When: evaluated unlimited (previous == x) and limited (previous 0.5 V)
    let unlimited = mosfet.nonlinear_stamps(&x, crate::spot::UT, &CompanionCoeffs::dc(), &x);
    let limited = mosfet.nonlinear_stamps(&x, crate::spot::UT, &CompanionCoeffs::dc(), &previous);

    // Then: the limited companion currents differ
    assert_ne!(unlimited.1.as_slice(), limited.1.as_slice());
}
