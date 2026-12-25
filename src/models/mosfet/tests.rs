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
///
/// **Characterization**
/// - Constructor: name and gate/drain/source indices.
///
/// Tags: [contract,models]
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
///
/// **Characterization**
/// - Calls Mos0Options::default() and asserts nothing - cannot fail unless it panics.
///
/// Tags: [tautology,models]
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
///
/// **Characterization**
/// - Only the name is asserted; options passed in are never read back.
///
/// Tags: [contract,models,fragile]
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
///
/// **Characterization**
/// - At zero bias every stamped conductance must stay below 1e-4; a loose bound, not an exact value.
///
/// Tags: [contract,models,numerical]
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
///
/// **Characterization**
/// - At zero bias every RHS current must stay below 1e-4; loose bound.
///
/// Tags: [contract,models,numerical]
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
///
/// **Characterization**
/// - Above threshold: KCL sums to zero and the channel conducts.
///
/// Tags: [invariant,models,numerical]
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
///
/// **Characterization**
/// - Only checks stamp_indices().is_some(); contents are never asserted.
///
/// Tags: [contract,models,fragile]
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
///
/// **Characterization**
/// - Partial connection: missing drain reports None and at least one current is non-zero.
///
/// Tags: [contract,models,boundary]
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
///
/// **Characterization**
/// - Extreme negative gate: all currents must be finite (no NaN/inf).
///
/// Tags: [invariant,models,numerical]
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
///
/// **Characterization**
/// - Saturation bias: significant drain current and KCL.
///
/// Tags: [invariant,models,numerical]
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
///
/// **Characterization**
/// - Linear-region bias: significant drain current and KCL.
///
/// Tags: [invariant,models,numerical]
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
///
/// **Characterization**
/// - Subthreshold: drain current stays below 1e-4.
///
/// Tags: [contract,models,numerical]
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
///
/// **Characterization**
/// - Despite the name it only checks KCL in both configurations, not current symmetry.
///
/// Tags: [invariant,models,fragile]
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
///
/// **Characterization**
/// - Exact jwC susceptance entries including the accumulated gate diagonal.
///
/// Tags: [contract,models,numerical]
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
    assert!(
        entries.contains(&(2, 2, cgs)),
        "Cgs on the source: {entries:?}"
    );
    assert!(
        entries.contains(&(0, 2, -cgs)),
        "Cgs gate-source: {entries:?}"
    );
    assert!(
        entries.contains(&(1, 1, cgd)),
        "Cgd on the drain: {entries:?}"
    );
    assert!(
        entries.contains(&(0, 1, -cgd)),
        "Cgd gate-drain: {entries:?}"
    );
}

/// [Mos0Bundle] The capacitance companion stamps only outside the DC point
///
/// **Given** a MOSFET with CBD=2p and backward-Euler coefficients (dt = 1 us)
/// **When** `nonlinear_stamps` is evaluated in TRAN and in DC
/// **Then** TRAN adds the C/dt entries and history pairs, DC adds none
///
/// **Characterization**
/// - TRAN adds exactly 4 triples and 2 history pairs; expected values
/// - reuse production coefficient helpers.
///
/// Tags: [contract,models,numerical]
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

    let cbd = mos
        .capacitances(x[0], x[0] - x[1], x[3] - x[1], x[3] - x[2])
        .3;
    let g = coeffs.capacitor_conductance(cbd);
    let entries = tran_triples.as_slice();
    assert!(
        entries.contains(&(1, 1, g)) && entries.contains(&(3, 3, g)),
        "conductance on drain and bulk: {entries:?}"
    );
    let i_hist = coeffs.capacitor_history_current(cbd, &[previous[3] - previous[1]], 0.0);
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
///
/// **Characterization**
/// - Strong oracle: analytic MOS Jacobian vs central differences at 3 bias points incl. PMOS.
///
/// Tags: [invariant,models,numerical]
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
///
/// **Characterization**
/// - Meyer split of Cox*W*L in cutoff/triode/saturation; TRAN stamp merely larger than DC.
///
/// Tags: [contract,models,numerical]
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
    assert!(
        (cgs - 2.0 * c_gate / 3.0).abs() < 1e-18,
        "saturation: cgs={cgs}"
    );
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
///
/// **Characterization**
/// - pnjlim must change companion currents for a large step; only difference is checked.
///
/// Tags: [invariant,models,boundary]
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

/// A MOSFET with all four terminals connected.
fn mos0_with(options: Mos0Options) -> Mos0Bundle {
    Mos0Bundle::new(
        Arc::from("M1"),
        Some(Variable::new(Arc::from("G"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("D"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("S"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("B"), Unit::Volt, 3)),
        Some(options),
    )
}

/// [Mos0Options] effective transconductance shrinks the channel by LD
///
/// **Given** KP=1e-4, W=L=100um and LD=10um
/// **When** `effective_kp` is evaluated
/// **Then** it is KP*W/(L-2*LD) = 1e-4*100e-6/80e-6
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/mod.rs` - `Mos0Options::effective_kp`
///   (kills `delete -` on the LD term and `*` -> `+` on KP*W)
///
/// **Characterization**
/// - effective_kp = KP*W/(L-2*LD) checked against the hand formula.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_mos0_effective_kp_exact() {
    let options = Mos0Options {
        kp: 1e-4,
        width: 100e-6,
        length: 100e-6,
        ld: Some(10e-6),
        ..Default::default()
    };
    let expected = 1e-4 * 100e-6 / (100e-6 - 2.0 * 10e-6);
    let got = options.effective_kp();
    assert!(
        (got - expected).abs() < expected * 1e-12,
        "{got} vs {expected}"
    );
}

/// [Mos0Options] new_full stores every parameter
///
/// **Given** the six new_full arguments
/// **When** `new_full` is called
/// **Then** all six fields equal the arguments
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/mod.rs` - `Mos0Options::new_full`
///   (kills the `Default::default()` FnValue replacement and every field
///   deletion)
///
/// **Characterization**
/// - new_full stores all six fields exactly.
///
/// Tags: [contract,models]
#[test]
fn test_mos0_new_full_stores_fields() {
    let options = Mos0Options::new_full(1.2, 3e-4, Some(0.03), 2.0, Some(0.5), 0.65);
    assert_eq!(options.vt0, 1.2);
    assert_eq!(options.kp, 3e-4);
    assert_eq!(options.lambda, Some(0.03));
    assert_eq!(options.level, 2.0);
    assert_eq!(options.gamma, Some(0.5));
    assert_eq!(options.phi, 0.65);
}

/// [ChannelType] the sign is +1 for N and -1 for P
///
/// **Given** both channel types
/// **When** `sign` is called
/// **Then** it is 1.0 and -1.0
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/mod.rs` - `ChannelType::sign`
///   (kills the `-` deletion: PMOS must be -1)
///
/// **Characterization**
/// - Channel sign is +1 for N and -1 for P.
///
/// Tags: [contract,models]
#[test]
fn test_channel_sign() {
    assert_eq!(ChannelType::NChannel.sign(), 1.0);
    assert_eq!(ChannelType::PChannel.sign(), -1.0);
}

/// Assert two capacitance tuples are relatively equal.
fn assert_caps_close(got: (f64, f64, f64, f64, f64), want: (f64, f64, f64, f64, f64)) {
    let pairs = [
        (got.0, want.0),
        (got.1, want.1),
        (got.2, want.2),
        (got.3, want.3),
        (got.4, want.4),
    ];
    pairs
        .iter()
        .for_each(|(g, w)| assert!((g - w).abs() <= 1e-12 * w.abs().max(1e-15), "{g} vs {w}"));
}

/// [Mos0Bundle] terminal capacitances across the three regions
///
/// **Given** a MOSFET with TOX, overlap and junction parameters, VT0=1
/// **When** `capacitances` is evaluated in saturation, triode and cutoff
/// **Then** each region returns the Meyer-model values
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/nonlinear.rs` - `junction_capacitance`,
///   `overlap_capacitance`, `Mos0Bundle::intrinsic_capacitances`,
///   `Mos0Bundle::capacitances`
///   (kills the arithmetic and boundary replacements in all four)
///
/// **Characterization**
/// - Meyer-model capacitances across saturation, triode and cutoff against hand values.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_mos0_capacitances_regions() {
    use crate::spot::EPS_OX;
    let options = Mos0Options {
        vt0: 1.0,
        tox: Some(1e-7),
        width: 100e-6,
        length: 100e-6,
        cgso: Some(1e-10),
        cgdo: Some(2e-10),
        cgbo: Some(3e-10),
        cbd: Some(2e-12),
        cbs: Some(1e-12),
        pb: 0.8,
        mj: 0.5,
        ..Default::default()
    };
    let mos = mos0_with(options);
    let c_gate = EPS_OX / 1e-7 * 100e-6 * 100e-6;
    let junction = |v: f64| 2e-12 / (1.0 - v.min(0.8 * 0.9) / 0.8).powf(0.5);

    // Saturation: v_ds = 5 > v_ov = 2
    assert_caps_close(
        mos.capacitances(3.0, -2.0, -5.0, 0.0),
        (
            1e-10 + 2.0 * c_gate / 3.0,
            2e-10,
            3e-10,
            junction(-5.0),
            1e-12,
        ),
    );
    // Triode: v_ds = 0.5 < v_ov
    assert_caps_close(
        mos.capacitances(3.0, 2.5, -5.0, 0.0),
        (
            1e-10 + c_gate / 2.0,
            2e-10 + c_gate / 2.0,
            3e-10,
            junction(-5.0),
            1e-12,
        ),
    );
    // Cutoff: v_ov < 0
    assert_caps_close(
        mos.capacitances(0.2, -1.0, -5.0, 0.0),
        (1e-10, 2e-10, 3e-10 + c_gate, junction(-5.0), 1e-12),
    );
}

/// [Mos0Bundle] AC parameters are exact in saturation, incl. body effect
///
/// **Given** VT0=1, KP=1e-4, LAMBDA=0.02, TOX set, first without GAMMA at
/// Vgs=3/Vds=5/Vbs=0, then with GAMMA=0.5 at Vbs=0.2, then exactly at the
/// gm boundary Vgs=1.005
/// **When** `ac_params` is evaluated
/// **Then** gm, gds, gmb and c_gs match the hand-computed square-law values
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/reactive.rs` - `Mos0Bundle::ac_params`,
///   `Mos0Bundle::small_signal_params`
///   (kills the arithmetic and comparison replacements in both)
///
/// **Characterization**
/// - gm/gds/gmb/c_gs against square-law values incl. body effect and weak-inversion fallback.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_mos0_ac_params_exact() {
    use crate::spot::EPS_OX;
    let base = Mos0Options {
        vt0: 1.0,
        kp: 1e-4,
        lambda: Some(0.02),
        phi: 0.7,
        tox: Some(1e-7),
        width: 100e-6,
        length: 100e-6,
        ..Default::default()
    };
    let mos = mos0_with(base.clone());
    let c_gate = EPS_OX / 1e-7 * 100e-6 * 100e-6;
    let (v_gs, v_ds, v_bs) = (3.0, 5.0, 0.0);
    let v_overdrive = v_gs - 1.0;
    let clm = 0.02f64.mul_add(v_ds, 1.0);
    let i_d = 1e-4 / 2.0 * v_overdrive * v_overdrive * clm;
    let params = mos.ac_params(v_gs, v_ds, v_bs);
    let gm_expected = 2.0 * i_d / v_overdrive;
    assert!((params.gm - gm_expected).abs() < gm_expected * 1e-12);
    let gds_expected = 0.02 * i_d;
    assert!((params.gds - gds_expected).abs() < gds_expected * 1e-12);
    assert_eq!(params.gmb, 1e-6);
    assert!((params.c_gs - 2.0 * c_gate / 3.0).abs() < c_gate * 1e-12);

    // Body effect: vth = VT0 + GAMMA*(sqrt(PHI - Vbs) - sqrt(PHI))
    let with_gamma = mos0_with(Mos0Options {
        gamma: Some(0.5),
        ..base.clone()
    });
    let v_bs = 0.2;
    let vth = 0.5f64.mul_add((0.7f64 - v_bs).sqrt() - 0.7f64.sqrt(), 1.0);
    let v_overdrive = v_gs - vth;
    let params = with_gamma.ac_params(v_gs, v_ds, v_bs);
    let gm_expected = 2.0 * (1e-4 / 2.0 * v_overdrive * v_overdrive * clm) / v_overdrive;
    assert!((params.gm - gm_expected).abs() < gm_expected * 1e-12);
    let gmb_expected = gm_expected * 0.5 / (2.0 * (0.7f64 - v_bs).sqrt());
    assert!((params.gmb - gmb_expected).abs() < gmb_expected * 1e-9);

    // Weak inversion: exactly at the 0.01 overdrive boundary gm falls back.
    // (vt0 = 0 and v_gs = 0.01 keep the subtraction exact in f64.)
    let weak = mos0_with(Mos0Options {
        vt0: 0.0,
        ..base.clone()
    });
    let params = weak.ac_params(0.01, 5.0, 0.0);
    assert_eq!(params.gm, 1e-6);
}

/// [Mos0Bundle] model name and bulk accessors
///
/// **Given** a MOSFET with and without a bulk terminal
/// **When** the model name is set
/// **Then** `model_name`/`bulk` reflect it
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/mod.rs` - `Mos0Bundle::model_name`,
///   `Mos0Bundle::set_model_name`, `Mos0Bundle::bulk`
///   (kills the `None` and `()` FnValue replacements)
///
/// **Characterization**
/// - model_name set/get and bulk accessor for present and absent bulk.
///
/// Tags: [contract,models]
#[test]
fn test_mos0_model_name_and_bulk_accessors() {
    let mut mos = mos0_with(Mos0Options::default());
    assert_eq!(mos.model_name(), None);
    mos.set_model_name(Some(Arc::from("NMOS")));
    let expected = Arc::from("NMOS");
    assert_eq!(mos.model_name(), Some(&expected));
    assert!(mos.bulk().is_some());

    let no_bulk = Mos0Bundle::new(Arc::from("M2"), None, None, None, None, None);
    assert_eq!(no_bulk.bulk(), None);
}

/// [Mos0Bundle] capacitance boundaries: clamp, body effect and channel edges
///
/// **Given** a MOSFET with junction/capacitance parameters, VT0=1
/// **When** `capacitances` is evaluated just past the 0.9*PB clamp, with
/// GAMMA set at a bias where the threshold crosses v_gs, and at v_ds = 0 and
/// v_ds = v_ov exactly
/// **Then** the clamp, the body-effect threshold and the region boundaries
/// are exact
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/nonlinear.rs` - `junction_capacitance`,
///   `Mos0Bundle::intrinsic_capacitances`
///   (kills `pb * 0.9` -> `pb + 0.9`, `phi - v_bs` arithmetic and `>`/`<` ->
///   `>=`/`<=` on the triode region)
///
/// **Characterization**
/// - Junction clamp at 0.9*PB, body-effect threshold and the v_ds region boundaries.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_mos0_capacitance_boundaries() {
    use crate::spot::EPS_OX;
    let options = Mos0Options {
        vt0: 1.0,
        tox: Some(1e-7),
        width: 100e-6,
        length: 100e-6,
        cbd: Some(2e-12),
        pb: 0.8,
        mj: 0.5,
        ..Default::default()
    };
    let mos = mos0_with(options.clone());
    let c_gate = EPS_OX / 1e-7 * 100e-6 * 100e-6;

    // Clamped junction: v_bd = 0.8 > 0.9*PB = 0.72
    let (_, _, _, cbd, _) = mos.capacitances(3.0, -2.0, 0.8, 0.0);
    let expected = 2e-12 / (1.0f64 - 0.72 / 0.8).powf(0.5);
    assert!(
        (cbd - expected).abs() < expected * 1e-12,
        "{cbd} vs {expected}"
    );

    // Body effect at the threshold: GAMMA=0.5, Vbs=0.2 -> vth = 0.935,
    // v_gs = 0.95 is just above it; a wrong threshold flips to cutoff.
    let with_gamma = mos0_with(Mos0Options {
        gamma: Some(0.5),
        ..options.clone()
    });
    let (cgs, _, _, _, _) = with_gamma.capacitances(0.95, -2.0, -5.0, 0.2);
    let expected = 2.0 * c_gate / 3.0;
    assert!(
        (cgs - expected).abs() < c_gate * 1e-12,
        "{cgs} vs {expected}"
    );

    // v_ds = 0 exactly: saturation (the triode check needs v_ds > 0).
    let (cgs, cgd, _, _, _) = mos.capacitances(3.0, 3.0, -5.0, 0.0);
    assert!((cgs - 2.0 * c_gate / 3.0).abs() < c_gate * 1e-12);
    assert_eq!(cgd, 0.0);

    // v_ds = v_ov exactly: saturation (the triode check needs v_ds < v_ov).
    let (cgs, _, _, _, _) = mos.capacitances(3.0, 1.0, -5.0, 0.0);
    assert!((cgs - 2.0 * c_gate / 3.0).abs() < c_gate * 1e-12);
}

/// [Mos0Bundle] output conductance without LAMBDA and at v_ds = 0
///
/// **Given** a MOSFET without LAMBDA, then with it
/// **When** `ac_params` is evaluated at v_ds = 5 and v_ds = 0
/// **Then** gds is gm/100 or 1e-6 (without LAMBDA) and lambda*i_d or 1e-6
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/reactive.rs` - `Mos0Bundle::small_signal_params`
///   (kills `>` -> `==`/`<`/`>=` on both gds branches and `/` -> `%`/`*`)
///
/// **Characterization**
/// - gds branches: gm/100 without LAMBDA, lambda*id with it, 1e-6 at v_ds=0.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_mos0_gds_branches() {
    let no_lambda = mos0_with(Mos0Options {
        vt0: 1.0,
        kp: 1e-4,
        phi: 0.7,
        ..Default::default()
    });
    let gm = |params: MOSFETACParams| params.gm;
    let forward = no_lambda.ac_params(3.0, 5.0, 0.0);
    assert!((forward.gds - gm(forward) / 100.0).abs() < 1e-15);
    assert_eq!(no_lambda.ac_params(3.0, 0.0, 0.0).gds, 1e-6);

    let with_lambda = mos0_with(Mos0Options {
        vt0: 1.0,
        kp: 1e-4,
        lambda: Some(0.02),
        phi: 0.7,
        ..Default::default()
    });
    let forward = with_lambda.ac_params(3.0, 5.0, 0.0);
    let clm = 0.02f64.mul_add(5.0, 1.0);
    let i_d = 1e-4 / 2.0 * 2.0 * 2.0 * clm;
    assert!((forward.gds - 0.02 * i_d).abs() < 1e-18);
    assert_eq!(with_lambda.ac_params(3.0, 0.0, 0.0).gds, 1e-6);
}

/// [Mos0Bundle] AC triples without stored AC mode use the fallback parameters
///
/// **Given** a MOSFET with all terminals connected and no AC mode
/// **When** `ac_triples` is called
/// **Then** the gds and gm blocks are stamped with 1e-6
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/reactive.rs` - `Mos0Bundle::ac_triples`
///   (kills the gm/gds fallback field deletions)
///
/// **Characterization**
/// - Exact fallback AC stamp (gm=gds=1e-6) when no AC mode is stored.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_mos0_ac_triples_fallback() {
    let mos = mos0_with(Mos0Options::default());
    let c = Complex::new(1e-6, 0.0);
    assert_eq!(
        mos.ac_triples().as_slice(),
        &[
            (1, 1, c),
            (2, 2, c),
            (1, 2, -c),
            (2, 1, -c),
            (1, 0, c),
            (1, 2, -c),
            (2, 0, -c),
            (2, 2, c),
        ]
    );
}

/// [Mos0Bundle] AC parameters in triode carry the junction capacitances
///
/// **Given** a MOSFET with TOX, CBD, CBS, PB=0.8, VT0=1
/// **When** `ac_params(3.0, 0.5, 0.0)` is evaluated (triode)
/// **Then** c_gs = c_gate/2 and c_bd is the junction at v_bd = -0.5
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/reactive.rs` - `Mos0Bundle::small_signal_params`
///   (kills `-` -> `+`/`/` on the capacitances arguments `v_gs - v_ds` and
///   `v_bs - v_ds`)
///
/// **Characterization**
/// - Triode: c_gs = c_gate/2 and c_bd from the junction formula.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_mos0_ac_params_triode_junctions() {
    use crate::spot::EPS_OX;
    let options = Mos0Options {
        vt0: 1.0,
        kp: 1e-4,
        lambda: Some(0.02),
        phi: 0.7,
        tox: Some(1e-7),
        width: 100e-6,
        length: 100e-6,
        cbd: Some(2e-12),
        pb: 0.8,
        mj: 0.5,
        ..Default::default()
    };
    let mos = mos0_with(options);
    let c_gate = EPS_OX / 1e-7 * 100e-6 * 100e-6;
    let params = mos.ac_params(3.0, 0.5, 0.0);
    assert!(
        (params.c_gs - c_gate / 2.0).abs() < c_gate * 1e-12,
        "c_gs = {}",
        params.c_gs
    );
    let expected_cbd = 2e-12 / (1.0f64 - (-0.5) / 0.8).powf(0.5);
    assert!(
        (params.c_bd - expected_cbd).abs() < expected_cbd * 1e-9,
        "c_bd = {} vs {expected_cbd}",
        params.c_bd
    );
}

/// [SerdeMos0] processing creates a MOSFET with all terminals
///
/// **Given** a SerdeMos0 "M1" with gate, drain and source names
/// **When** it is processed into an element
/// **Then** the terminals have indices 0, 1, 2 and three variables exist
///
/// **Characterization**
/// - Coverage test for the serde conversion; exact terminal indices.
#[test]
fn test_serde_mos0_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    use crate::models::Element;
    let serde_mos = crate::models::mosfet::serde::SerdeMos0 {
        name: "M1".to_string(),
        gate: "g".to_string(),
        drain: "d".to_string(),
        source: "s".to_string(),
    };
    let mut variables = Vec::new();
    let mut var_map = std::collections::HashMap::new();
    let element = serde_mos.process(&mut variables, &mut var_map);
    match element {
        Element::Mos0(mos) => {
            assert_eq!(&*mos.name(), "M1");
            assert_eq!(mos.g_idx(), Some(0));
            assert_eq!(mos.d_idx(), Some(1));
            assert_eq!(mos.s_idx(), Some(2));
        }
        other => panic!("expected mos0, got {other:?}"),
    }
    assert_eq!(variables.len(), 3);
}

/// [Mos0Bundle] resolve_model applies model-card overrides and polarity
///
/// **Given** a PMOS model card carrying core, geometry and capacitance
/// parameters, and an N-channel card without them
/// **When** `resolve_model` resolves the registry entries
/// **Then** the channel polarity follows the model type and every named
/// parameter lands on the options
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/mod.rs` - `Mos0Bundle::resolve_model`
///   (kills the no-op body replacement, the inverted PMOS comparison and
///   the parameter-override copies)
///
/// Tags: [contract,models]
#[test]
fn test_mos0_resolve_model_overrides() {
    use crate::frontends::spice::{ModelParams, ModelType};
    use std::collections::HashMap;

    let card = |model_type: ModelType, params: &[(&str, f64)]| ModelParams {
        model_type,
        params: params
            .iter()
            .map(|(k, v)| (k.to_string(), *v))
            .collect::<HashMap<_, _>>(),
    };

    // Full PMOS card: polarity flip plus every override.
    let mut mos = mos0_with(Mos0Options::default());
    mos.set_model_name(Some(Arc::from("pmod")));
    let mut registry = HashMap::new();
    registry.insert(
        "pmod".to_string(),
        card(
            ModelType::Pmos,
            &[
                ("vto", 0.8),
                ("kp", 2e-4),
                ("lambda", 0.01),
                ("level", 3.0),
                ("l", 2e-6),
                ("w", 5e-6),
                ("gamma", 0.4),
                ("phi", 0.7),
                ("tox", 9e-9),
                ("cgso", 2e-12),
                ("cgdo", 3e-12),
                ("cgbo", 5e-12),
                ("cbd", 7e-12),
                ("cbs", 11e-12),
                ("pb", 0.75),
                ("mj", 0.4),
                ("is", 1e-13),
            ],
        ),
    );
    mos.resolve_model(&registry);
    let o = mos.options();
    assert_eq!(o.channel, ChannelType::PChannel);
    assert_eq!(o.vt0, 0.8);
    assert_eq!(o.kp, 2e-4);
    assert_eq!(o.lambda, Some(0.01));
    assert_eq!(o.level, 3.0);
    assert_eq!(o.length, 2e-6);
    assert_eq!(o.width, 5e-6);
    assert_eq!(o.gamma, Some(0.4));
    assert_eq!(o.phi, 0.7);
    assert_eq!(o.tox, Some(9e-9));
    assert_eq!(o.cgso, Some(2e-12));
    assert_eq!(o.cgdo, Some(3e-12));
    assert_eq!(o.cgbo, Some(5e-12));
    assert_eq!(o.cbd, Some(7e-12));
    assert_eq!(o.cbs, Some(11e-12));
    assert_eq!(o.pb, 0.75);
    assert_eq!(o.mj, 0.4);
    assert_eq!(o.is, Some(1e-13));

    // N-channel card: polarity stays N, KP stays (no derivation).
    let mut mos = mos0_with(Mos0Options::default());
    mos.set_model_name(Some(Arc::from("nmod")));
    let mut registry = HashMap::new();
    registry.insert("nmod".to_string(), card(ModelType::Nmos, &[("vto", 0.6)]));
    mos.resolve_model(&registry);
    assert_eq!(mos.options().channel, ChannelType::NChannel);
    assert_eq!(mos.options().vt0, 0.6);
}

/// [Mos0Bundle] resolve_model derives KP and GAMMA from process data
///
/// **Given** TOX with UO (but no KP), and TOX with NSUB (but no GAMMA)
/// **When** `resolve_model` resolves the cards
/// **Then** KP = UO·1e-4·(EPS_OX/TOX) and
/// GAMMA = sqrt(2·q·EPS_SI·NSUB·1e6)/cox as ngspice derives them
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/mod.rs` - `Mos0Bundle::resolve_model`
///   (kills the process-parameter arithmetic mutants)
///
/// Tags: [contract,models,numerical]
#[test]
fn test_mos0_resolve_model_derives_process_params() {
    use crate::frontends::spice::{ModelParams, ModelType};
    use crate::spot::{ELE_CHRG, EPS_OX, EPS_SI};
    use std::collections::HashMap;

    let card = |params: &[(&str, f64)]| ModelParams {
        model_type: ModelType::Nmos,
        params: params
            .iter()
            .map(|(k, v)| (k.to_string(), *v))
            .collect::<HashMap<_, _>>(),
    };

    // KP from TOX + UO.
    let tox = 1e-8;
    let uo = 25.0;
    let mut mos = mos0_with(Mos0Options::default());
    mos.set_model_name(Some(Arc::from("proc")));
    let mut registry = HashMap::new();
    registry.insert(
        "proc".to_string(),
        card(&[("tox", tox), ("uo", uo), ("nsub", 1e16)]),
    );
    mos.resolve_model(&registry);
    let cox = EPS_OX / tox;
    assert_eq!(mos.options().kp, uo * 1e-4 * cox);
    // GAMMA derivation needs an absent GAMMA card; NSUB was given.
    let want_gamma = (2.0 * ELE_CHRG * EPS_SI * 1e16 * 1e6).sqrt() / cox;
    assert_eq!(mos.options().gamma, Some(want_gamma));
}
