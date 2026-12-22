use super::*;
use std::sync::Arc;

/// [GainBundle] Create a gain bundle and verify its properties mutation coverage
///
/// **Given** a gain bundle with name "GainBundle1", input/output nodes, and gain 2.0
/// **When** the gain bundle is created
/// **Then** name, triples count, pairs count, and gain value are correct
///
/// **Mutation coverage**
/// - `src/models/gain.rs` — `GainBundle::new`
///   (kills literal substitutions; tests constructor return paths)
///
/// **Characterization**
/// - Constructor fields: name, one triple, no pairs, gain value.
/// Tags: [contract,models]
#[test]
fn test_new_gain_bundle() {
    // Given: a gain bundle with name "GainBundle1", input/output nodes, and gain 2.0
    let gain_bundle = GainBundle::new(
        Arc::from("GainBundle1"),
        Some(Variable::new(Arc::from("Input"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("Output"), Unit::Volt, 1)),
        2.0,
    );

    // Then: name, triples count, pairs count, and gain value are correct
    assert_eq!(*gain_bundle.name(), *"GainBundle1");
    assert_eq!(gain_bundle.triples().len(), 1);
    assert_eq!(gain_bundle.pairs(&[]).len(), 0);
    assert_eq!(gain_bundle.value, 2.0);
}

/// [GainBundle] Verify the name property of a gain bundle mutation coverage
///
/// **Given** a gain bundle with name "GainBundle2" and gain 3.0
/// **When** the gain bundle is created
/// **Then** the name is correctly set to "GainBundle2"
///
/// **Mutation coverage**
/// - `src/models/gain.rs` — `GainBundle::new`
///   (kills literal substitutions; tests constructor return paths)
///
/// **Characterization**
/// - Only the name is asserted - a strict subset of test_new_gain_bundle.
/// Tags: [contract,models,fragile]
#[test]
fn test_name() {
    // Given: a gain bundle with name "GainBundle2" and gain 3.0
    let gain_bundle = GainBundle::new(
        Arc::from("GainBundle2"),
        Some(Variable::new(Arc::from("Input"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("Output"), Unit::Volt, 1)),
        3.0,
    );

    // Then: the name is correctly set to "GainBundle2"
    assert_eq!(*gain_bundle.name(), *"GainBundle2");
}

/// [GainBundle] Verify triples structure for a gain bundle mutation coverage
///
/// **Given** a gain bundle with gain 4.0 and input/output connected
/// **When** the triples matrix is generated
/// **Then** it contains 1 entry: output = -gain * input
///
/// **Mutation coverage**
/// - `src/models/gain.rs` — `GainBundle::triples`
///   (kills literal substitutions; tests triples generation)
///
/// **Characterization**
/// - Exact triple (output row, input col, -gain); catches a wrong sign or index.
/// Tags: [contract,models,numerical]
#[test]
fn test_triples() {
    // Given: a gain bundle with gain 4.0 and input/output connected
    let gain_bundle = GainBundle::new(
        Arc::from("GainBundle3"),
        Some(Variable::new(Arc::from("Input"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("Output"), Unit::Volt, 1)),
        4.0,
    );

    // When: the triples matrix is generated
    let triples = gain_bundle.triples();

    // Then: it contains 1 entry: output = -gain * input
    assert_eq!(triples.len(), 1);

    let (row, col, value) = triples.data()[0];
    assert_eq!(row, 1);
    assert_eq!(col, 0);
    assert_eq!(value, -4.0);
}

/// [GainBundle] Verify triples when input is missing
///
/// **Given** a gain bundle with no input connected
/// **When** the triples matrix is generated
/// **Then** it contains 0 entries (no gain without input)
///
/// **Characterization**
/// - No input means no stamp entries; boundary case.
/// Tags: [contract,models,boundary]
#[test]
fn test_triples_missing_input() {
    // Given: a gain bundle with no input connected
    let gain_bundle = GainBundle::new(
        Arc::from("GainBundle4"),
        None,
        Some(Variable::new(Arc::from("Output"), Unit::Volt, 1)),
        5.0,
    );

    // When: the triples matrix is generated
    let triples = gain_bundle.triples();

    // Then: it contains 0 entries (no gain without input)
    assert_eq!(triples.len(), 0);
}

/// [GainBundle] Verify triples when output is missing
///
/// **Given** a gain bundle with no output connected
/// **When** the triples matrix is generated
/// **Then** it contains 0 entries (no gain without output)
///
/// **Characterization**
/// - No output means no stamp entries; boundary case.
/// Tags: [contract,models,boundary]
#[test]
fn test_triples_missing_output() {
    // Given: a gain bundle with no output connected
    let gain_bundle = GainBundle::new(
        Arc::from("GainBundle5"),
        Some(Variable::new(Arc::from("Input"), Unit::Volt, 0)),
        None,
        6.0,
    );

    // When: the triples matrix is generated
    let triples = gain_bundle.triples();

    // Then: it contains 0 entries (no gain without output)
    assert_eq!(triples.len(), 0);
}

/// [GainBundle] Verify pairs for a gain bundle
///
/// **Given** a gain bundle with input voltage [0.7, 0.0]
/// **When** the pairs (RHS contributions) are generated
/// **Then** it contains 0 entries (gain has no constant term)
///
/// **Characterization**
/// - A gain element contributes no RHS pairs.
/// Tags: [contract,models]
#[test]
fn test_pairs() {
    // Given: a gain bundle with input voltage [0.7, 0.0]
    let gain_bundle = GainBundle::new(
        Arc::from("GainBundle6"),
        Some(Variable::new(Arc::from("Input"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("Output"), Unit::Volt, 1)),
        7.0,
    );

    // When: the pairs (RHS contributions) are generated
    let pairs = gain_bundle.pairs(&[0.7, 0.0]);

    // Then: it contains 0 entries (gain has no constant term)
    assert_eq!(pairs.len(), 0);
}

/// [GainBundle] Verify input index for a gain bundle
///
/// **Given** a gain bundle with input at index 0
/// **When** input_idx is queried
/// **Then** it returns Some(0)
///
/// **Characterization**
/// - input_idx maps to the input node's index.
/// Tags: [contract,models]
#[test]
fn test_input_idx() {
    // Given: a gain bundle with input at index 0
    let gain_bundle = GainBundle::new(
        Arc::from("GainBundle7"),
        Some(Variable::new(Arc::from("Input"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("Output"), Unit::Volt, 1)),
        8.0,
    );

    // When: input_idx is queried
    // Then: it returns Some(0)
    assert_eq!(gain_bundle.input_idx(), Some(0));
}

/// [GainBundle] Verify output index for a gain bundle
///
/// **Given** a gain bundle with output at index 1
/// **When** output_idx is queried
/// **Then** it returns Some(1)
///
/// **Characterization**
/// - output_idx maps to the output node's index.
/// Tags: [contract,models]
#[test]
fn test_output_idx() {
    // Given: a gain bundle with output at index 1
    let gain_bundle = GainBundle::new(
        Arc::from("GainBundle8"),
        Some(Variable::new(Arc::from("Input"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("Output"), Unit::Volt, 1)),
        9.0,
    );

    // When: output_idx is queried
    // Then: it returns Some(1)
    assert_eq!(gain_bundle.output_idx(), Some(1));
}

/// [GainBundle] Verify input index when input is missing
///
/// **Given** a gain bundle with no input connected
/// **When** input_idx is queried
/// **Then** it returns None
///
/// **Characterization**
/// - Missing input yields None rather than a bogus index.
/// Tags: [contract,models,boundary]
#[test]
fn test_missing_input_idx() {
    // Given: a gain bundle with no input connected
    let gain_bundle = GainBundle::new(
        Arc::from("GainBundle9"),
        None,
        Some(Variable::new(Arc::from("Output"), Unit::Volt, 1)),
        10.0,
    );

    // When: input_idx is queried
    // Then: it returns None
    assert_eq!(gain_bundle.input_idx(), None);
}

/// [GainBundle] Verify output index when output is missing
///
/// **Given** a gain bundle with no output connected
/// **When** output_idx is queried
/// **Then** it returns None
///
/// **Characterization**
/// - Missing output yields None rather than a bogus index.
/// Tags: [contract,models,boundary]
#[test]
fn test_missing_output_idx() {
    // Given: a gain bundle with no output connected
    let gain_bundle = GainBundle::new(
        Arc::from("GainBundle10"),
        Some(Variable::new(Arc::from("Input"), Unit::Volt, 0)),
        None,
        11.0,
    );

    // When: output_idx is queried
    // Then: it returns None
    assert_eq!(gain_bundle.output_idx(), None);
}
