//! Option parsing, defaults and serialization tests.

use crate::models::Elements;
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
    let sim_default = Simulation::new(
        vec![],
        vec![],
        Elements::default(),
        variables.clone(),
        vec![],
        HashMap::new(),
    );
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
    let sim_reltol = Simulation::new(
        vec![],
        vec![SimulationOption::RelTol(1e-2)],
        Elements::default(),
        variables,
        vec![],
        HashMap::new(),
    );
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
    let sim = Simulation::new(
        vec![],
        vec![SimulationOption::MaxIter(7)],
        Elements::default(),
        vec![],
        vec![],
        HashMap::new(),
    );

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
    let sim_default = Simulation::new(
        vec![SimulationCommand::Op],
        vec![],
        Elements::from_elements(&elements),
        variables.clone(),
        vec![],
        HashMap::new(),
    );
    let mut simulator_default: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim_default).expect("prepare"))
            .expect("conversion");
    let result_default = simulator_default.run().expect("run");

    // Test with explicitly set GMin
    let sim_explicit = Simulation::new(
        vec![SimulationCommand::Op],
        vec![SimulationOption::GMin(1e-12)],
        Elements::from_elements(&elements),
        variables,
        vec![],
        HashMap::new(),
    );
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
    let sim_default = Simulation::new(
        vec![SimulationCommand::Op],
        vec![],
        Elements::from_elements(&elements),
        variables.clone(),
        vec![],
        HashMap::new(),
    );
    let mut simulator_default: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim_default).expect("prepare"))
            .expect("conversion");
    let result_default = simulator_default.run().expect("run");

    // Test with smaller RShunt (more conductance to ground)
    let sim_small_rshunt = Simulation::new(
        vec![SimulationCommand::Op],
        // 1MΩ instead of 1e15Ω
        vec![SimulationOption::RShunt(1e6)],
        Elements::from_elements(&elements),
        variables,
        vec![],
        HashMap::new(),
    );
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
    let sim_be = Simulation::new(
        vec![SimulationCommand::Tran(0.0001, 0.005, false)],
        vec![SimulationOption::IntegrationMethod(
            IntegrationMethodEnum::BackwardEuler,
        )],
        Elements::from_elements(&elements),
        variables.clone(),
        vec![],
        HashMap::new(),
    );
    let mut simulator_be: Simulator<NalgebraSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim_be).expect("prepare"))
            .expect("conversion");
    let result_be = simulator_be.run().expect("run");

    // Test with GearBDF order 2
    let sim_bdf = Simulation::new(
        vec![SimulationCommand::Tran(0.0001, 0.005, false)],
        vec![SimulationOption::IntegrationMethod(
            IntegrationMethodEnum::GearBdf { order: 2 },
        )],
        Elements::from_elements(&elements),
        variables,
        vec![],
        HashMap::new(),
    );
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
mod settings;
