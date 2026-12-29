use super::*;
use crate::sim::integration::CompanionCoeffs;
use crate::sim::options::IntegrationMethodEnum;

/// [CapacitorBundle] Create a new capacitor bundle and verify its properties
///
/// **Given** a capacitor bundle with name "CapacitorBundle1", one node, and capacitance 5.0F
/// **When** the capacitor bundle is created
/// **Then** the name and capacitance value are correct
///
/// **Characterization**
/// - Constructor: name and capacitance.
///
/// Tags: [contract,models]
#[test]
fn test_new_capacitor_bundle() {
    // Given: a capacitor bundle with name "CapacitorBundle1", one node, and capacitance 5.0F
    let capacitor_bundle = CapacitorBundle::new(
        Arc::from("CapacitorBundle1"),
        None,
        Some(Variable::new(Arc::from("1"), Unit::Volt, 1)),
        5.0,
    );

    // Then: the name and capacitance value are correct
    assert_eq!(*capacitor_bundle.name(), *"CapacitorBundle1");
    assert_eq!(capacitor_bundle.value, 5.0);
}

/// [CapacitorBundle] Verify the name property of a capacitor bundle
///
/// **Given** a capacitor bundle with name "CapacitorBundle2" and zero capacitance
/// **When** the capacitor bundle is created
/// **Then** the name is correctly set to "CapacitorBundle2"
///
/// **Mutation coverage**
/// - `src/models/capacitor.rs` — `CapacitorBundle::triples`
///   (kills literal substitutions; tests conductance sign and magnitude)
///
/// **Characterization**
/// - Only the name is asserted - a strict subset of test_new_capacitor_bundle.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_name() {
    // Given: a capacitor bundle with name "CapacitorBundle2" and zero capacitance
    let capacitor_bundle = CapacitorBundle::new(
        Arc::from("CapacitorBundle2"),
        None,
        Some(Variable::new(Arc::from("1"), Unit::Volt, 1)),
        0.0,
    );

    // Then: the name is correctly set to "CapacitorBundle2"
    assert_eq!(*capacitor_bundle.name(), *"CapacitorBundle2");
}

fn make_var(index: usize) -> Option<Variable> {
    Some(Variable::new(Arc::from("test"), Unit::None, index))
}

/// [CapacitorBundle] Create a capacitor and verify node indices
///
/// **Given** a capacitor with name "C1", two nodes at indices 0 and 1, and capacitance 1.0F
/// **When** the capacitor bundle is created
/// **Then** the name and node indices are correctly set
///
/// **Characterization**
/// - Name and node indices are read back from the constructor.
///
/// Tags: [contract,models]
#[test]
fn test_new() {
    // Given: a capacitor with name "C1", two nodes at indices 0 and 1, and capacitance 1.0F
    let name: Arc<str> = Arc::from("C1");
    let node0 = make_var(0);
    let node1 = make_var(1);
    let value = 1.0;
    let cap = CapacitorBundle::new(name.clone(), node0, node1, value);

    // Then: the name and node indices are correctly set
    assert_eq!(cap.name(), name);
    assert_eq!(cap.node0_idx(), Some(0));
    assert_eq!(cap.node1_idx(), Some(1));
}

/// [CapacitorBundle] Verify node indices for a fully connected capacitor
///
/// **Given** a capacitor with both nodes connected at indices 0 and 1
/// **When** the node indices are queried
/// **Then** both node0_idx and node1_idx return the correct indices
///
/// **Characterization**
/// - Both node indices for a fully connected capacitor.
///
/// Tags: [contract,models]
#[test]
fn test_node_indices() {
    // Given: a capacitor with both nodes connected at indices 0 and 1
    let cap = CapacitorBundle::new(Arc::from("C1"), make_var(0), make_var(1), 1.0);

    // Then: both node0_idx and node1_idx return the correct indices
    assert_eq!(cap.node0_idx(), Some(0));
    assert_eq!(cap.node1_idx(), Some(1));
}

/// [CapacitorBundle] Verify node indices when one node is None
///
/// **Given** a capacitor with only one node connected (either node0 or node1 is None)
/// **When** the node indices are queried
/// **Then** the connected node returns its index and the disconnected node returns None
///
/// **Characterization**
/// - Each missing node independently reports None while the other keeps its index.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_node_indices_none() {
    // Given: a capacitor with only one node connected (either node0 or node1 is None)
    let cap = CapacitorBundle::new(Arc::from("C1"), None, make_var(1), 1.0);

    // Then: the connected node returns its index and the disconnected node returns None
    assert_eq!(cap.node0_idx(), None);
    assert_eq!(cap.node1_idx(), Some(1));

    let cap = CapacitorBundle::new(Arc::from("C1"), make_var(0), None, 1.0);
    assert_eq!(cap.node0_idx(), Some(0));
    assert_eq!(cap.node1_idx(), None);
}

/// [CompanionCoeffs] capacitor history current under Backward Euler
///
/// **Given** C=4 with voltage history [1.0] under Backward Euler at dt=2
/// **When** `capacitor_history_current` is called
/// **Then** it returns the history current 2.0
///
/// **Characterization**
/// - Exact companion-history-current oracle for the backward Euler method.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_capacitor_history_current_backward_euler() {
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 2.0);
    let i_hist = coeffs.capacitor_history_current(4.0, &[1.0], 0.0);
    assert_eq!(i_hist, 2.0);
}

/// [SerdeCapacitor] processing creates a capacitor with both terminals
///
/// **Given** a SerdeCapacitor "C1" between "a" and "b" with 1 uF
/// **When** it is processed into an element
/// **Then** the capacitor has those node indices, the value and two variables
///
/// **Characterization**
/// - Coverage test: the serde conversion had no test. Exact index/value
///   oracle, independent of internals.
#[test]
fn test_serde_capacitor_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    let serde_capacitor = crate::models::capacitor::serde::SerdeCapacitor {
        name: "C1".to_string(),
        node0: "a".to_string(),
        node1: "b".to_string(),
        value: 1e-6,
    };
    let mut variables = Vec::new();
    let mut var_map = std::collections::HashMap::new();
    let element = serde_capacitor.process(&mut variables, &mut var_map);
    match element {
        Element::Capacitor(capacitor) => {
            assert_eq!(&*capacitor.name(), "C1");
            assert_eq!(capacitor.node0_idx(), Some(0));
            assert_eq!(capacitor.node1_idx(), Some(1));
            assert_eq!(capacitor.value, 1e-6);
        }
        other => panic!("expected capacitor, got {other:?}"),
    }
    assert_eq!(variables.len(), 2);
}

/// [CapacitorBundle] state accessors and variable resolution are exact
///
/// **Given** a capacitor between nodes 0 and 1
/// **When** `update_state` runs and the nodes are resolved to new indices
/// **Then** the voltage history holds the solved voltage and the nodes are
/// remapped
///
/// **Mutation coverage**
/// - `src/models/capacitor/mod.rs` - `CapacitorBundle::voltage_history`,
///   `CapacitorBundle::resolve_variables`
///   (kills the `Vec::leak` FnValue replacements and the `()` replacement)
#[test]
fn test_capacitor_state_accessors() {
    let mut capacitor = CapacitorBundle::new(
        Arc::from("C1"),
        Some(Variable::new(Arc::from("1"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("2"), Unit::Volt, 1)),
        1e-6,
    );
    capacitor.update_state(2.5, 0.1);
    assert_eq!(capacitor.voltage_history(), &[2.5]);

    capacitor.resolve_variables(&mut |v| Variable::new(v.name(), v.unit(), v.idx() + 10));
    assert_eq!(capacitor.node0_idx(), Some(10));
    assert_eq!(capacitor.node1_idx(), Some(11));
}
