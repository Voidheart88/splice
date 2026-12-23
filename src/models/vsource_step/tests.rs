use std::sync::Arc;

use crate::models::vsource_step::VSourceStepBundle;
use crate::models::{Unit, Variable};

/// [VSourceStepBundle] Create a step voltage source and verify its properties
///
/// **Given** a step source with initial=0V, final=10V, step_time=1ms
/// **When** the source bundle is created
/// **Then** name and parameters are correctly set
///
/// **Characterization**
/// - Catches wrong builder fields; asserts name and all three parameters.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_step_source_creation() {
    // Given: a step source with initial=0V, final=10V, step_time=1ms
    let branch = Variable::new(Arc::from("branch_V1"), Unit::Ampere, 0);
    let node0 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("0"), Unit::Volt, 2);

    let step_source = VSourceStepBundle::builder("V1".into(), branch)
        .nodes(Some(node0), Some(node1))
        .initial_value(0.0)
        .final_value(10.0)
        .step_time(0.001)
        .build();

    // Then: name and parameters are correctly set
    assert_eq!(step_source.name(), Arc::from("V1"));
    assert_eq!(step_source.initial_value, 0.0);
    assert_eq!(step_source.final_value, 10.0);
    assert_eq!(step_source.step_time, 0.001);
}

/// [VSourceStepBundle] Verify pairs before step time
///
/// **Given** a step source with initial=0V, final=10V, step_time=1ms
/// **When** pairs are evaluated at t=0.5ms (before step)
/// **Then** voltage is initial value (0.0V)
///
/// **Characterization**
/// - Catches a wrong pre-step value or dropped entry; asserts length and
///   only the branch entry's value.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_step_source_pairs_before_step() {
    // Given: a step source with initial=0V, final=10V, step_time=1ms
    let branch = Variable::new(Arc::from("branch_V1"), Unit::Ampere, 0);
    let node0 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("0"), Unit::Volt, 2);

    let step_source = VSourceStepBundle::builder("V1".into(), branch)
        .nodes(Some(node0), Some(node1))
        .initial_value(0.0)
        .final_value(10.0)
        .step_time(0.001)
        .build();

    // When: pairs are evaluated at t=0.5ms (before step)
    let pairs = step_source.pairs(Some(&0.0005));
    let pairs_data = pairs.data();

    // Then: voltage is initial value (0.0V)
    assert_eq!(pairs_data.len(), 2); // Branch and node
    assert_eq!(pairs_data[0].1, 0.0); // Should be initial value
}

/// [VSourceStepBundle] Verify pairs after step time
///
/// **Given** a step source with initial=0V, final=10V, step_time=1ms
/// **When** pairs are evaluated at t=1.5ms (after step)
/// **Then** voltage is final value (10.0V)
///
/// **Characterization**
/// - Catches a wrong post-step value; the step boundary itself is not
///   probed (only t=1.5ms).
///
/// Tags: [contract,models,boundary]
#[test]
fn test_step_source_pairs_after_step() {
    // Given: a step source with initial=0V, final=10V, step_time=1ms
    let branch = Variable::new(Arc::from("branch_V1"), Unit::Ampere, 0);
    let node0 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("0"), Unit::Volt, 2);

    let step_source = VSourceStepBundle::builder("V1".into(), branch)
        .nodes(Some(node0), Some(node1))
        .initial_value(0.0)
        .final_value(10.0)
        .step_time(0.001)
        .build();

    // When: pairs are evaluated at t=1.5ms (after step)
    let pairs = step_source.pairs(Some(&0.0015));
    let pairs_data = pairs.data();

    // Then: voltage is final value (10.0V)
    assert_eq!(pairs_data.len(), 2); // Branch and node
    assert_eq!(pairs_data[0].1, 10.0); // Should be final value
}

/// [VSourceStepBundle] Verify pairs for OP analysis (no time)
///
/// **Given** a step source with initial=5V, final=10V, step_time=1ms
/// **When** pairs are evaluated for OP analysis (None time)
/// **Then** voltage is initial value (5.0V)
///
/// **Characterization**
/// - Catches an OP evaluation that does not use the initial value.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_step_source_pairs_op_analysis() {
    // Given: a step source with initial=5V, final=10V, step_time=1ms
    let branch = Variable::new(Arc::from("branch_V1"), Unit::Ampere, 0);
    let node0 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let node1 = Variable::new(Arc::from("0"), Unit::Volt, 2);

    let step_source = VSourceStepBundle::builder("V1".into(), branch)
        .nodes(Some(node0), Some(node1))
        .initial_value(5.0)
        .final_value(10.0)
        .step_time(0.001)
        .build();

    // When: pairs are evaluated for OP analysis (None time)
    let pairs = step_source.pairs(None);
    let pairs_data = pairs.data();

    // Then: voltage is initial value (5.0V)
    assert_eq!(pairs_data.len(), 2); // Branch and node
    assert_eq!(pairs_data[0].1, 5.0); // Should be initial value
}

/// [VSourceStepBundle] stamps, setter and AC pair are exact
///
/// **Given** a step source with branch 4, nodes 5 and 6, AC value 2
/// **When** `triples`, `ac_pairs` and `set_voltage(7.5)` are used
/// **Then** the MNA signs are exact, the AC pair is stamped and both step
/// levels become 7.5
///
/// **Mutation coverage**
/// - `src/models/vsource_step/constant.rs` - `VSourceStepBundle::triples`,
///   `VSourceStepBundle::ac_pairs`
/// - `src/models/vsource_step/mod.rs` - `VSourceStepBundle::set_voltage`
///   (kills the `-` deletions, the FnValue replacement and the `()`
///   replacement of the setter)
///
/// **Characterization**
/// - Catches wrong MNA signs, a no-op setter or a dropped AC pair.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_vsource_step_stamps_and_setter() {
    let mut source = VSourceStepBundle::builder(
        "V1".into(),
        Variable::new(Arc::from("V1#branch"), Unit::Ampere, 4),
    )
    .nodes(
        Some(Variable::new(Arc::from("p"), Unit::Volt, 5)),
        Some(Variable::new(Arc::from("n"), Unit::Volt, 6)),
    )
    .initial_value(0.0)
    .final_value(10.0)
    .step_time(1e-3)
    .build();

    assert_eq!(
        source.triples().as_slice(),
        &[(4, 5, 1.0), (5, 4, 1.0), (4, 6, -1.0), (6, 4, -1.0)]
    );
    source.ac_value = Some(2.0);
    assert_eq!(
        source.ac_pairs().as_slice(),
        &[(4, num::Complex::new(2.0, 0.0))]
    );

    source.set_voltage(7.5);
    assert_eq!(source.initial_value, 7.5);
    assert_eq!(source.final_value, 7.5);
}

/// [SerdeVSourceStep] conversions carry the step parameters
///
/// **Given** a SerdeVSourceStep with all fields set
/// **When** it is converted into an Element and the bundle back
/// **Then** the element keeps the values, and the reverse conversion drops
/// the AC value (documented: the bundle does not store it)
///
/// **Characterization**
/// - Coverage test for the three conversion impls; pins the documented AC
///   loss on the reverse path.
#[test]
fn test_serde_vsource_step_conversions() {
    use crate::models::Element;
    let serde = crate::models::vsource_step::serde::SerdeVSourceStep {
        name: "V1".to_string(),
        node0: Some("a".to_string()),
        node1: Some("b".to_string()),
        initial_value: 1.0,
        final_value: 2.0,
        step_time: 3.0,
        ac_value: Some(4.0),
    };
    let element: Element = serde.into();
    match element {
        Element::VSourceStep(source) => {
            assert_eq!(&*source.name(), "V1");
            assert_eq!(source.initial_value, 1.0);
            assert_eq!(source.final_value, 2.0);
            assert_eq!(source.step_time, 3.0);
            assert_eq!(source.ac_value, Some(4.0));

            let back: crate::models::vsource_step::serde::SerdeVSourceStep = source.into();
            assert_eq!(back.name, "V1");
            assert_eq!(back.initial_value, 1.0);
            assert_eq!(back.ac_value, None, "AC value is not stored in the bundle");
        }
        other => panic!("expected step source, got {other:?}"),
    }
}
