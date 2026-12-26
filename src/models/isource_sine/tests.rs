/// Tests for ISourceSinBundle
use super::*;

/// [ISourceSinBundle] Create a sine current source and verify its name mutation coverage
///
/// **Given** a sine current source with amplitude 1A, frequency 1kHz
/// **When** the source bundle is created
/// **Then** the name is correctly set
///
/// **Mutation coverage**
/// - `src/models/isource_sine.rs` — `ISourceSinBundle::new`
///   (kills literal substitutions; tests constructor return paths)
///
/// **Characterization**
/// - Only the name is asserted; parameters are unchecked.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_isource_sin_creation() {
    // Given: a sine current source with amplitude 1A, frequency 1kHz
    let isource = ISourceSinBundle::builder("I1".into())
        .dc_offset(0.0)
        .amplitude(1.0)
        .frequency(1000.0)
        .phase(0.0)
        .build();

    // Then: the name is correctly set
    assert_eq!(isource.name(), "I1".into());
}

/// [ISourceSinBundle] Verify pairs (DC current) for a sine current source mutation coverage
///
/// **Given** a sine current source with dc_offset=5A and two nodes
/// **When** pairs are generated
/// **Then** node0 gets -5A and node1 gets +5A (KCL)
///
/// **Mutation coverage**
/// - `src/models/isource_sine.rs` — `ISourceSinBundle::pairs`
///   (kills literal substitutions; tests pairs generation)
///
/// **Characterization**
/// - Catches wrong DC KCL entries or node order; exact (-5, +5) oracle.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_isource_sin_pairs() {
    use crate::models::Unit;

    // Given: a sine current source with dc_offset=5A and two nodes
    let node0 = Variable::new("1".into(), Unit::Ampere, 0);
    let node1 = Variable::new("2".into(), Unit::Ampere, 1);

    let isource = ISourceSinBundle::builder("I1".into())
        .nodes(Some(node0), Some(node1))
        .dc_offset(5.0)
        .amplitude(1.0)
        .frequency(1000.0)
        .phase(0.0)
        .build();

    // When: pairs are generated
    let pairs = isource.pairs();

    // Then: node0 gets -5A and node1 gets +5A (KCL)
    assert_eq!(pairs.len(), 2);

    let data = pairs.data();
    assert_eq!(data[0], (0, -5.0)); // node0 gets -dc_offset
    assert_eq!(data[1], (1, 5.0)); // node1 gets +dc_offset
}

/// [ISourceSinBundle] Verify AC pairs for small-signal analysis
///
/// **Given** a sine current source with ac_value=3A
/// **When** ac_pairs are generated
/// **Then** node0 gets -3A and node1 gets +3A (complex)
/// [ISourceSinBundle] Verify AC pairs for small-signal analysis mutation coverage
///
/// **Given** a sine current source with ac_value=3A
/// **When** ac_pairs are generated
/// **Then** node0 gets -3A and node1 gets +3A (complex)
///
/// **Mutation coverage**
/// - `src/models/isource_sine.rs` — `ISourceSinBundle::ac_pairs`
///   (kills literal substitutions; tests AC pairs generation)
///
/// **Characterization**
/// - Catches wrong AC KCL entries; exact complex oracle including sign.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_isource_sin_ac_pairs() {
    use crate::models::Unit;

    // Given: a sine current source with ac_value=3A
    let node0 = Variable::new("1".into(), Unit::Ampere, 0);
    let node1 = Variable::new("2".into(), Unit::Ampere, 1);

    let isource = ISourceSinBundle::builder("I1".into())
        .nodes(Some(node0), Some(node1))
        .dc_offset(0.0)
        .amplitude(2.0)
        .frequency(1000.0)
        .phase(0.0)
        .ac_value(Some(3.0))
        .build();

    // When: ac_pairs are generated
    let ac_pairs = isource.ac_pairs();

    // Then: node0 gets -3A and node1 gets +3A (complex)
    assert_eq!(ac_pairs.len(), 2);

    let data = ac_pairs.data();
    assert_eq!(data[0], (0, Complex::new(-3.0, 0.0)));
    assert_eq!(data[1], (1, Complex::new(3.0, 0.0)));
}

/// [ISourceSinBundle] pairs_at_time follows the sine exactly
///
/// **Given** dc_offset=1, amplitude=2, frequency=10, phase=90deg on nodes (0,1)
/// **When** `pairs_at_time(Some(0.1))` is evaluated
/// **Then** the current is 1 + 2*sin(2*pi*10*0.1 + pi/2) ~= 3
///
/// **Mutation coverage**
/// - `src/models/isource_sine/reactive.rs` -
///   `ISourceSinBundle::pairs_at_time`
///   (kills the `*` replacements in the angular frequency and the time
///   argument, and the `-` deletion on the node0 arm)
///
/// **Characterization**
/// - Catches wrong angular frequency or amplitude scaling; independent
///   sine oracle at a phase where substitutions diverge.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_isource_sin_pairs_at_time_exact() {
    let isource = ISourceSinBundle::builder("I1".into())
        .nodes(
            Some(Variable::new("1".into(), Unit::Ampere, 0)),
            Some(Variable::new("2".into(), Unit::Ampere, 1)),
        )
        .dc_offset(1.0)
        .amplitude(2.0)
        .frequency(10.0)
        .phase(90.0)
        .build();
    let expected = 2.0f64.mul_add(
        (2.0 * std::f64::consts::PI * 10.0)
            .mul_add(0.1, std::f64::consts::FRAC_PI_2)
            .sin(),
        1.0,
    );
    let got = isource.pairs_at_time(Some(&0.1));
    assert_eq!(got.as_slice()[0].0, 0);
    assert!(
        (got.as_slice()[0].1 - (-expected)).abs() < 1e-12,
        "{} vs {expected}",
        got.as_slice()[0].1
    );
    assert!((got.as_slice()[1].1 - expected).abs() < 1e-12);
}

/// [ISourceSinBundle] single-node pairs keep the KCL sign
///
/// **Given** a sine source with dc_offset=5 on node 0 only
/// **When** `pairs` and `ac_pairs` (ac_value=3) are generated
/// **Then** node 0 gets -5 A and -3 A respectively
///
/// **Mutation coverage**
/// - `src/models/isource_sine/constant.rs` - `ISourceSinBundle::pairs`,
///   `ISourceSinBundle::ac_pairs`
///   (kills the `-` deletions on the node0 arms)
#[test]
fn test_isource_sin_single_node_signs() {
    let mut source = ISourceSinBundle::builder("I1".into())
        .nodes(Some(Variable::new("1".into(), Unit::Ampere, 0)), None)
        .dc_offset(5.0)
        .amplitude(1.0)
        .frequency(10.0)
        .phase(0.0)
        .build();
    assert_eq!(source.pairs().as_slice(), &[(0, -5.0)]);
    source.ac_value = Some(3.0);
    assert_eq!(
        source.ac_pairs().as_slice()[0],
        (0, num::Complex::new(-3.0, 0.0))
    );
}

/// [ISourceSinBundle] pairs_at_time single-node arm keeps the KCL sign
///
/// **Given** a sine source on node 0 only, dc_offset=1, amplitude=2,
/// frequency=10, phase=90deg at t=0.1
/// **When** `pairs_at_time(Some(0.1))` is evaluated
/// **Then** node 0 gets -(1 + 2*sin(2*pi + pi/2))
///
/// **Mutation coverage**
/// - `src/models/isource_sine/reactive.rs` -
///   `ISourceSinBundle::pairs_at_time`
///   (kills the `-` deletion on the node0 arm)
#[test]
fn test_isource_sin_pairs_at_time_single_node() {
    let single = ISourceSinBundle::builder("I1".into())
        .nodes(Some(Variable::new("1".into(), Unit::Ampere, 0)), None)
        .dc_offset(1.0)
        .amplitude(2.0)
        .frequency(10.0)
        .phase(90.0)
        .build();
    let expected = 2.0f64.mul_add(
        (2.0 * std::f64::consts::PI * 10.0)
            .mul_add(0.1, std::f64::consts::FRAC_PI_2)
            .sin(),
        1.0,
    );
    let got = single.pairs_at_time(Some(&0.1));
    assert_eq!(got.as_slice()[0].0, 0);
    assert!((got.as_slice()[0].1 - (-expected)).abs() < 1e-12);
}

/// [SerdeISourceSin] processing carries every waveform parameter
///
/// **Given** a SerdeISourceSin with distinct waveform values
/// **When** it is processed into an element
/// **Then** every sine parameter is stored on the bundle
///
/// **Characterization**
/// - Coverage test for the serde conversion; exact parameter oracle.
#[test]
fn test_serde_isource_sin_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    let serde_source = crate::models::isource_sine::serde::SerdeISourceSin {
        name: "I1".to_string(),
        node0: "a".to_string(),
        node1: "b".to_string(),
        dc_offset: 1.0,
        amplitude: 2.0,
        frequency: 3.0,
        phase: 4.0,
        ac_value: Some(5.0),
    };
    let mut variables = Vec::new();
    let mut var_map = std::collections::HashMap::new();
    let element = serde_source.process(&mut variables, &mut var_map);
    match element {
        Element::ISourceSin(source) => {
            assert_eq!(source.dc_offset, 1.0);
            assert_eq!(source.amplitude, 2.0);
            assert_eq!(source.frequency, 3.0);
            assert_eq!(source.phase, 4.0);
            assert_eq!(source.ac_value, Some(5.0));
        }
        other => panic!("expected isource sine, got {other:?}"),
    }
    assert_eq!(variables.len(), 2);
}
