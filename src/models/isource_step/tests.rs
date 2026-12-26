/// Tests for ISourceStepBundle
use super::*;

/// [ISourceStepBundle] Create a step current source and verify its name mutation coverage
///
/// **Given** a step current source with initial=0A, final=1A, delay=5s
/// **When** the source bundle is created
/// **Then** the name is correctly set
///
/// **Mutation coverage**
/// - `src/models/isource_step.rs` — `ISourceStepBundle::new`
///   (kills literal substitutions; tests constructor return paths)
///
/// **Characterization**
/// - Only the name is asserted; parameters are unchecked.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_isource_step_creation() {
    // Given: a step current source with initial=0A, final=1A, delay=5s
    let isource = ISourceStepBundle::new("I1".into(), None, None, 0.0, 1.0, 5.0);

    // Then: the name is correctly set
    assert_eq!(isource.name(), "I1".into());
}

/// [ISourceStepBundle] Verify pairs (DC current) for a step current source mutation coverage
///
/// **Given** a step current source with initial=2A, final=5A, delay=1s
/// **When** pairs are generated
/// **Then** node0 gets -2A and node1 gets +2A (initial value)
///
/// **Mutation coverage**
/// - `src/models/isource_step.rs` — `ISourceStepBundle::pairs`
///   (kills literal substitutions; tests pairs generation)
///
/// **Characterization**
/// - Catches wrong initial-value KCL entries; exact (-2, +2) oracle.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_isource_step_pairs() {
    use crate::models::Unit;

    // Given: a step current source with initial=2A, final=5A, delay=1s
    let node0 = Variable::new("1".into(), Unit::Ampere, 0);
    let node1 = Variable::new("2".into(), Unit::Ampere, 1);

    let isource = ISourceStepBundle::new(
        "I1".into(),
        Some(node0),
        Some(node1),
        2.0, // initial_value
        5.0, // final_value
        1.0, // delay_time
    );

    // When: pairs are generated
    let pairs = isource.pairs();

    // Then: node0 gets -2A and node1 gets +2A (initial value)
    assert_eq!(pairs.len(), 2);

    let data = pairs.data();
    assert_eq!(data[0], (0, -2.0)); // node0 gets -initial_value
    assert_eq!(data[1], (1, 2.0)); // node1 gets +initial_value
}

/// [ISourceStepBundle] Verify current at different times for step source
///
/// **Given** a step current source with initial=1A, final=5A, delay=10s
/// **When** current is evaluated before and after delay
/// **Then** current is 1A before delay and 5A after delay
/// [ISourceStepBundle] Verify current at different times for step source mutation coverage
///
/// **Given** a step current source with initial=1A, final=5A, delay=10s
/// **When** current is evaluated before and after delay
/// **Then** current is 1A before delay and 5A after delay
///
/// **Mutation coverage**
/// - `src/models/isource_step.rs` — `ISourceStepBundle::current_at_time`
///   (kills literal substitutions; tests current at time paths)
///
/// **Characterization**
/// - Catches a wrong delay boundary; probes before, exactly at and
///   after the delay with exact equality.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_isource_step_current_at_time() {
    // Given: a step current source with initial=1A, final=5A, delay=10s
    let isource = ISourceStepBundle::new(
        "I1".into(),
        None,
        None,
        1.0,  // initial_value
        5.0,  // final_value
        10.0, // delay_time
    );

    // When: current is evaluated before and after delay
    // Then: current is 1A before delay and 5A after delay
    // Before delay time
    assert_eq!(isource.current_at_time(0.0), 1.0);
    assert_eq!(isource.current_at_time(5.0), 1.0);
    assert_eq!(isource.current_at_time(9.999), 1.0);

    // At and after delay time
    assert_eq!(isource.current_at_time(10.0), 5.0);
    assert_eq!(isource.current_at_time(15.0), 5.0);
    assert_eq!(isource.current_at_time(100.0), 5.0);
}

/// [ISourceStepBundle] pairs_at_time stamps the level at the given time
///
/// **Given** a step with initial=2, final=8, delay=5 on nodes (0,1), then
/// on node 0 only
/// **When** `pairs_at_time` is evaluated before and after the delay
/// **Then** the entries are [-2, +2] before and [-8, +8] after, [-2] for the
/// single-node case
///
/// **Mutation coverage**
/// - `src/models/isource_step/reactive.rs` -
///   `ISourceStepBundle::pairs_at_time`
///   (kills the Pairs FnValue replacement and both `-` deletions)
///
/// **Characterization**
/// - Catches wrong level selection or stamp signs; exact arrays before
///   and after the delay.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_isource_step_pairs_at_time_signs() {
    let both = ISourceStepBundle::new(
        "I1".into(),
        Some(Variable::new("1".into(), Unit::Ampere, 0)),
        Some(Variable::new("2".into(), Unit::Ampere, 1)),
        2.0,
        8.0,
        5.0,
    );
    assert_eq!(both.pairs_at_time(None).as_slice(), &[(0, -2.0), (1, 2.0)]);
    assert_eq!(
        both.pairs_at_time(Some(&6.0)).as_slice(),
        &[(0, -8.0), (1, 8.0)]
    );

    let single = ISourceStepBundle::new(
        "I1".into(),
        Some(Variable::new("1".into(), Unit::Ampere, 0)),
        None,
        2.0,
        8.0,
        5.0,
    );
    assert_eq!(single.pairs_at_time(None).as_slice(), &[(0, -2.0)]);
}

/// [ISourceStepBundle] the constant single-node pair keeps the KCL sign
///
/// **Given** a step source with initial=2 on node 0 only
/// **When** `pairs` is generated
/// **Then** node 0 gets -2 A
///
/// **Mutation coverage**
/// - `src/models/isource_step/constant.rs` - `ISourceStepBundle::pairs`
///   (kills the `-` deletion on the node0 arm)
#[test]
fn test_isource_step_pairs_single_node_sign() {
    let source = ISourceStepBundle::new(
        "I1".into(),
        Some(Variable::new("1".into(), Unit::Ampere, 0)),
        None,
        2.0,
        8.0,
        5.0,
    );
    assert_eq!(source.pairs().as_slice(), &[(0, -2.0)]);
}

/// [SerdeISourceStep] processing creates a step source with both terminals
///
/// **Given** a SerdeISourceStep "I1" between "a" and "b" with 2/8 A and 5 s
/// **When** it is processed into an element
/// **Then** the levels and delay are carried over
///
/// **Characterization**
/// - Coverage test for the serde conversion; exact parameter oracle.
#[test]
fn test_serde_isource_step_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    let serde_source = crate::models::isource_step::serde::SerdeISourceStep {
        name: "I1".to_string(),
        node0: "a".to_string(),
        node1: "b".to_string(),
        initial_value: 2.0,
        final_value: 8.0,
        delay_time: 5.0,
    };
    let mut variables = Vec::new();
    let mut var_map = std::collections::HashMap::new();
    let element = serde_source.process(&mut variables, &mut var_map);
    match element {
        Element::ISourceStep(source) => {
            assert_eq!(&*source.name(), "I1");
            assert_eq!(source.initial_value, 2.0);
            assert_eq!(source.final_value, 8.0);
            assert_eq!(source.delay_time, 5.0);
        }
        other => panic!("expected isource step, got {other:?}"),
    }
    assert_eq!(variables.len(), 2);
}
