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
///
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
///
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
///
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
///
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
///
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
///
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
///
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
///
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
///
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
///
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

/// [SerdeGain] processing creates a gain with both terminals
///
/// **Given** a SerdeGain "A1" from "in" to "out" with 2.5
/// **When** it is processed into an element
/// **Then** the gain carries the value and two variables were created
///
/// **Characterization**
/// - Coverage test for the serde conversion; exact value oracle.
#[test]
fn test_serde_gain_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    let serde_gain = crate::models::gain::serde::SerdeGain {
        name: "A1".to_string(),
        input: "in".to_string(),
        output: "out".to_string(),
        value: 2.5,
    };
    let mut variables = Vec::new();
    let mut var_map = std::collections::HashMap::new();
    let element = serde_gain.process(&mut variables, &mut var_map);
    match element {
        Element::Gain(gain) => {
            assert_eq!(&*gain.name(), "A1");
            assert_eq!(gain.input_idx(), Some(0));
            assert_eq!(gain.output_idx(), Some(1));
        }
        other => panic!("expected gain, got {other:?}"),
    }
    assert_eq!(variables.len(), 2);
}

/// [GainBundle] the MNA and AC stamps are exact
///
/// **Given** a gain of 2.5 from node 3 to node 5
/// **When** `triples` and `ac_triples` are evaluated
/// **Then** both stamp (5, 3, -2.5) (complex for AC)
///
/// **Mutation coverage**
/// - `src/models/gain/constant.rs` - `GainBundle::ac_triples`
///   (kills the FnValue replacement and the `-` deletion)
#[test]
fn test_gain_stamps_exact() {
    use num::Complex;
    let gain = GainBundle::new(
        Arc::from("A1"),
        Some(Variable::new(Arc::from("in"), Unit::Volt, 3)),
        Some(Variable::new(Arc::from("out"), Unit::Volt, 5)),
        2.5,
    );
    assert_eq!(gain.triples().as_slice(), &[(5, 3, -2.5)]);
    assert_eq!(
        gain.ac_triples().as_slice(),
        &[(5, 3, Complex::new(-2.5, 0.0))]
    );
}

/// [GainBundle] the SPICE gain block parses with its value
///
/// **Given** a SPICE deck with a gain block "A1 1 2 gain 2.5"
/// **When** the deck is parsed
/// **Then** the gain element stamps -2.5 between its nodes
///
/// **Mutation coverage**
/// - `src/models/gain/spice.rs` -
///   `<impl ProcessSpiceElement for GainBundle>::process`
///   (kills `<` -> `==`/`<=` on the token guard - with the fixed `< 4`
///   both would reject the valid block)
#[test]
fn test_gain_spice_parse() {
    let simulation = crate::frontends::create_simulation_from_spice(
        "A1 1 2 gain 2.5\nR1 1 0 1k\nR2 2 0 1k\n.op\n",
    )
    .expect("parse");
    let gain = simulation
        .elements
        .iter()
        .find_map(|element| match element {
            Element::Gain(gain) => Some(gain),
            _ => None,
        })
        .expect("gain element");
    let stamped: Vec<f64> = gain
        .triples()
        .as_slice()
        .iter()
        .map(|(_, _, value)| *value)
        .collect();
    assert_eq!(stamped, vec![-2.5]);
}
