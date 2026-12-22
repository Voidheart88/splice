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
