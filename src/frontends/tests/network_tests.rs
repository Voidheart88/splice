use std::sync::Arc;

use crate::frontends::Frontend;
use crate::frontends::serde::SerdeFormat;
use crate::frontends::serde::SerdeFrontend;
use crate::frontends::serde::{SerdeCircuit, SerdeDC, SerdeElement, SerdeOption, SerdeSimulation};
use crate::models::Unit;
use crate::models::resistor::serde::SerdeResistor;
use crate::models::vsource::serde::SerdeVSource;
use crate::sim::commands::SimulationCommand;
use crate::sim::simulation_result::VariableTable;

/// Test network frontend MessagePack serialization/deserialization
///
/// **Given** a SerdeCircuit with resistor, voltage source, simulation, and options
/// **When** the circuit is serialized to MessagePack and deserialized back
/// **Then** the deserialized circuit matches the original
///
/// **Characterization**
/// - Catches a MessagePack round-trip that loses whole sections; only
///   lengths are compared, not the deserialized contents.
///
/// Tags: [invariant,network,boundary]
#[test]
fn test_network_frontend_basic() {
    // Given: simple test circuit
    let circuit = SerdeCircuit {
        elements: vec![
            SerdeElement::Resistor(SerdeResistor {
                name: "R1".to_string(),
                node0: "n1".to_string(),
                node1: "0".to_string(),
                value: 10.0,
            }),
            SerdeElement::VSource(SerdeVSource {
                name: "V1".to_string(),
                node0: "0".to_string(),
                node1: "n1".to_string(),
                value: 5.0,
                ac_value: None,
            }),
        ],
        simulations: vec![SerdeSimulation::OP],
        options: vec![SerdeOption {
            out: Some("n1".to_string()),
            temp: None,
            autotune: None,
            integration: None,
            gmin: None,
            rshunt: None,
        }],
    };

    // When: MessagePack serialization/deserialization
    let serialized = rmp_serde::to_vec(&circuit).expect("serialization");
    let deserialized: SerdeCircuit = rmp_serde::from_slice(&serialized).expect("from_slice");

    // Then: verify circuit was correctly serialized/deserialized
    assert_eq!(deserialized.elements.len(), 2);
    assert_eq!(deserialized.simulations.len(), 1);
    assert_eq!(deserialized.options.len(), 1);
}

/// Test network backend MessagePack serialization of simulation results
///
/// **Given** SimulationResults with Op simulation containing voltage variable
/// **When** the results are serialized to MessagePack
/// **Then** serialization produces non-empty output
///
/// **Characterization**
/// - Only asserts that serialization is non-empty - any output passes;
///   it catches panics, not wrong encoding.
///
/// Tags: [contract,network,fragile]
#[test]
fn test_network_backend_basic() {
    use crate::models::Variable;
    use crate::sim::simulation_result::Sim;
    use crate::sim::simulation_result::SimulationResults;
    use std::sync::Arc;
    // Given: simulation results with Op data
    let results = SimulationResults {
        results: vec![Sim::Op(vec![(0, 5.0)])],
        step_labels: Vec::new(),
        variables: VariableTable::new(&[Variable::new(Arc::from("n1"), Unit::Volt, 0)]),
    };

    // When: MessagePack serialization
    let serialized = rmp_serde::to_vec(&results).expect("serialization");
    // Then: verify non-empty output
    assert!(!serialized.is_empty());
}

/// Test network integration: JSON circuit to SerdeFrontend to Simulation
///
/// **Given** a SerdeCircuit serialized to JSON string
/// **When** SerdeFrontend parses the JSON and creates a simulation
/// **Then** simulation contains correct commands, elements, options, and variables
///
/// **Characterization**
/// - Catches a broken JSON -> frontend -> simulation chain; asserts
///   section counts and one variable name.
///
/// Tags: [integration,network,frontend]
#[test]
fn test_network_integration() {
    // Given: SerdeCircuit with resistor and voltage source
    let circuit = SerdeCircuit {
        elements: vec![
            SerdeElement::Resistor(SerdeResistor {
                name: "R1".to_string(),
                node0: "n1".to_string(),
                node1: "0".to_string(),
                value: 100.0,
            }),
            SerdeElement::VSource(SerdeVSource {
                name: "V1".to_string(),
                node0: "0".to_string(),
                node1: "n1".to_string(),
                value: 10.0,
                ac_value: None,
            }),
        ],
        simulations: vec![SerdeSimulation::OP],
        options: vec![SerdeOption {
            out: Some("n1".to_string()),
            temp: None,
            autotune: None,
            integration: None,
            gmin: None,
            rshunt: None,
        }],
    };

    // When: JSON serialization and frontend parsing
    let json_string = serde_json::to_string(&circuit).expect("serialization");
    let frontend_result = SerdeFrontend::try_new_from_string(json_string, SerdeFormat::Json);

    // Then: verify simulation is created correctly
    match frontend_result {
        Ok(frontend) => {
            // Use the Frontend trait method
            let sim_result = Frontend::simulation(&frontend);
            let sim = sim_result.expect("parse");

            // Verify the simulation was created correctly
            assert_eq!(sim.commands.len(), 1);
            assert_eq!(sim.store.len(), 2);
            assert_eq!(sim.options.len(), 1);

            // Check that we have the right variables
            assert!(sim.variables.iter().any(|v| v.name() == Arc::from("n1")));
        }
        Err(e) => panic!("Failed to create frontend: {}", e),
    }
}

/// Test network DC analysis through Serde frontend
///
/// **Given** a SerdeCircuit with DC sweep simulation (V1 from 0V to 10V, step 2.5V)
/// **When** the circuit is serialized to JSON and parsed by SerdeFrontend
/// **Then** simulation contains DC command with correct source and sweep parameters
///
/// **Characterization**
/// - Catches dropped or mis-mapped DC sweep parameters; exact source and
///   start/stop/step values.
///
/// Tags: [integration,network,numerical]
#[test]
fn test_network_dc_analysis() {
    // Given: DC sweep test circuit
    let circuit = SerdeCircuit {
        elements: vec![
            SerdeElement::Resistor(SerdeResistor {
                name: "R1".to_string(),
                node0: "n1".to_string(),
                node1: "0".to_string(),
                value: 100.0,
            }),
            SerdeElement::VSource(SerdeVSource {
                name: "V1".to_string(),
                node0: "0".to_string(),
                node1: "n1".to_string(),
                value: 0.0, // Initial value
                ac_value: None,
            }),
        ],
        simulations: vec![SerdeSimulation::DC(SerdeDC::new(
            "V1".to_string(),
            0.0,
            10.0,
            2.5,
        ))],
        options: vec![SerdeOption {
            out: Some("n1".to_string()),
            temp: None,
            autotune: None,
            integration: None,
            gmin: None,
            rshunt: None,
        }],
    };

    // When: JSON serialization and frontend parsing
    let json_string = serde_json::to_string(&circuit).expect("serialization");
    let frontend_result = SerdeFrontend::try_new_from_string(json_string, SerdeFormat::Json);

    // Then: verify DC command parameters
    match frontend_result {
        Ok(frontend) => {
            // Use the Frontend trait method
            let sim_result = Frontend::simulation(&frontend);
            let sim = sim_result.expect("parse");

            // Verify the simulation was created correctly
            assert_eq!(sim.commands.len(), 1);
            assert_eq!(sim.store.len(), 2);
            assert_eq!(sim.options.len(), 1);

            // Check that we have DC command with correct parameters
            if let SimulationCommand::Dc(source, start, stop, step, _) = &sim.commands[0] {
                assert_eq!(source.as_ref(), "V1");
                assert!((start - 0.0).abs() < 1e-10);
                assert!((stop - 10.0).abs() < 1e-10);
                assert!((step - 2.5).abs() < 1e-10);
            } else {
                panic!("Expected DC command");
            }
        }
        Err(e) => panic!("Failed to create frontend: {}", e),
    }
}

/// Test conversion of SerdeSimulation::OP to SimulationCommand
///
/// **Given** a SerdeSimulation::OP variant
/// **When** converted to SimulationCommand using From trait
/// **Then** result equals SimulationCommand::Op
///
/// **Characterization**
/// - Catches a wrong OP conversion; exact variant equality.
///
/// Tags: [contract,network,boundary]
#[test]
fn test_convert_simulation_command_op() {
    // Given: SerdeSimulation::OP
    // When: converted to SimulationCommand
    // Then: equals SimulationCommand::Op
    assert_eq!(
        SimulationCommand::from(SerdeSimulation::OP),
        SimulationCommand::Op
    );
}

/// Test conversion of SerdeSimulation::DC to SimulationCommand
///
/// **Given** a SerdeSimulation::DC with source V1 and sweep parameters
/// **When** converted to SimulationCommand using From trait
/// **Then** result is SimulationCommand::Dc with matching parameters
///
/// **Characterization**
/// - Catches mis-mapped DC fields; exact source and sweep values.
///
/// Tags: [contract,network,numerical]
#[test]
fn test_convert_simulation_command_dc() {
    // Given: SerdeDC with sweep parameters
    let dc = SerdeDC::new("V1".to_string(), 0.0, 5.0, 1.0);
    // When: converted to SimulationCommand
    if let SimulationCommand::Dc(src, start, stop, step, _) =
        SimulationCommand::from(SerdeSimulation::DC(dc))
    {
        // Then: verify DC command parameters match
        assert_eq!(src.as_ref(), "V1");
        assert_eq!(start, 0.0);
        assert_eq!(stop, 5.0);
        assert_eq!(step, 1.0);
    } else {
        panic!("Expected DC command");
    }
}
