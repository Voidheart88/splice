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

/// [SummerBundle] Verify stamp_indices for a summer
///
/// **Given** a summer with 2 inputs and 1 output
/// **When** stamp_indices is generated
/// **Then** it returns Some with 3 entries (output->output + 2 inputs)
///
/// **Characterization**
/// - Count-only oracle for the stamp pattern; entry contents unchecked.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_summer_stamp_indices() {
    use crate::models::Unit;

    // Given: a summer with 2 inputs and 1 output
    let inputs = vec![
        Variable::new("in1".into(), Unit::Volt, 0),
        Variable::new("in2".into(), Unit::Volt, 1),
    ];
    let output = Variable::new("out".into(), Unit::Volt, 2);

    let summer = SummerBundle::new("SUM1".into(), inputs, Some(output), None);

    // When: stamp_indices is generated
    let stamp_indices = summer.stamp_indices();

    // Then: it returns Some with 3 entries (output->output + 2 inputs)
    assert!(stamp_indices.is_some());
    let idx = stamp_indices.expect("stamp indices");
    assert_eq!(idx.len(), 3); // output->output + 2 inputs
}

/// [SummerBundle] Verify triples for a summer with no inputs
///
/// **Given** a summer with no inputs
/// **When** triples are generated
/// **Then** empty triples are returned (nothing to sum)
///
/// **Characterization**
/// - Catches a contribution from a summer without inputs.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_summer_triples_empty() {
    // Given: a summer with no inputs
    let summer = SummerBundle::new("SUM1".into(), vec![], None, None);

    // When: triples are generated
    let triples = summer.triples();

    // Then: empty triples are returned (nothing to sum)
    assert_eq!(triples.len(), 0);
}

/// [SummerBundle] Verify triples when output is not connected
///
/// **Given** a summer with inputs but no output connected
/// **When** triples are generated
/// **Then** empty triples are returned (no output equation)
///
/// **Characterization**
/// - Catches a contribution without an output equation.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_summer_triples_no_output() {
    use crate::models::Unit;

    // Given: a summer with inputs but no output connected
    let inputs = vec![
        Variable::new("in1".into(), Unit::Volt, 0),
        Variable::new("in2".into(), Unit::Volt, 1),
    ];

    let summer = SummerBundle::new("SUM1".into(), inputs, None, None);

    // When: triples are generated
    let triples = summer.triples();

    // Then: empty triples are returned (no output equation)
    assert_eq!(triples.len(), 0);
}

/// [SummerBundle] Verify triples for a summer with single input
///
/// **Given** a summer with 1 input (gain=1.0) and output connected
/// **When** triples are generated
/// **Then** output->output=1 and output->input=-gain
///
/// **Characterization**
/// - Catches wrong output or input coefficients; exact entry oracle.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_summer_triples_single_input() {
    use crate::models::Unit;

    // Given: a summer with 1 input (gain=1.0) and output connected
    let inputs = vec![Variable::new("in1".into(), Unit::Volt, 0)];
    let output = Variable::new("out".into(), Unit::Volt, 1);

    let summer = SummerBundle::new("SUM1".into(), inputs, Some(output), None);

    // When: triples are generated
    let triples = summer.triples();

    // Then: output->output=1 and output->input=-gain
    assert_eq!(triples.len(), 2);
    let data = triples.data();
    assert_eq!(data[0], (1, 1, 1.0)); // output->output = 1
    assert_eq!(data[1], (1, 0, -1.0)); // output->input = -gain
}

/// [SummerBundle] Verify triples for a summer with multiple inputs and custom gains
///
/// **Given** a summer with 3 inputs and gains [2.0, 3.0, 4.0]
/// **When** triples are generated
/// **Then** output->output=1 and output->input_i=-gain_i for each input
///
/// **Characterization**
/// - Catches wrong per-input coefficients; exact entries for 3 gains.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_summer_triples_multiple_inputs() {
    use crate::models::Unit;

    // Given: a summer with 3 inputs and gains [2.0, 3.0, 4.0]
    let inputs = vec![
        Variable::new("in1".into(), Unit::Volt, 0),
        Variable::new("in2".into(), Unit::Volt, 1),
        Variable::new("in3".into(), Unit::Volt, 2),
    ];
    let output = Variable::new("out".into(), Unit::Volt, 3);
    let gains = vec![2.0, 3.0, 4.0];

    let summer = SummerBundle::new("SUM1".into(), inputs, Some(output), Some(gains));

    // When: triples are generated
    let triples = summer.triples();

    // Then: output->output=1 and output->input_i=-gain_i for each input
    assert_eq!(triples.len(), 4); // 1 output + 3 inputs
    let data = triples.data();
    assert_eq!(data[0], (3, 3, 1.0)); // output->output = 1
    assert_eq!(data[1], (3, 0, -2.0)); // output->in1 = -2.0
    assert_eq!(data[2], (3, 1, -3.0)); // output->in2 = -3.0
    assert_eq!(data[3], (3, 2, -4.0)); // output->in3 = -4.0
}

/// [SummerBundle] Verify summer equation: output = sum(gain_i * input_i)
///
/// **Given** a summer with 2 inputs and gains [1.5, 2.5]
/// **When** triples are generated
/// **Then** equation is: output - 1.5*in1 - 2.5*in2 = 0
///
/// **Characterization**
/// - Catches a sign or gain mixup in the KCL equation; exact entries.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_summer_triples_equation() {
    // Verify the equation: output = gain1*in1 + gain2*in2 + gain3*in3
    // Rearranged: output - gain1*in1 - gain2*in2 - gain3*in3 = 0
    use crate::models::Unit;

    // Given: a summer with 2 inputs and gains [1.5, 2.5]
    let inputs = vec![
        Variable::new("in1".into(), Unit::Volt, 0),
        Variable::new("in2".into(), Unit::Volt, 1),
    ];
    let output = Variable::new("out".into(), Unit::Volt, 2);
    let gains = vec![1.5, 2.5];

    let summer = SummerBundle::new("SUM1".into(), inputs, Some(output), Some(gains));

    // When: triples are generated
    let triples = summer.triples();

    // Then: equation is: output - 1.5*in1 - 2.5*in2 = 0
    let data = triples.data();
    // Equation: 1*out - 1.5*in1 - 2.5*in2 = 0
    // Or: out = 1.5*in1 + 2.5*in2
    assert_eq!(data[0], (2, 2, 1.0)); // coefficient of output
    assert_eq!(data[1], (2, 0, -1.5)); // coefficient of in1
    assert_eq!(data[2], (2, 1, -2.5)); // coefficient of in2
}

/// [SummerBundle] Verify pairs for a summer (no constant term)
///
/// **Given** a summer with input voltage vector
/// **When** pairs are generated
/// **Then** empty pairs are returned (summer has no constant term)
///
/// **Characterization**
/// - Catches a spurious constant term; the summer has none.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_summer_pairs() {
    use crate::models::Unit;

    // Given: a summer with input voltage vector
    let inputs = vec![Variable::new("in1".into(), Unit::Volt, 0)];
    let output = Variable::new("out".into(), Unit::Volt, 1);

    let summer = SummerBundle::new("SUM1".into(), inputs, Some(output), None);
    let x_vec = vec![1.0, 2.0];

    // When: pairs are generated
    let pairs = summer.pairs(&x_vec);

    // Then: empty pairs are returned (summer has no constant term)
    assert_eq!(pairs.len(), 0); // No constant term
}

/// [SummerBundle] Verify AC triples for a summer with gains
///
/// **Given** a summer with 2 inputs and gains [2.0, 3.0]
/// **When** AC triples are generated
/// **Then** output->output=1 and output->input_i=-gain_i (complex)
///
/// **Characterization**
/// - Catches wrong complex coefficients; exact real/imag per entry.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_summer_ac_triples() {
    use crate::models::Unit;

    // Given: a summer with 2 inputs and gains [2.0, 3.0]
    let inputs = vec![
        Variable::new("in1".into(), Unit::Volt, 0),
        Variable::new("in2".into(), Unit::Volt, 1),
    ];
    let output = Variable::new("out".into(), Unit::Volt, 2);
    let gains = vec![2.0, 3.0];

    let summer = SummerBundle::new("SUM1".into(), inputs, Some(output), Some(gains));

    // When: AC triples are generated
    let ac_triples = summer.ac_triples();

    // Then: output->output=1 and output->input_i=-gain_i (complex)
    assert_eq!(ac_triples.len(), 3);
    let data = ac_triples.data();
    assert_eq!(data[0].0, 2); // output_idx
    assert_eq!(data[0].1, 2); // output_idx
    assert_eq!(data[0].2.re, 1.0); // coefficient = 1
    assert_eq!(data[0].2.im, 0.0);

    assert_eq!(data[1].0, 2); // output_idx
    assert_eq!(data[1].1, 0); // in1_idx
    assert_eq!(data[1].2.re, -2.0); // -gain1
    assert_eq!(data[1].2.im, 0.0);

    assert_eq!(data[2].0, 2); // output_idx
    assert_eq!(data[2].1, 1); // in2_idx
    assert_eq!(data[2].2.re, -3.0); // -gain2
    assert_eq!(data[2].2.im, 0.0);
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

/// [SummerBundle] Verify summer configured as an inverter
///
/// **Given** a summer with gain=-1.0 (inverter configuration)
/// **When** triples are generated
/// **Then** equation is: output = -input (out + in = 0)
///
/// **Characterization**
/// - Catches a sign error for negative gains; exact entries.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_summer_inverter() {
    // Test using summer as an inverter: output = -1 * input
    use crate::models::Unit;

    // Given: a summer with gain=-1.0 (inverter configuration)
    let inputs = vec![Variable::new("in".into(), Unit::Volt, 0)];
    let output = Variable::new("out".into(), Unit::Volt, 1);
    let gains = vec![-1.0];

    let summer = SummerBundle::new("INV1".into(), inputs, Some(output), Some(gains));

    // When: triples are generated
    let triples = summer.triples();

    // Then: equation is: output = -input (out + in = 0)
    let data = triples.data();
    // Equation: out - (-1)*in = 0  =>  out = -in
    assert_eq!(data[0], (1, 1, 1.0)); // output coefficient
    assert_eq!(data[1], (1, 0, 1.0)); // input coefficient (negative of -1)
}

/// [SummerBundle] Verify weighted sum configuration
///
/// **Given** a summer with gains [0.5, 0.3, 0.2] (weights sum to 1.0)
/// **When** triples are generated
/// **Then** output = 0.5*in1 + 0.3*in2 + 0.2*in3
///
/// **Characterization**
/// - Catches wrong fractional weights; exact entries for [0.5, 0.3, 0.2].
///
/// Tags: [contract,models,numerical]
#[test]
fn test_summer_weighted_sum() {
    // Test a weighted sum: output = 0.5*in1 + 0.3*in2 + 0.2*in3
    use crate::models::Unit;

    // Given: a summer with gains [0.5, 0.3, 0.2] (weights sum to 1.0)
    let inputs = vec![
        Variable::new("in1".into(), Unit::Volt, 0),
        Variable::new("in2".into(), Unit::Volt, 1),
        Variable::new("in3".into(), Unit::Volt, 2),
    ];
    let output = Variable::new("out".into(), Unit::Volt, 3);
    let gains = vec![0.5, 0.3, 0.2];

    let summer = SummerBundle::new("WSUM1".into(), inputs, Some(output), Some(gains));

    // When: triples are generated
    let triples = summer.triples();

    // Then: output = 0.5*in1 + 0.3*in2 + 0.2*in3
    let data = triples.data();
    assert_eq!(data.len(), 4);
    assert_eq!(data[0], (3, 3, 1.0)); // output
    assert_eq!(data[1], (3, 0, -0.5)); // -0.5*in1
    assert_eq!(data[2], (3, 1, -0.3)); // -0.3*in2
    assert_eq!(data[3], (3, 2, -0.2)); // -0.2*in3
}

/// [SummerBundle] Verify summer configured as a differential amplifier
///
/// **Given** a summer with gains [1.0, -1.0] (differential configuration)
/// **When** triples are generated
/// **Then** output = in1 - in2
///
/// **Characterization**
/// - Catches a sign error in the double negation; exact entries.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_summer_differential() {
    // Test differential: output = in1 - in2
    use crate::models::Unit;

    // Given: a summer with gains [1.0, -1.0] (differential configuration)
    let inputs = vec![
        Variable::new("in1".into(), Unit::Volt, 0),
        Variable::new("in2".into(), Unit::Volt, 1),
    ];
    let output = Variable::new("out".into(), Unit::Volt, 2);
    let gains = vec![1.0, -1.0];

    let summer = SummerBundle::new("DIFF1".into(), inputs, Some(output), Some(gains));

    // When: triples are generated
    let triples = summer.triples();

    // Then: output = in1 - in2
    let data = triples.data();
    // Equation: out - 1*in1 - (-1)*in2 = 0  =>  out = in1 - in2
    assert_eq!(data[0], (2, 2, 1.0)); // output
    assert_eq!(data[1], (2, 0, -1.0)); // -1*in1
    assert_eq!(data[2], (2, 1, 1.0)); // -(-1)*in2 = +1*in2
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
