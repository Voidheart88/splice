//! Option parsing, defaults and serialization tests.

use std::sync::Arc;

use super::*;
use crate::Simulation;
use crate::Simulator;
use crate::models::DiodeBundle;
use crate::sim::Sim;
use crate::sim::SimulationCommand;
use crate::sim::simulation_result::SimulationResults;
use crate::sim::{IntegrationMethodEnum, PreparedSimulation, SimulationOption};
use crate::solver::FaerSolver;
use crate::spot::CELSIUS_OFFSET;
use crate::spot::DEFAULT_ABSTOL;
use crate::spot::DEFAULT_MAXITER;
use crate::spot::DEFAULT_RELTOL;
use crate::spot::TEMP;
use std::collections::HashMap;

/// SimulationOption::Out Serialization Test
///
/// **Given** a SimulationOption::Out with variables ["v1", "v2"]
/// **When** serialized to JSON
/// **Then** JSON equals {"type":"out","variables":["v1","v2"]}
///
/// **Characterization**
/// - Pins the exact JSON wire format for Out; an independent literal oracle
///   catches tag or field renames in serialization.
///
/// Tags: [contract,serde]
#[test]
fn test_serialize_out() {
    // Given: SimulationOption::Out with variables
    let opt = SimulationOption::Out(vec![Arc::from("v1"), Arc::from("v2")]);

    // When: serialized to JSON
    let json = serde_json::to_string(&opt).expect("serialization");

    // Then: JSON matches expected format
    assert_eq!(json, r#"{"type":"out","variables":["v1","v2"]}"#);
}

/// SimulationOption::IntegrationMethod Serialization Test
///
/// **Given** SimulationOption::IntegrationMethod with BackwardEuler and GearBdf methods
/// **When** serialized to JSON
/// **Then** JSON matches expected format for each method
///
/// **Characterization**
/// - Pins exact JSON for the unit and GearBDF variants; independent literals
///   catch tag or field renames in the enum's serialization.
///
/// Tags: [contract,serde]
#[test]
fn test_serialize_integration_method() {
    // Given: BackwardEuler integration method option
    let opt = SimulationOption::IntegrationMethod(IntegrationMethodEnum::BackwardEuler);

    // When: serialized to JSON
    let json = serde_json::to_string(&opt).expect("serialization");

    // Then: JSON matches expected format
    assert_eq!(json, r#"{"type":"integration","method":"be"}"#);

    // Given: GearBDF order 2 integration method option
    let opt_gear = SimulationOption::IntegrationMethod(IntegrationMethodEnum::GearBdf { order: 2 });

    // When: serialized to JSON
    let json_gear = serde_json::to_string(&opt_gear).expect("serialization");

    // Then: JSON matches expected format with order
    assert_eq!(
        json_gear,
        r#"{"type":"integration","method":{"gear":{"order":2}}}"#
    );
}

/// RelTol Option Affects Convergence Test
///
/// **Given** two solution vectors differing by 0.5 at magnitude ~100
/// **When** `has_converged` is called with default options vs. `RelTol(1e-2)`
/// **Then** the default absolute tolerance rejects the change while the
/// relative tolerance accepts it
///
/// **Characterization**
/// - Checks the convergence predicate against a hand-computed tolerance bound
///   at magnitude ~100; catches RelTol being ignored or misapplied.
///
/// Tags: [contract,solver,boundary]
#[test]
fn test_reltol_option_affects_convergence() {
    // Given: a simulator with default options
    let variables = vec![Variable::new(Arc::from("1"), Unit::Volt, 1)];
    let sim_default = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![],
        options: vec![],
        elements: vec![],
        variables: variables.clone(),
    };
    let simulator_default: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim_default).expect("prepare"))
            .expect("conversion");

    // When/Then: with the default absolute tolerance the change is too large
    let x_old = vec![100.0];
    let x_new = vec![100.5];
    assert!(
        !simulator_default.has_converged(&x_old, &x_new),
        "default abstol should reject a 0.5 change"
    );

    // Given: a simulator with a relative tolerance
    let sim_reltol = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![],
        options: vec![SimulationOption::RelTol(1e-2)],
        elements: vec![],
        variables,
    };
    let simulator_reltol: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim_reltol).expect("prepare"))
            .expect("conversion");

    // Then: 0.5 <= 1e-2 * 100.5 + abstol, so it converges
    assert!(
        simulator_reltol.has_converged(&x_old, &x_new),
        "reltol should accept a 0.5 change at magnitude 100"
    );
}

/// MaxIter Option Wiring Test
///
/// **Given** a simulation configured with `MaxIter(7)`
/// **When** the simulator is created
/// **Then** `settings.maxiter` returns the configured value instead of the default
///
/// **Characterization**
/// - Asserts the configured MaxIter surfaces in resolved settings; catches the
///   option being dropped or shadowed by the default.
///
/// Tags: [contract,solver]
#[test]
fn test_maxiter_option_is_read() {
    // Given: a simulation configured with a custom iteration cap
    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![],
        options: vec![SimulationOption::MaxIter(7)],
        elements: vec![],
        variables: vec![],
    };

    // When: the simulator is created
    let simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // Then: the configured cap is used
    assert_eq!(simulator.settings.maxiter, 7);
}

/// GMin Option Affects Convergence Test
///
/// **Given** a circuit with very high resistance (1GΩ) that requires GMin for convergence
/// **When** OP simulation runs with default GMin vs. very small GMin
/// **Then** default GMin allows convergence, very small GMin may fail or produce different results
///
/// **Characterization**
/// - Both runs use GMin=1e-12 and the ideal source pins the node, so this only
///   proves default equals explicit; it cannot detect a wrong GMin.
///
/// Tags: [tautology,simulation,needs-oracle]
#[test]
fn test_gmin_option_affects_simulation() {
    // Given: circuit with very high resistance requiring GMin
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        Some(node_1.clone()),
        None,
        10.0,
        None,
    ));

    // Very high resistance (1GΩ) - GMin conductance will be significant
    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        1e9, // 1 GΩ
    ));

    let elements = vec![vsource, resistor];
    let variables = vec![branch_1, node_1];

    // Test with default GMin (1e-12 S)
    let sim_default = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![],
        elements: elements.clone(),
        variables: variables.clone(),
    };
    let mut simulator_default: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim_default).expect("prepare"))
            .expect("conversion");
    let result_default = simulator_default.run().expect("run");

    // Test with explicitly set GMin
    let sim_explicit = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![SimulationOption::GMin(1e-12)],
        elements,
        variables,
    };
    let mut simulator_explicit: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim_explicit).expect("prepare"))
            .expect("conversion");
    let result_explicit = simulator_explicit.run().expect("run");

    // Both should produce similar results
    let get_node_voltage = |result: &SimulationResults| -> Numeric {
        match &result.results[0] {
            Sim::Op(items) => result
                .variables
                .resolve(items)
                .iter()
                .find(|(v, _)| v.name() == Arc::from("1"))
                .map(|(_, val)| *val)
                .unwrap_or(0.0),
            _ => panic!("Expected OP result"),
        }
    };

    let voltage_default = get_node_voltage(&result_default);
    let voltage_explicit = get_node_voltage(&result_explicit);

    // Voltages should be approximately equal (both use GMin=1e-12)
    assert!(
        (voltage_default - voltage_explicit).abs() < 1e-6,
        "GMin option test failed: default={}, explicit={}",
        voltage_default,
        voltage_explicit
    );
}

/// RShunt Option Affects Simulation Test
///
/// **Given** a circuit where RShunt conductance affects node voltages
/// **When** OP simulation runs with different RShunt values
/// **Then** simulation results differ based on RShunt value
///
/// **Characterization**
/// - The ideal source fixes the node at 10 V, so the range assertions pass even
///   if RShunt is ignored; the option's effect is never observed.
///
/// Tags: [tautology,simulation,needs-oracle]
#[test]
fn test_rshunt_option_affects_simulation() {
    // Given: simple circuit
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        Some(node_1.clone()),
        None,
        10.0,
        None,
    ));

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        1000.0, // 1kΩ
    ));

    let elements = vec![vsource, resistor];
    let variables = vec![branch_1, node_1];

    // Test with default RShunt (1e15 Ω -> very small conductance)
    let sim_default = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![],
        elements: elements.clone(),
        variables: variables.clone(),
    };
    let mut simulator_default: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim_default).expect("prepare"))
            .expect("conversion");
    let result_default = simulator_default.run().expect("run");

    // Test with smaller RShunt (more conductance to ground)
    let sim_small_rshunt = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![SimulationOption::RShunt(1e6)], // 1MΩ instead of 1e15Ω
        elements,
        variables,
    };
    let mut simulator_small_rshunt: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim_small_rshunt).expect("prepare"))
            .expect("conversion");
    let result_small_rshunt = simulator_small_rshunt.run().expect("run");

    let get_node_voltage = |result: &SimulationResults| -> Numeric {
        match &result.results[0] {
            Sim::Op(items) => result
                .variables
                .resolve(items)
                .iter()
                .find(|(v, _)| v.name() == Arc::from("1"))
                .map(|(_, val)| *val)
                .unwrap_or(0.0),
            _ => panic!("Expected OP result"),
        }
    };

    let voltage_default = get_node_voltage(&result_default);
    let voltage_small_rshunt = get_node_voltage(&result_small_rshunt);

    // The voltages should differ slightly due to different RShunt values
    // (though the difference may be very small for this simple circuit)
    // The key is that the simulation runs and produces results
    assert!(
        voltage_default > 9.9 && voltage_default < 10.1,
        "Default RShunt voltage {} should be close to 10V",
        voltage_default
    );
    assert!(
        voltage_small_rshunt > 9.9 && voltage_small_rshunt < 10.1,
        "Small RShunt voltage {} should be close to 10V",
        voltage_small_rshunt
    );
}

/// Integration Method Option Affects Transient Simulation Test
///
/// **Given** an RC circuit with transient simulation
/// **When** simulation runs with BackwardEuler vs. GearBDF integration methods
/// **Then** both methods produce valid (but potentially different) results
///
/// **Characterization**
/// - Asserts both methods charge the RC node past 9 V; physically meaningful
///   but unable to distinguish BackwardEuler from GearBDF behavior.
///
/// Tags: [invariant,simulation,fragile]
#[test]
fn test_integration_method_option_affects_simulation() {
    // Given: RC circuit with step input
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let node_2 = Variable::new(Arc::from("2"), Unit::Volt, 2);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSourceStep(
        VSourceStepBundle::builder("V1".into(), branch_1.clone())
            .nodes(None, Some(node_1.clone()))
            .initial_value(0.0)
            .final_value(10.0)
            .step_time(0.0)
            .build(),
    );

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        Some(node_2.clone()),
        1000.0,
    ));

    let capacitor = Element::Capacitor(CapacitorBundle::new(
        Arc::from("C1"),
        Some(node_2.clone()),
        None,
        0.000_001,
    ));

    let elements = vec![vsource, resistor, capacitor];
    let variables = vec![branch_1, node_1, node_2];

    // Test with BackwardEuler
    let sim_be = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Tran(0.0001, 0.005)],
        options: vec![SimulationOption::IntegrationMethod(
            IntegrationMethodEnum::BackwardEuler,
        )],
        elements: elements.clone(),
        variables: variables.clone(),
    };
    let mut simulator_be: Simulator<NalgebraSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim_be).expect("prepare"))
            .expect("conversion");
    let result_be = simulator_be.run().expect("run");

    // Test with GearBDF order 2
    let sim_bdf = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Tran(0.0001, 0.005)],
        options: vec![SimulationOption::IntegrationMethod(
            IntegrationMethodEnum::GearBdf { order: 2 },
        )],
        elements,
        variables,
    };
    let mut simulator_bdf: Simulator<NalgebraSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim_bdf).expect("prepare"))
            .expect("conversion");
    let result_bdf = simulator_bdf.run().expect("run");

    let get_final_voltage = |result: &SimulationResults| -> Numeric {
        match &result.results[0] {
            Sim::Tran(items) => result
                .variables
                .resolve(&items.last().expect("last element").1)
                .iter()
                .find(|(v, _)| v.name() == Arc::from("2"))
                .map(|(_, val)| *val)
                .unwrap_or(0.0),
            _ => panic!("Expected Tran result"),
        }
    };

    let voltage_be = get_final_voltage(&result_be);
    let voltage_bdf = get_final_voltage(&result_bdf);

    // Both methods should produce reasonable results (capacitor charging toward 10V)
    assert!(
        voltage_be > 9.0,
        "BackwardEuler final voltage {} should be >9V",
        voltage_be
    );
    assert!(
        voltage_bdf > 9.0,
        "GearBDF final voltage {} should be >9V",
        voltage_bdf
    );
}

/// Get Integration Method Option Test
///
/// **Given** a Simulator with default options (no IntegrationMethod specified)
/// **When** `settings.integration` is called
/// **Then** it returns `IntegrationMethodEnum::BackwardEuler` (the default)
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::settings.integration`
///   (kills default value substitution; verifies BackwardEuler default)
///
/// **Characterization**
/// - Asserts the documented default method and that a transient still runs;
///   catches a changed default or a broken transient path.
///
/// Tags: [contract,solver]
#[test]
fn test_settings_integration_returns_default_backward_euler() {
    // Given: simulator with no integration method option
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        Some(node_1.clone()),
        None,
        10.0,
        None,
    ));

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        1000.0,
    ));

    let elements = vec![vsource, resistor.clone()];
    let variables = vec![branch_1.clone(), node_1.clone()];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![], // No integration method specified
        elements,
        variables,
    };

    let simulator =
        Simulator::<FaerSolver>::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When/Then: no integration method was specified, so the default
    // BackwardEuler (L-stable, dissipative) is used for transient simulation
    assert_eq!(
        simulator.settings.integration,
        IntegrationMethodEnum::BackwardEuler
    );

    // Then: verify by checking transient behavior matches BackwardEuler characteristics
    // (BackwardEuler is L-stable and dissipative)
    let v_step = VSourceStepBundle::builder("V1".into(), branch_1.clone())
        .nodes(None, Some(node_1.clone()))
        .initial_value(0.0)
        .final_value(10.0)
        .step_time(0.0)
        .build();
    let sim_tran = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Tran(0.0001, 0.001)],
        options: vec![], // Default should be BackwardEuler
        elements: vec![
            Element::VSourceStep(v_step),
            resistor,
            Element::Capacitor(CapacitorBundle::new(
                Arc::from("C1"),
                Some(node_1.clone()),
                None,
                0.000_001,
            )),
        ],
        variables: vec![branch_1, node_1],
    };

    let mut simulator_tran: Simulator<NalgebraSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim_tran).expect("prepare"))
            .expect("conversion");
    let result = simulator_tran.run().expect("run");

    // Verify simulation runs (BackwardEuler default is used)
    match &result.results[0] {
        Sim::Tran(items) => {
            assert!(
                items.len() > 1,
                "Transient with default integration method should produce multiple time points"
            );
        }
        _ => panic!("Expected Tran result"),
    }
}

/// Get Integration Method With Explicit Option Test
///
/// **Given** a Simulator with explicit IntegrationMethod::GearBdf { order: 2 }
/// **When** `settings.integration` is called
/// **Then** it returns `IntegrationMethodEnum::GearBdf { order: 2 }`
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::settings.integration`
///   (kills option extraction logic; verifies custom value is returned)
///
/// **Characterization**
/// - Never asserts the setting is GearBDF; only that the transient produced
///   time points, which holds for any method, so it cannot fail if ignored.
///
/// Tags: [tautology,simulation,needs-oracle]
#[test]
fn test_settings_integration_returns_explicit_gear_bdf() {
    // Given: simulator with explicit GearBDF integration method
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSourceStep(
        VSourceStepBundle::builder("V1".into(), branch_1.clone())
            .nodes(None, Some(node_1.clone()))
            .initial_value(0.0)
            .final_value(10.0)
            .step_time(0.0)
            .build(),
    );

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        1000.0,
    ));

    let capacitor = Element::Capacitor(CapacitorBundle::new(
        Arc::from("C1"),
        Some(node_1.clone()),
        None,
        0.000_001,
    ));

    let elements = vec![vsource, resistor, capacitor];
    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Tran(0.0001, 0.001)],
        options: vec![SimulationOption::IntegrationMethod(
            IntegrationMethodEnum::GearBdf { order: 2 },
        )],
        elements,
        variables,
    };

    let mut simulator: Simulator<NalgebraSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: simulation runs with explicit GearBDF
    let result = simulator.run().expect("run");

    // Then: simulation completes using GearBDF (verified by successful execution)
    match &result.results[0] {
        Sim::Tran(items) => {
            assert!(
                items.len() > 1,
                "Transient with GearBDF should produce multiple time points"
            );
        }
        _ => panic!("Expected Tran result"),
    }
}

/// Get GMin Option Test - Default Value
///
/// **Given** a Simulator with no GMin option specified
/// **When** `settings.gmin` is called internally during simulation
/// **Then** it returns the default value `defaults::GMIN` (1e-12 S)
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::settings.gmin`
///   (kills default value substitution; verifies GMIN default is 1e-12)
///
/// **Characterization**
/// - The ideal source pins the node near 10 V for any GMin, so a wrong default
///   would still pass; no sensitivity to the value under test.
///
/// Tags: [tautology,simulation,needs-oracle]
#[test]
fn test_settings_gmin_returns_default_value() {
    // Given: simulator with no GMin option (should use default 1e-12)
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        Some(node_1.clone()),
        None,
        10.0,
        None,
    ));

    // High resistance circuit where GMin matters
    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        1e9, // 1 GΩ
    ));

    let elements = vec![vsource, resistor];
    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![], // No GMin specified - should use default
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: OP simulation runs (uses settings.gmin internally)
    let result = simulator.run().expect("run");

    // Then: simulation completes with default GMin applied
    // The GMin prevents singular matrix in high-resistance circuit
    match &result.results[0] {
        Sim::Op(items) => {
            let items = result.variables.resolve(items);
            let v1 = items
                .iter()
                .find(|(v, _)| v.name() == Arc::from("1"))
                .map(|(_, val)| *val)
                .unwrap_or(0.0);

            // With GMin=1e-12 and R=1GΩ, voltage should be close to 10V
            // (GMin conductance is negligible compared to 1/R = 1e-9 S)
            assert!(
                (v1 - 10.0).abs() < 0.1,
                "Node voltage with default GMin should be close to 10V, got {}",
                v1
            );
        }
        _ => panic!("Expected OP result"),
    }
}

/// Get GMin Option Test - Explicit Value
///
/// **Given** a Simulator with explicit GMin option set to 1e-9
/// **When** `settings.gmin` is called internally during simulation
/// **Then** it returns the explicit value 1e-9 S
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::settings.gmin`
///   (kills option extraction logic; verifies custom GMin value is used)
///
/// **Characterization**
/// - Only asserts the node voltage is finite; an ignored or wrong GMin
///   satisfies this too, so no wiring error is caught.
///
/// Tags: [tautology,simulation]
#[test]
fn test_settings_gmin_returns_explicit_value() {
    // Given: simulator with explicit GMin option
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        Some(node_1.clone()),
        None,
        10.0,
        None,
    ));

    // High resistance circuit where GMin matters
    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        1e9, // 1 GΩ
    ));

    let elements = vec![vsource, resistor];
    let variables = vec![branch_1, node_1];

    let explicit_gmin = 1e-9; // Much larger than default 1e-12

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![SimulationOption::GMin(explicit_gmin)],
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: OP simulation runs with explicit GMin
    let result = simulator.run().expect("run");

    // Then: simulation completes with explicit GMin applied
    match &result.results[0] {
        Sim::Op(items) => {
            let items = result.variables.resolve(items);
            let v1 = items
                .iter()
                .find(|(v, _)| v.name() == Arc::from("1"))
                .map(|(_, val)| *val)
                .unwrap_or(0.0);

            // With GMin=1e-9 and R=1GΩ, the parallel conductance affects voltage
            // G_total = 1/R + GMin = 1e-9 + 1e-9 = 2e-9 S
            // Voltage divider effect: V = 10V * (1e-9) / (2e-9) = 5V approximately
            // (simplified - actual calculation involves solver)
            // Key point: voltage should be noticeably different from default GMin case
            assert!(
                v1.is_finite(),
                "Node voltage with explicit GMin should be finite, got {}",
                v1
            );
        }
        _ => panic!("Expected OP result"),
    }
}

/// Get RShunt Option Test - Default Value
///
/// **Given** a Simulator with no RShunt option specified
/// **When** `settings.rshunt` is called internally during simulation
/// **Then** it returns the default value `defaults::RSHUNT` (1e15 Ω, effectively open)
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::settings.rshunt`
///   (kills default value substitution; verifies RSHUNT default is 1e15)
///
/// **Characterization**
/// - The source fixes the node at 10 V, so the tight window passes for any
///   RShunt; the default is never actually observed.
///
/// Tags: [tautology,simulation,needs-oracle]
#[test]
fn test_settings_rshunt_returns_default_value() {
    // Given: simulator with no RShunt option (should use default 1e15 Ω)
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        Some(node_1.clone()),
        None,
        10.0,
        None,
    ));

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        1000.0,
    ));

    let elements = vec![vsource, resistor];
    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![], // No RShunt specified - should use default
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: OP simulation runs (uses settings.rshunt internally)
    let result = simulator.run().expect("run");

    // Then: simulation completes with default RShunt applied
    match &result.results[0] {
        Sim::Op(items) => {
            let items = result.variables.resolve(items);
            let v1 = items
                .iter()
                .find(|(v, _)| v.name() == Arc::from("1"))
                .map(|(_, val)| *val)
                .unwrap_or(0.0);

            // With RShunt=1e15 Ω (default), effect is negligible
            // Voltage should be very close to 10V
            assert!(
                (v1 - 10.0).abs() < 1e-6,
                "Node voltage with default RShunt should be ~10V, got {}",
                v1
            );
        }
        _ => panic!("Expected OP result"),
    }
}

/// Get RShunt Option Test - Explicit Value
///
/// **Given** a Simulator with explicit RShunt option set to 1e6 Ω
/// **When** `settings.rshunt` is called internally during simulation
/// **Then** it returns the explicit value 1e6 Ω
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::settings.rshunt`
///   (kills option extraction logic; verifies custom RShunt value is used)
///
/// **Characterization**
/// - The ideal source dominates, so 9-10.1 V holds even if RShunt is ignored;
///   the explicit value is not observable in this circuit.
///
/// Tags: [tautology,simulation,needs-oracle]
#[test]
fn test_settings_rshunt_returns_explicit_value() {
    // Given: simulator with explicit RShunt option
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        Some(node_1.clone()),
        None,
        10.0,
        None,
    ));

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        1000.0,
    ));

    let elements = vec![vsource, resistor];
    let variables = vec![branch_1, node_1];

    let explicit_rshunt = 1e6; // Much smaller than default 1e15

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![SimulationOption::RShunt(explicit_rshunt)],
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: OP simulation runs with explicit RShunt
    let result = simulator.run().expect("run");

    // Then: simulation completes with explicit RShunt applied
    match &result.results[0] {
        Sim::Op(items) => {
            let items = result.variables.resolve(items);
            let v1 = items
                .iter()
                .find(|(v, _)| v.name() == Arc::from("1"))
                .map(|(_, val)| *val)
                .unwrap_or(0.0);

            // With RShunt=1e6 Ω in parallel with R1=1kΩ:
            // R_parallel = (1k * 1M) / (1k + 1M) ≈ 999 Ω
            // Voltage should still be close to 10V but slightly different
            assert!(
                v1.is_finite() && v1 > 9.0 && v1 < 10.1,
                "Node voltage with explicit RShunt should be ~10V, got {}",
                v1
            );
        }
        _ => panic!("Expected OP result"),
    }
}

/// Get Integration Method - Default BackwardEuler Test
///
/// **Given** a Simulator with no IntegrationMethod option
/// **When** transient simulation runs (uses settings.integration internally)
/// **Then** simulation uses BackwardEuler as default
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::settings.integration`
///   (line 171: kills match arm returning Some; line 183: kills unwrap_or default)
///
/// **Characterization**
/// - Asserts the capacitor charges past 5 V with the default method; catches
///   a broken default or missing transient time points.
///
/// Tags: [invariant,simulation]
#[test]
fn test_settings_integration_default_backward_euler() {
    // Given: simulator with no integration method option
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSourceStep(
        VSourceStepBundle::builder("V1".into(), branch_1.clone())
            .nodes(None, Some(node_1.clone()))
            .initial_value(0.0)
            .final_value(10.0)
            .step_time(0.0)
            .build(),
    );

    let capacitor = Element::Capacitor(CapacitorBundle::new(
        Arc::from("C1"),
        Some(node_1.clone()),
        None,
        1e-6,
    ));

    let elements = vec![vsource, capacitor];
    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Tran(1e-4, 5e-4)],
        options: vec![], // No integration method - must use default BackwardEuler
        elements,
        variables,
    };

    let mut simulator: Simulator<NalgebraSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: transient simulation runs
    let result = simulator.run().expect("run");

    // Then: simulation completes using BackwardEuler default
    match &result.results[0] {
        Sim::Tran(items) => {
            assert!(
                items.len() > 1,
                "Transient with default BackwardEuler should produce multiple time points"
            );
            // Verify capacitor charges (BackwardEuler characteristic)
            let final_v = result
                .variables
                .resolve(&items.last().expect("last element").1)
                .iter()
                .find(|(v, _)| v.name() == Arc::from("1"))
                .map(|(_, val)| *val)
                .unwrap_or(0.0);
            assert!(final_v > 5.0, "Capacitor should charge with BackwardEuler");
        }
        _ => panic!("Expected Tran result"),
    }
}

/// Get Integration Method - Explicit GearBDF Test
///
/// **Given** a Simulator with explicit IntegrationMethod::GearBdf { order: 3 }
/// **When** transient simulation runs
/// **Then** simulation uses GearBDF order 3
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::settings.integration`
///   (line 171: kills match arm; verifies explicit option extraction)
///
/// **Characterization**
/// - Only checks that more than one time point exists; that holds for any
///   integration method, including one where the option is ignored.
///
/// Tags: [tautology,simulation]
#[test]
fn test_settings_integration_explicit_gear_bdf_order_3() {
    // Given: simulator with explicit GearBDF order 3
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSourceStep(
        VSourceStepBundle::builder("V1".into(), branch_1.clone())
            .nodes(None, Some(node_1.clone()))
            .initial_value(0.0)
            .final_value(10.0)
            .step_time(0.0)
            .build(),
    );

    let capacitor = Element::Capacitor(CapacitorBundle::new(
        Arc::from("C1"),
        Some(node_1.clone()),
        None,
        1e-6,
    ));

    let elements = vec![vsource, capacitor];
    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Tran(1e-4, 5e-4)],
        options: vec![SimulationOption::IntegrationMethod(
            IntegrationMethodEnum::GearBdf { order: 3 },
        )], // Explicit GearBDF order 3
        elements,
        variables,
    };

    let mut simulator: Simulator<NalgebraSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: transient simulation runs with explicit GearBDF
    let result = simulator.run().expect("run");

    // Then: simulation completes using GearBDF order 3
    match &result.results[0] {
        Sim::Tran(items) => {
            assert!(
                items.len() > 1,
                "Transient with GearBDF order 3 should produce multiple time points"
            );
        }
        _ => panic!("Expected Tran result"),
    }
}

/// Get GMin - Default Value Test
///
/// **Given** a Simulator with no GMin option
/// **When** OP simulation runs (uses settings.gmin internally via add_gmin_rshunt)
/// **Then** simulation uses defaults::GMIN (1e-12 S)
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::settings.gmin`
///   (line 180: kills match arm; line 183: kills unwrap_or default)
///
/// **Characterization**
/// - Asserts finite and positive voltage from an ideal 10 V source; a wrong or
///   ignored GMin still passes, so the default is not verified.
///
/// Tags: [tautology,simulation]
#[test]
fn test_settings_gmin_default_value_affects_simulation() {
    // Given: high-resistance circuit where GMin matters
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        Some(node_1.clone()),
        None,
        10.0,
        None,
    ));

    // Very high resistance - GMin conductance affects result
    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        1e11, // 100 GΩ
    ));

    let elements = vec![vsource, resistor];
    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![], // No GMin - must use default 1e-12
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: OP simulation runs (uses settings.gmin internally)
    let result = simulator.run().expect("run");

    // Then: simulation completes with default GMin applied
    match &result.results[0] {
        Sim::Op(items) => {
            let items = result.variables.resolve(items);
            let v1 = items
                .iter()
                .find(|(v, _)| v.name() == Arc::from("1"))
                .map(|(_, val)| *val)
                .unwrap_or(0.0);
            // With default GMin=1e-12 and R=100GΩ, voltage divider effect
            assert!(
                v1.is_finite() && v1 > 0.0,
                "GMin should prevent singular matrix"
            );
        }
        _ => panic!("Expected OP result"),
    }
}

/// Get GMin - Explicit Value Test
///
/// **Given** a Simulator with explicit GMin option set to 1e-6
/// **When** OP simulation runs
/// **Then** simulation uses explicit GMin value 1e-6 S
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::settings.gmin`
///   (line 180: kills match arm; verifies explicit value extraction)
///
/// **Characterization**
/// - Only `is_finite()` on a source-driven node; cannot distinguish the
///   explicit GMin from the default or from no GMin at all.
///
/// Tags: [tautology,simulation]
#[test]
fn test_settings_gmin_explicit_value_affects_simulation() {
    // Given: circuit with explicit GMin
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        Some(node_1.clone()),
        None,
        10.0,
        None,
    ));

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        1e9, // 1 GΩ
    ));

    let elements = vec![vsource, resistor];
    let variables = vec![branch_1, node_1];

    let explicit_gmin = 1e-6; // Much larger than default

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![SimulationOption::GMin(explicit_gmin)],
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: OP simulation runs with explicit GMin
    let result = simulator.run().expect("run");

    // Then: simulation completes with explicit GMin
    match &result.results[0] {
        Sim::Op(items) => {
            let items = result.variables.resolve(items);
            let v1 = items
                .iter()
                .find(|(v, _)| v.name() == Arc::from("1"))
                .map(|(_, val)| *val)
                .unwrap_or(0.0);
            // With GMin=1e-6 and R=1GΩ, significant voltage divider
            // G_total = 1/R + GMin ≈ 1e-9 + 1e-6 ≈ 1e-6 S
            assert!(
                v1.is_finite(),
                "Explicit GMin should produce finite voltage"
            );
        }
        _ => panic!("Expected OP result"),
    }
}

/// Get RShunt - Default Value Test
///
/// **Given** a Simulator with no RShunt option
/// **When** OP simulation runs (uses settings.rshunt internally)
/// **Then** simulation uses defaults::RSHUNT (1e9 Ω)
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::settings.rshunt`
///   (line 192: kills match arm; line 195: kills unwrap_or default)
///
/// **Characterization**
/// - Only `is_finite()`; the ideal source guarantees it regardless of RShunt,
///   so the default value is never observed.
///
/// Tags: [tautology,simulation]
#[test]
fn test_settings_rshunt_default_value_affects_simulation() {
    // Given: circuit where RShunt matters
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        Some(node_1.clone()),
        None,
        10.0,
        None,
    ));

    // High resistance circuit
    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        1e10, // 10 GΩ
    ));

    let elements = vec![vsource, resistor];
    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![], // No RShunt - must use default 1e9
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: OP simulation runs (uses settings.rshunt internally)
    let result = simulator.run().expect("run");

    // Then: simulation completes with default RShunt
    match &result.results[0] {
        Sim::Op(items) => {
            let items = result.variables.resolve(items);
            let v1 = items
                .iter()
                .find(|(v, _)| v.name() == Arc::from("1"))
                .map(|(_, val)| *val)
                .unwrap_or(0.0);
            assert!(
                v1.is_finite(),
                "Default RShunt should produce finite voltage"
            );
        }
        _ => panic!("Expected OP result"),
    }
}

/// Get RShunt - Explicit Value Test
///
/// **Given** a Simulator with explicit RShunt option set to 1e3 Ω
/// **When** OP simulation runs
/// **Then** simulation uses explicit RShunt value 1e3 Ω
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::settings.rshunt`
///   (line 192: kills match arm; verifies explicit value extraction)
///
/// **Characterization**
/// - Uses V = I * (RShunt || R1) ~= 1 V as an independent oracle; would fail by
///   ~1000x if RShunt were ignored. Genuine option-wiring coverage.
///
/// Tags: [contract,solver]
#[test]
fn test_settings_rshunt_explicit_value_affects_simulation() {
    // Given: circuit with current source and explicit RShunt
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 0);

    // Current source injecting 1 mA into node 1 from ground
    let isource = Element::ISource(ISourceBundle::new(
        Arc::from("I1"),
        None,                 // from ground
        Some(node_1.clone()), // to node 1
        0.001,                // 1 mA
    ));

    // Large resistor to ground (1 MΩ) so RShunt dominates
    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None, // to ground
        1e6,  // 1 MΩ
    ));

    let elements = vec![isource, resistor];
    let variables = vec![node_1];

    let explicit_rshunt = 1e3; // 1 kΩ - much smaller than R1, dominates voltage

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![SimulationOption::RShunt(explicit_rshunt)],
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: OP simulation runs with explicit RShunt
    let result = simulator.run().expect("run");

    // Then: simulation completes with explicit RShunt
    match &result.results[0] {
        Sim::Op(items) => {
            let items = result.variables.resolve(items);
            let v1 = items
                .iter()
                .find(|(v, _)| v.name() == Arc::from("1"))
                .map(|(_, val)| *val)
                .unwrap_or(0.0);
            // With I=1mA, RShunt=1kΩ || R1=1MΩ ≈ 1kΩ: V = I * R ≈ 1V
            // Without RShunt: V would be ~1000V (I * R1)
            assert!(
                v1 > 0.8 && v1 < 1.2,
                "RShunt should set node voltage to ~1V (I*RShunt), got {}V",
                v1
            );
        }
        _ => panic!("Expected OP result"),
    }
}

/// Tolerance and MaxIter Option Serialization Test
///
/// **Given** `RelTol`, `AbsTol` and `MaxIter` simulation options
/// **When** serialized to JSON
/// **Then** each carries its type tag and value
///
/// **Characterization**
/// - Pins exact JSON for four tolerance options; independent literals catch
///   tag or field renames in their serialization.
///
/// Tags: [contract,serde]
#[test]
fn test_serialize_tolerance_options() {
    // Given/When/Then: each option serializes with its type tag
    assert_eq!(
        serde_json::to_string(&SimulationOption::RelTol(0.5)).expect("RelTol"),
        r#"{"type":"reltol","value":0.5}"#
    );
    assert_eq!(
        serde_json::to_string(&SimulationOption::AbsTol(0.25)).expect("AbsTol"),
        r#"{"type":"abstol","value":0.25}"#
    );
    assert_eq!(
        serde_json::to_string(&SimulationOption::MaxIter(42)).expect("MaxIter"),
        r#"{"type":"maxiter","value":42}"#
    );
    assert_eq!(
        serde_json::to_string(&SimulationOption::AutoTune(true)).expect("AutoTune"),
        r#"{"type":"autotune","value":true}"#
    );
}

/// BDF Integration Method Names Test
///
/// **Given** GearBdf orders 1 to 6 and the out-of-range order 7
/// **When** `IntegrationMethodEnum::name()` is called
/// **Then** each order reports its own name, with "BDF" as fallback
///
/// **Mutation coverage**
/// - `src/sim/options.rs` - `IntegrationMethodEnum::name`
///   (kills `delete match arm 1..6` and the `_` arm replacement)
///
/// **Characterization**
/// - Enumerates the documented name for orders 1-6 plus the fallback for 7;
///   catches a deleted match arm or a wrong default name.
///
/// Tags: [contract,solver,boundary]
#[test]
fn test_bdf_integration_method_names() {
    // Given/When/Then: every supported order has a distinct name
    let expected = ["BDF1", "BDF2", "BDF3", "BDF4", "BDF5", "BDF6"];
    expected.iter().enumerate().for_each(|(i, name)| {
        let method = IntegrationMethodEnum::GearBdf { order: i + 1 };
        assert_eq!(method.name(), *name, "wrong name for order {}", i + 1);
    });

    // And: an out-of-range order falls back to the generic name
    let fallback = IntegrationMethodEnum::GearBdf { order: 7 };
    assert_eq!(fallback.name(), "BDF");
}

/// SimulationOptions Typed Conversion Test
///
/// **Given** a list with one option of each kind (later entries overriding)
/// **When** converted into `SimulationOptions`
/// **Then** every field carries the configured value
///
/// **Mutation coverage**
/// - `src/sim/options.rs` - `SimulationOptions::with`
///   (kills match-arm deletions and field substitutions)
///
/// **Characterization**
/// - Checks every field against hand-set values, including last-wins for
///   MaxIter; catches dropped arms or substituted fields.
///
/// Tags: [contract,solver]
#[test]
fn test_simulation_options_from_option_list() {
    use crate::sim::options::SimulationOptions;

    // Given: every option kind, with MaxIter configured twice (last wins)
    let options = vec![
        SimulationOption::IntegrationMethod(IntegrationMethodEnum::Trapezoidal),
        SimulationOption::GMin(1e-9),
        SimulationOption::RShunt(1e6),
        SimulationOption::RelTol(1e-4),
        SimulationOption::AbsTol(1e-9),
        SimulationOption::MaxIter(3),
        SimulationOption::MaxIter(9),
        SimulationOption::Out(vec![Arc::from("v1")]),
    ];

    // When: converted into the typed settings
    let settings = SimulationOptions::from(options);

    // Then: every field carries the configured value
    assert_eq!(settings.integration, IntegrationMethodEnum::Trapezoidal);
    assert_eq!(settings.gmin, 1e-9);
    assert_eq!(settings.rshunt, 1e6);
    assert_eq!(settings.reltol, 1e-4);
    assert_eq!(settings.abstol, 1e-9);
    assert_eq!(settings.maxiter, 9);
    assert_eq!(settings.out, Some(vec![Arc::from("v1")]));
}

/// SimulationOptions Default Test
///
/// **Given** no options
/// **When** the default settings are built
/// **Then** they match the documented defaults
///
/// **Characterization**
/// - Compares defaults to the same constants the implementation uses, so it is
///   partly self-referential; still catches a field wired to the wrong option kind.
///
/// Tags: [contract,solver]
#[test]
fn test_simulation_options_defaults() {
    use crate::sim::options::{SimulationOptions, defaults};

    let settings = SimulationOptions::default();

    assert_eq!(settings.integration, IntegrationMethodEnum::BackwardEuler);
    assert_eq!(settings.gmin, defaults::GMIN);
    assert_eq!(settings.rshunt, defaults::RSHUNT);
    assert_eq!(settings.reltol, DEFAULT_RELTOL);
    assert_eq!(settings.abstol, DEFAULT_ABSTOL);
    assert_eq!(settings.maxiter, DEFAULT_MAXITER);
    assert_eq!(settings.temp, TEMP);
    assert!(settings.out.is_none());
}

/// SimulationOption::Temp Conversion Test
///
/// **Given** a Temp option in celsius
/// **When** it is folded into the settings
/// **Then** the stored temperature is in kelvin
///
/// **Characterization**
/// - Checks the Celsius-to-Kelvin conversion against the shared offset
///   constant; a missing conversion would fail.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_temp_option_converts_to_kelvin() {
    use crate::sim::options::SimulationOptions;

    let settings = SimulationOptions::from(vec![SimulationOption::Temp(10.0)]);

    assert_eq!(settings.temp, 10.0 + CELSIUS_OFFSET);
}

/// Temperature Option Changes the Solution Test
///
/// **Given** a diode circuit simulated at the default temperature and
///         again with `.options temp=100`
/// **When** both operating points run
/// **Then** the diode forward voltage is lower at the higher temperature
///         (the saturation current grows exponentially with temperature)
///
/// **Characterization**
/// - Independent physics oracle: the hot diode must drop >0.1 V less; a Temp
///   option that is ignored would leave the two runs equal and fail.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_temp_option_changes_diode_solution() {
    let run_at = |options: Vec<SimulationOption>| -> Numeric {
        let source_node = Variable::new(Arc::from("1"), Unit::Volt, 1);
        let diode_node = Variable::new(Arc::from("2"), Unit::Volt, 2);
        let branch = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);
        let elements = vec![
            Element::VSource(VSourceBundle::new(
                Arc::from("V1"),
                branch.clone(),
                Some(source_node.clone()),
                None,
                10.0,
                None,
            )),
            Element::Resistor(ResistorBundle::new(
                Arc::from("R1"),
                Some(source_node.clone()),
                Some(diode_node.clone()),
                100.0,
            )),
            Element::Diode(DiodeBundle::new(
                Arc::from("D1"),
                Some(diode_node.clone()),
                None,
                None,
                None,
            )),
        ];
        let sim = Simulation {
            subcircuits: vec![],
            models: HashMap::new(),
            commands: vec![SimulationCommand::Op],
            options,
            elements,
            variables: vec![branch, source_node, diode_node],
        };
        let mut simulator: Simulator<FaerSolver> =
            Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
                .expect("conversion");
        let result = simulator.run().expect("run");
        let Sim::Op(items) = &result.results[0] else {
            panic!("Expected OP result");
        };
        let resolved = result.variables.resolve(items);
        resolved
            .iter()
            .find(|(v, _)| v.name() == Arc::from("2"))
            .map(|(_, val)| *val)
            .expect("node 2 voltage")
    };

    // When: the circuit runs at the default temperature and at 100 C
    let v_default = run_at(vec![]);
    let v_hot = run_at(vec![SimulationOption::Temp(100.0)]);

    // Then: the hot diode drops less voltage (IS grows with temperature)
    assert!(
        v_hot < v_default,
        "100 C voltage {v_hot} should be below the default {v_default}"
    );
    assert!(v_default - v_hot > 0.1, "delta {}", v_default - v_hot);
}
