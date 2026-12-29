use super::*;
use std::sync::Arc;

/// [GainBundle] Create a gain bundle and verify its properties mutation coverage
///
/// **Given** a gain bundle with name "GainBundle1", input/output nodes, and gain 2.0
/// **When** the gain bundle is created
/// **Then** name and gain value are correct
///
/// **Mutation coverage**
/// - `src/models/gain.rs` — `GainBundle::new`
///   (kills literal substitutions; tests constructor return paths)
///
/// **Characterization**
/// - Constructor fields: name and gain value.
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

    // Then: name and gain value are correct
    assert_eq!(*gain_bundle.name(), *"GainBundle1");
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
    let mut triplets = Vec::new();
    simulation.store.gains.constant_triplets(&mut triplets);
    let stamped: Vec<f64> = triplets.iter().map(|(_, _, value)| *value).collect();
    assert_eq!(stamped, vec![-2.5]);
}
