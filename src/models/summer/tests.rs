/// Tests for SummerBundle
use super::*;

/// [SummerBundle] Create a summer and verify its name mutation coverage
///
/// **Given** a summer with name "SUM1" and no inputs
/// **When** the summer bundle is created
/// **Then** the name is correctly set
///
/// **Mutation coverage**
/// - `src/models/summer.rs` — `SummerBundle::new`
///   (kills literal substitutions; tests constructor return paths)
///
/// **Characterization**
/// - Only the name is asserted; no stamp behavior is checked.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_summer_creation() {
    // Given: a summer with name "SUM1" and no inputs
    let summer = SummerBundle::new("SUM1".into(), vec![], None, None);

    // Then: the name is correctly set
    assert_eq!(summer.name(), "SUM1".into());
}

/// [SummerBundle] Verify num_inputs for a summer with 3 inputs mutation coverage
///
/// **Given** a summer with 3 input variables
/// **When** num_inputs is queried
/// **Then** it returns 3
///
/// **Mutation coverage**
/// - `src/models/summer.rs` — `SummerBundle::new`
///   (kills literal substitutions; tests constructor return paths)
///
/// **Characterization**
/// - Catches a wrong input count; exact 3-input oracle.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_summer_num_inputs() {
    use crate::models::Unit;

    // Given: a summer with 3 input variables
    let inputs = vec![
        Variable::new("in1".into(), Unit::Volt, 0),
        Variable::new("in2".into(), Unit::Volt, 1),
        Variable::new("in3".into(), Unit::Volt, 2),
    ];

    let summer = SummerBundle::new("SUM1".into(), inputs, None, None);

    // When: num_inputs is queried
    // Then: it returns 3
    assert_eq!(summer.num_inputs(), 3);
}

/// [SummerBundle] Create a summer with custom gains mutation coverage
///
/// **Given** a summer with 2 inputs and gains [2.0, 3.0]
/// **When** the summer bundle is created
/// **Then** gains are correctly stored
///
/// **Mutation coverage**
/// - `src/models/summer.rs` — `SummerBundle::new`
///   (kills literal substitutions; tests constructor with custom gains)
///
/// **Characterization**
/// - Catches dropped or reordered custom gains; exact slice equality.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_summer_with_gains() {
    use crate::models::Unit;

    // Given: a summer with 2 inputs and gains [2.0, 3.0]
    let inputs = vec![
        Variable::new("in1".into(), Unit::Volt, 0),
        Variable::new("in2".into(), Unit::Volt, 1),
    ];
    let gains = vec![2.0, 3.0];

    let summer = SummerBundle::new("SUM1".into(), inputs, None, Some(gains.clone()));

    // Then: gains are correctly stored
    assert_eq!(summer.gains(), &gains);
}

/// [SummerBundle] Verify default gains when not specified
///
/// **Given** a summer with 2 inputs and no custom gains
/// **When** gains are queried
/// **Then** all gains default to 1.0
///
/// **Characterization**
/// - Catches missing default gains; asserts every entry is 1.0.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_summer_default_gains() {
    use crate::models::Unit;

    // Given: a summer with 2 inputs and no custom gains
    let inputs = vec![
        Variable::new("in1".into(), Unit::Volt, 0),
        Variable::new("in2".into(), Unit::Volt, 1),
    ];

    let summer = SummerBundle::new("SUM1".into(), inputs, None, None);

    // When: gains are queried
    // Then: all gains default to 1.0
    assert_eq!(summer.gains().len(), 2);
    assert_eq!(summer.gains()[0], 1.0);
    assert_eq!(summer.gains()[1], 1.0);
}

/// [SummerBundle] Verify input and output indices
///
/// **Given** a summer with 3 inputs at indices 0,1,2 and output at index 3
/// **When** input_indices and output_idx are queried
/// **Then** they return the correct indices
///
/// **Characterization**
/// - Catches wrong index collection; exact input vector and output idx.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_summer_input_output_indices() {
    use crate::models::Unit;

    // Given: a summer with 3 inputs at indices 0,1,2 and output at index 3
    let inputs = vec![
        Variable::new("in1".into(), Unit::Volt, 0),
        Variable::new("in2".into(), Unit::Volt, 1),
        Variable::new("in3".into(), Unit::Volt, 2),
    ];
    let output = Variable::new("out".into(), Unit::Volt, 3);

    let summer = SummerBundle::new("SUM1".into(), inputs, Some(output), None);

    // When: input_indices and output_idx are queried
    // Then: they return the correct indices
    assert_eq!(summer.input_indices(), vec![0, 1, 2]);
    assert_eq!(summer.output_idx(), Some(3));
}

/// [SummerBundle] Verify add_input and add_input_unit_gain methods
///
/// **Given** a summer with no inputs
/// **When** inputs are added with custom and unit gains
/// **Then** num_inputs and gains are correctly updated
///
/// **Characterization**
/// - Catches add_input dropping the gain or add_input_unit_gain not
///   defaulting to 1.0; exact counts and gains.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_summer_add_input() {
    use crate::models::Unit;

    // Given: a summer with no inputs
    let output = Variable::new("out".into(), Unit::Volt, 0);
    let mut summer = SummerBundle::new("SUM1".into(), vec![], Some(output), None);

    assert_eq!(summer.num_inputs(), 0);

    // When: inputs are added with custom and unit gains
    let input1 = Variable::new("in1".into(), Unit::Volt, 1);
    summer.add_input(input1, 2.5);

    // Then: num_inputs and gains are correctly updated
    assert_eq!(summer.num_inputs(), 1);
    assert_eq!(summer.gains()[0], 2.5);

    let input2 = Variable::new("in2".into(), Unit::Volt, 2);
    summer.add_input_unit_gain(input2);

    assert_eq!(summer.num_inputs(), 2);
    assert_eq!(summer.gains()[1], 1.0);
}

/// [SerdeSummer] processing creates a summer with all inputs
///
/// **Given** a SerdeSummer with inputs [in1, in2], output out, gains [2, 3]
/// **When** it is processed into an element
/// **Then** the summer has two inputs with those gains and three variables
///
/// **Characterization**
/// - Coverage test for the serde conversion; exact counts and gains.
#[test]
fn test_serde_summer_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    let serde_summer = crate::models::summer::serde::SerdeSummer {
        name: "SUM1".to_string(),
        inputs: vec!["in1".to_string(), "in2".to_string()],
        output: "out".to_string(),
        gains: Some(vec![2.0, 3.0]),
    };
    let mut variables = Vec::new();
    let mut var_map = std::collections::HashMap::new();
    let element = serde_summer.process(&mut variables, &mut var_map);
    match element {
        Element::Summer(summer) => {
            assert_eq!(summer.num_inputs(), 2);
            assert_eq!(summer.gains(), &[2.0, 3.0]);
        }
        other => panic!("expected summer, got {other:?}"),
    }
    assert_eq!(variables.len(), 3);
}

/// [SummerBundle] the input list is returned as stored
///
/// **Given** a summer with two named input variables
/// **When** `inputs` is queried
/// **Then** both variables come back in order
///
/// **Mutation coverage**
/// - `src/models/summer/mod.rs` - `SummerBundle::inputs`
///   (kills the `Vec::leak(Vec::new())` FnValue replacement)
#[test]
fn test_summer_inputs_accessor() {
    use crate::models::Unit;

    let inputs = vec![
        Variable::new("in1".into(), Unit::Volt, 0),
        Variable::new("in2".into(), Unit::Volt, 1),
    ];
    let summer = SummerBundle::new("SUM1".into(), inputs, None, None);
    let stored = summer.inputs();
    assert_eq!(stored.len(), 2);
    assert_eq!(stored[0].name().as_ref(), "in1");
    assert_eq!(stored[1].name().as_ref(), "in2");
}
