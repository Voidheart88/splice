use super::*;
use crate::spot::NUMERIC_PI;

fn create_variable(name: &str, unit: Unit, idx: usize) -> Variable {
    Variable(Arc::from(name.to_string()), unit, idx)
}

/// [VSourceSinBundle] Create a sine voltage source and verify its properties
///
/// **Given** a sine voltage source with amplitude 1.0V, frequency 1Hz, phase 0
/// **When** the source bundle is created
/// **Then** name, triples count, pairs count, and parameters are correct
///
/// **Characterization**
/// - Catches wrong constructor fields; asserts name, parameters and
///   triple/pair counts.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_new_vsource_sin_bundle() {
    // Given: a sine voltage source with amplitude 1.0V, frequency 1Hz, phase 0
    let vsource_sin_bundle = VSourceSinBundle::builder(
        Arc::from("VSourceSinBundle1".to_string()),
        create_variable("Branch1", Unit::Ampere, 0),
    )
    .nodes(
        Some(create_variable("Node0", Unit::Volt, 1)),
        Some(create_variable("Node1", Unit::Volt, 2)),
    )
    .dc_offset(0.0)
    .amplitude(1.0)
    .frequency(1.0)
    .phase(0.0)
    .build();

    // Then: name, triples count, pairs count, and parameters are correct
    assert_eq!(*vsource_sin_bundle.name(), *"VSourceSinBundle1");
    assert_eq!(vsource_sin_bundle.triples().len(), 4);
    assert_eq!(vsource_sin_bundle.pairs(Some(&0.0)).len(), 1);
    assert_eq!(vsource_sin_bundle.amplitude, 1.0);
    assert_eq!(vsource_sin_bundle.frequency, 1.0);
    assert_eq!(vsource_sin_bundle.phase, 0.0);
}

/// [VSourceSinBundle] Verify the name property of a sine voltage source
///
/// **Given** a sine voltage source with name "VSourceSinBundle2"
/// **When** the source bundle is created
/// **Then** the name is correctly set
///
/// **Characterization**
/// - Only the name is asserted - a strict subset of
///   test_new_vsource_sin_bundle.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_name() {
    // Given: a sine voltage source with name "VSourceSinBundle2"
    let vsource_sin_bundle = VSourceSinBundle::builder(
        Arc::from("VSourceSinBundle2".to_string()),
        create_variable("Branch2", Unit::Ampere, 0),
    )
    .nodes(
        Some(create_variable("Node0", Unit::Volt, 1)),
        Some(create_variable("Node1", Unit::Volt, 2)),
    )
    .dc_offset(0.0)
    .amplitude(1.0)
    .frequency(1.0)
    .phase(0.0)
    .build();

    // Then: the name is correctly set
    assert_eq!(*vsource_sin_bundle.name(), *"VSourceSinBundle2");
}

/// [VSourceSinBundle] Verify triples count for a sine voltage source
///
/// **Given** a sine voltage source with branch and nodes connected
/// **When** triples are generated
/// **Then** it contains 4 entries (MNA stamp)
///
/// **Characterization**
/// - Count-only oracle: catches a collapsed MNA stamp, not wrong entries.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_triples() {
    // Given: a sine voltage source with branch and nodes connected
    let vsource_sin_bundle = VSourceSinBundle::builder(
        Arc::from("VSourceSinBundle3".to_string()),
        create_variable("Branch3", Unit::Ampere, 0),
    )
    .nodes(
        Some(create_variable("Node0", Unit::Volt, 1)),
        Some(create_variable("Node1", Unit::Volt, 2)),
    )
    .dc_offset(0.0)
    .amplitude(1.0)
    .frequency(1.0)
    .phase(0.0)
    .build();

    // When: triples are generated
    // Then: it contains 4 entries (MNA stamp)
    assert_eq!(vsource_sin_bundle.triples().len(), 4);
}

/// [VSourceSinBundle] Verify pairs (voltage) at different times for sine source
///
/// **Given** a sine source with dc_offset=2V, amplitude=3V, frequency=1Hz, phase=π/2
/// **When** pairs are evaluated at t=0 and t=0.25
/// **Then** V(t=0)=3V (sin(π/2)=1) and V(t=0.25)=0V (sin(π)=0)
///
/// **Characterization**
/// - Catches wrong DC offset, amplitude sign, phase handling or angular
///   frequency; oracle evaluates the analytic sine at two times.
///
/// Tags: [contract,models,numerical]
#[test]
fn vsource_sin_pairs_returns_correct_values() {
    // Given: a sine source with dc_offset=2V, amplitude=3V, frequency=1Hz, phase=π/2
    let name = Arc::from("V1");
    let branch = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);
    let node0 = Some(Variable::new(Arc::from("n1"), Unit::Volt, 1));

    let vsource = VSourceSinBundle::builder(name, branch.clone())
        .nodes(node0, None)
        .dc_offset(2.0)
        .amplitude(3.0)
        .frequency(1.0)
        .phase(NUMERIC_PI / Numeric::from(2.0))
        .build();

    // When: pairs are evaluated at t=0 and t=0.25
    // The time-variant pair carries the full source value (DC offset plus
    // sinusoidal part); the DC/initial value in the operating point comes
    // from the same function with time=None.
    let pairs_t0 = vsource.pairs(Some(&0.0));

    let &(idx, val) = pairs_t0
        .into_iter()
        .next()
        .expect("pairs() should return one entry at time 0");
    assert_eq!(idx, branch.idx());
    // Then: V(t=0)=5V (offset 2 + 3*sin(π/2))
    assert!((val - 5.0).abs() < 1e-12);

    let pairs_t025 = vsource.pairs(Some(&0.25));
    let &(idx, val) = pairs_t025
        .into_iter()
        .next()
        .expect("pairs() should return one entry at time 0.25");
    assert_eq!(idx, branch.idx());
    // Then: V(t=0.25)=2V (offset 2 + 3*sin(π)=2)
    assert!((val - 2.0).abs() < 1e-12);
}

/// [VSourceSinBundle] stamps and accessors are exact
///
/// **Given** a sine source with branch 4, nodes 5 and 6, AC amplitude 2
/// **When** `triples`, `ac_triples`, `ac_pairs` and the accessors are
/// evaluated, and the voltage is set to 7.5
/// **Then** the MNA signs, the AC pair and the set value are exact
///
/// **Mutation coverage**
/// - `src/models/vsource_sine/constant.rs` - `VSourceSinBundle::triples`,
///   `VSourceSinBundle::ac_triples`, `VSourceSinBundle::ac_pairs`
/// - `src/models/vsource_sine/mod.rs` - `VSourceSinBundle::branch_idx`,
///   `VSourceSinBundle::node1_idx`, `VSourceSinBundle::set_voltage`
///   (kills the `-` deletions, the FnValue replacements and the
///   `branch_idx`/`node1_idx` constants)
///
/// **Characterization**
/// - Catches wrong MNA/AC signs and constant accessors; exact arrays
///   and accessor values.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_vsource_sin_stamps_and_accessors() {
    let mut source = VSourceSinBundle::builder(
        Arc::from("V1"),
        Variable::new(Arc::from("V1#branch"), Unit::Ampere, 4),
    )
    .nodes(
        Some(Variable::new(Arc::from("p"), Unit::Volt, 5)),
        Some(Variable::new(Arc::from("n"), Unit::Volt, 6)),
    )
    .dc_offset(0.0)
    .amplitude(1.0)
    .frequency(1.0)
    .phase(0.0)
    .ac_value(Some(2.0))
    .build();

    assert_eq!(source.branch_idx(), 4);
    assert_eq!(source.node1_idx(), Some(6));
    assert_eq!(
        source.triples().as_slice(),
        &[(4, 5, 1.0), (5, 4, 1.0), (4, 6, -1.0), (6, 4, -1.0)]
    );
    let ac = source.ac_triples();
    assert_eq!(ac.as_slice()[2].2.re, -1.0);
    assert_eq!(ac.as_slice()[3].2.re, -1.0);
    assert_eq!(
        source.ac_pairs().as_slice(),
        &[(4, Complex::new(2.0, 0.0))]
    );

    source.set_voltage(7.5);
    assert_eq!(source.pairs(None).as_slice()[0].1, 7.5);
}

/// [SerdeVSourceSin] processing creates a sine source with branch first
///
/// **Given** a SerdeVSourceSin "V1" with all waveform fields
/// **When** it is processed into an element
/// **Then** the branch variable comes first and every field is carried over
///
/// **Characterization**
/// - Coverage test for the serde conversion; pins branch-first variable
///   creation and exact waveform fields.
#[test]
fn test_serde_vsource_sin_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    let serde_source = crate::models::vsource_sine::serde::SerdeVSourceSin {
        name: "V1".to_string(),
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
        Element::VSourceSin(source) => {
            assert_eq!(&*source.name(), "V1");
            assert_eq!(source.branch_idx(), 0);
            assert_eq!(source.dc_offset, 1.0);
            assert_eq!(source.amplitude, 2.0);
            assert_eq!(source.frequency, 3.0);
            assert_eq!(source.phase, 4.0);
        }
        other => panic!("expected sine source, got {other:?}"),
    }
    assert_eq!(variables.len(), 3);
}
