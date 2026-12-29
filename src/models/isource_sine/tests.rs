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

/// [ISourceSinBundle] single-node ac_pairs keep the KCL sign
///
/// **Given** a sine source with ac_value=3 on node 0 only
/// **When** `ac_pairs` is generated
/// **Then** node 0 gets -3 A
///
/// **Mutation coverage**
/// - `src/models/isource_sine/constant.rs` - `ISourceSinBundle::ac_pairs`
///   (kills the `-` deletion on the node0 arm)
#[test]
fn test_isource_sin_single_node_signs() {
    let mut source = ISourceSinBundle::builder("I1".into())
        .nodes(Some(Variable::new("1".into(), Unit::Ampere, 0)), None)
        .dc_offset(5.0)
        .amplitude(1.0)
        .frequency(10.0)
        .phase(0.0)
        .build();
    source.ac_value = Some(3.0);
    assert_eq!(
        source.ac_pairs().as_slice()[0],
        (0, num::Complex::new(-3.0, 0.0))
    );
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
