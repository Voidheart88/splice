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
    // Test the AC component only (sinusoidal part without DC offset)
    // In transient simulation, the DC offset is set by constant pairs, and
    // time-variant pairs only add the AC component
    let pairs_t0 = vsource.pairs(Some(&0.0));

    let &(idx, val) = pairs_t0
        .into_iter()
        .next()
        .expect("pairs() should return one entry at time 0");
    assert_eq!(idx, branch.idx());
    // Then: V(t=0)=3V (sin(π/2)=1)
    // At t=0: V_ac = 3.0 * sin(π/2 + 0) = 3.0 * 1.0 = 3.0
    assert!((val - 3.0).abs() < 1e-12);

    let pairs_t025 = vsource.pairs(Some(&0.25));
    let &(idx, val) = pairs_t025
        .into_iter()
        .next()
        .expect("pairs() should return one entry at time 0.25");
    assert_eq!(idx, branch.idx());
    // Then: V(t=0.25)=0V (sin(π)=0)
    // At t=0.25: V_ac = 3.0 * sin(π/2 + 2π*1*0.25) = 3.0 * sin(π/2 + π/2) = 3.0 * sin(π) = 0.0
    assert!((val - 0.0).abs() < 1e-12);
}
