//! Operating point analysis and top-level simulator tests

use std::collections::HashMap;
use std::sync::Arc;

use super::*;

/// RSparse Solver OP Simulation Test
///
/// **Given** a simple circuit with a 10V voltage source and 10Ω resistor
/// **When** OP (operating point) simulation runs with RSparse solver
/// **Then** node voltage equals 10V and branch current equals -1A
#[test]
fn init_sim_rsparse() {
    // Given: circuit with 10V source and 10Ω resistor, OP command, RSparse solver
    let commands = vec![SimulationCommand::Op];
    let options = vec![];

    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        None,
        Some(node_1.clone()),
        10.0,
        None,
    ));

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        10.0,
    ));

    let elements = vec![vsource, resistor];

    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands,
        options,
        elements,
        variables,
    };

    let mut simulator: Simulator<RSparseSolver> = Simulator::try_from(sim).unwrap();

    // When: OP simulation runs
    let result = simulator.run().unwrap();

    let result = match result.results[0].clone() {
        Sim::Op(items) => items,
        Sim::Dc(_) => unreachable!("init_sim tests only run OP commands, should not get DC result"),
        Sim::Ac(_) => unreachable!("init_sim tests only run OP commands, should not get AC result"),
        Sim::Tran(_) => {
            unreachable!("init_sim tests only run OP commands, should not get Tran result")
        }
    };

    // Then: node voltage = 10V, branch current = -1A
    let branch_curr = result[0].clone();
    let branch_curr_exp = (Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0), -1.0);
    let node_vol = result[1].clone();
    let node_vol_exp = (Variable::new(Arc::from("1"), Unit::Volt, 1), 10.0);

    // Use approximate equality due to GMIN/RSHUNT conductances
    assert_eq!(branch_curr.0, branch_curr_exp.0);
    assert!(
        (branch_curr.1 - branch_curr_exp.1).abs() < 1e-6,
        "Branch current: expected {}, got {}",
        branch_curr_exp.1,
        branch_curr.1
    );
    assert_eq!(node_vol.0, node_vol_exp.0);
    assert!(
        (node_vol.1 - node_vol_exp.1).abs() < 1e-6,
        "Node voltage: expected {}, got {}",
        node_vol_exp.1,
        node_vol.1
    );
}

/// Faer Solver OP Simulation Test
///
/// **Given** a simple circuit with a 10V voltage source and 10Ω resistor
/// **When** OP (operating point) simulation runs with Faer solver
/// **Then** node voltage equals 10V and branch current equals -1A
#[test]
fn init_sim_faer() {
    // Given: circuit with 10V source and 10Ω resistor, OP command, Faer solver
    let commands = vec![SimulationCommand::Op];
    let options = vec![];

    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        None,
        Some(node_1.clone()),
        10.0,
        None,
    ));

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        10.0,
    ));

    let elements = vec![vsource, resistor];

    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands,
        options,
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).unwrap();

    // When: OP simulation runs
    let result = simulator.run().unwrap();

    let result = match result.results[0].clone() {
        Sim::Op(items) => items,
        Sim::Dc(_) => unreachable!("init_sim tests only run OP commands, should not get DC result"),
        Sim::Ac(_) => unreachable!("init_sim tests only run OP commands, should not get AC result"),
        Sim::Tran(_) => {
            unreachable!("init_sim tests only run OP commands, should not get Tran result")
        }
    };

    // Then: node voltage = 10V, branch current = -1A
    let branch_curr = result[0].clone();
    let branch_curr_exp = (Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0), -1.0);
    let node_vol = result[1].clone();
    let node_vol_exp = (Variable::new(Arc::from("1"), Unit::Volt, 1), 10.0);

    // Use approximate equality due to GMIN/RSHUNT conductances
    assert_eq!(branch_curr.0, branch_curr_exp.0);
    assert!(
        (branch_curr.1 - branch_curr_exp.1).abs() < 1e-6,
        "Branch current: expected {}, got {}",
        branch_curr_exp.1,
        branch_curr.1
    );
    assert_eq!(node_vol.0, node_vol_exp.0);
    assert!(
        (node_vol.1 - node_vol_exp.1).abs() < 1e-6,
        "Node voltage: expected {}, got {}",
        node_vol_exp.1,
        node_vol.1
    );
}

/// Nalgebra Solver OP Simulation Test
///
/// **Given** a simple circuit with a 10V voltage source and 10Ω resistor
/// **When** OP (operating point) simulation runs with Nalgebra solver
/// **Then** node voltage equals 10V and branch current equals -1A
#[test]
fn init_sim_nalgebra() {
    // Given: circuit with 10V source and 10Ω resistor, OP command, Nalgebra solver
    let commands = vec![SimulationCommand::Op];
    let options = vec![];

    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        None,
        Some(node_1.clone()),
        10.0,
        None,
    ));

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        10.0,
    ));

    let elements = vec![vsource, resistor];

    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands,
        options,
        elements,
        variables,
    };

    let mut simulator: Simulator<NalgebraSolver> = Simulator::try_from(sim).unwrap();

    // When: OP simulation runs
    let result = simulator.run().unwrap();

    let result = match result.results[0].clone() {
        Sim::Op(items) => items,
        Sim::Dc(_) => unreachable!("init_sim tests only run OP commands, should not get DC result"),
        Sim::Ac(_) => unreachable!("init_sim tests only run OP commands, should not get AC result"),
        Sim::Tran(_) => {
            unreachable!("init_sim tests only run OP commands, should not get Tran result")
        }
    };

    // Then: node voltage = 10V, branch current = -1A
    let branch_curr = result[0].clone();
    let branch_curr_exp = (Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0), -1.0);
    let node_vol = result[1].clone();
    let node_vol_exp = (Variable::new(Arc::from("1"), Unit::Volt, 1), 10.0);

    // Use approximate equality due to GMIN/RSHUNT conductances
    assert_eq!(branch_curr.0, branch_curr_exp.0);
    assert!(
        (branch_curr.1 - branch_curr_exp.1).abs() < 1e-6,
        "Branch current: expected {}, got {}",
        branch_curr_exp.1,
        branch_curr.1
    );
    assert_eq!(node_vol.0, node_vol_exp.0);
    assert!(
        (node_vol.1 - node_vol_exp.1).abs() < 1e-6,
        "Node voltage: expected {}, got {}",
        node_vol_exp.1,
        node_vol.1
    );
}

/// Sinusoidal Voltage Source OP Analysis Test
///
/// **Given** a circuit with a sinusoidal voltage source (DC offset 10V, amplitude 1V, frequency 1Hz) and 10Ω resistor
/// **When** OP (operating point) simulation runs with Faer solver
/// **Then** node voltage equals DC offset (10V) and branch current equals -1A
#[test]
fn test_vsource_sin_op() {
    // Given: sinusoidal source with DC offset=10V, amplitude=1V, freq=1Hz, and 10Ω resistor, OP command
    let commands = vec![SimulationCommand::Op];
    let options = vec![];

    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    // Create a sinusoidal voltage source with DC offset
    let vsource_sin = Element::VSourceSin(
        VSourceSinBundle::builder("V1".into(), branch_1.clone())
            .nodes(None, Some(node_1.clone()))
            .dc_offset(10.0)
            .amplitude(1.0)
            .frequency(1.0)
            .phase(0.0)
            .build(),
    );

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        10.0,
    ));

    let elements = vec![vsource_sin, resistor];
    let variables = vec![branch_1, node_1];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands,
        options,
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).unwrap();

    // When: OP simulation runs
    let result = simulator.run().unwrap();

    let op_results = match &result.results[0] {
        Sim::Op(results) => results,
        _ => panic!("Expected OP results"),
    };

    // Then: V = DC_offset = 10.0V, I = -1.0A (negative because flowing into source)
    let mut voltage = 0.0;
    let mut current = 0.0;

    op_results.iter().for_each(|(var, val)| {
        if var.name() == Arc::from("1") {
            voltage = *val;
        } else if var.name() == Arc::from("V1#branch") {
            current = *val;
        }
    });

    let expected_voltage = 10.0;
    let expected_current = -1.0; // Negative because current flows into voltage source

    let vol_diff = (voltage - expected_voltage).abs();
    let curr_diff = (current - expected_current).abs();

    assert!(
        vol_diff < 1e-6,
        "Voltage test failed: V_measured={}V, V_expected={}V, diff={}V",
        voltage,
        expected_voltage,
        vol_diff
    );

    assert!(
        curr_diff < 1e-6,
        "Current test failed: I_measured={}A, I_expected={}A, diff={}A",
        current,
        expected_current,
        curr_diff
    );
}

/// Assign a measured variable value to the matching probe.
/// Circuit Without Nonlinear Elements Test
///
/// **Given** a purely linear circuit (resistors and voltage sources only)
/// **When** OP simulation runs
/// **Then** simulation converges without needing Newton-Raphson iterations
#[test]
fn test_linear_circuit_without_nonlinear_elements() {
    // Given: linear circuit with only resistors and voltage sources
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let node_2 = Variable::new(Arc::from("2"), Unit::Volt, 2);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        None,
        Some(node_1.clone()),
        10.0,
        None,
    ));

    let r1 = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        Some(node_2.clone()),
        1000.0,
    ));

    let r2 = Element::Resistor(ResistorBundle::new(
        Arc::from("R2"),
        Some(node_2.clone()),
        None,
        1000.0,
    ));

    let elements = vec![vsource, r1, r2];
    let variables = vec![branch_1, node_1, node_2];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![],
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).unwrap();

    // When: OP simulation runs
    let result = simulator.run().unwrap();

    // Then: simulation converges (no panic) and produces valid results
    match &result.results[0] {
        Sim::Op(items) => {
            // Verify voltage divider: V2 should be ~5V
            let v2 = items
                .iter()
                .find(|(v, _)| v.name() == Arc::from("2"))
                .map(|(_, val)| *val)
                .unwrap_or(0.0);
            assert!(
                (v2 - 5.0).abs() < 0.1,
                "Voltage divider output {} should be close to 5V",
                v2
            );
        }
        _ => panic!("Expected OP result"),
    }
}

/// Initial Guess Generation for Diode Circuit Test
///
/// **Given** a circuit with diode (nonlinear element)
/// **When** OP simulation runs
/// **Then** initial guess is generated and simulation converges
///
/// FIXME: Test fails to converge after DiodeOptions refactoring (IS changed from Option<Numeric>
/// to 1e-14). Test circuits designed for original IS=None behavior, causing Newton-Raphson
/// non-convergence with default IS=1e-14 and test component values.
#[test]
#[ignore = "DiodeOptions refactoring: IS changed from Option<Numeric> to 1e-14; test circuits designed for IS=None behavior"]
fn test_initial_guess_diode_circuit() {
    // Given: circuit with diode and series resistor
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let node_2 = Variable::new(Arc::from("2"), Unit::Volt, 2);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        None,
        Some(node_1.clone()),
        5.0,
        None,
    ));

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        Some(node_2.clone()),
        1000.0, // 1kΩ series resistor
    ));

    // Diode (nonlinear element requiring initial guess)
    let diode = Element::Diode(crate::models::DiodeBundle::new(
        Arc::from("D1"),
        Some(node_2.clone()),
        None,
        None, // Use default diode options
        None, // model_name
    ));

    let elements = vec![vsource, resistor, diode];
    let variables = vec![branch_1, node_1, node_2];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![],
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).unwrap();

    // When: OP simulation runs (uses initial guess for diode)
    let result = simulator.run().unwrap();

    // Then: simulation converges
    match &result.results[0] {
        Sim::Op(items) => {
            // Diode should be forward biased, voltage at node 2 ~0.6-0.7V
            let v2 = items
                .iter()
                .find(|(v, _)| v.name() == Arc::from("2"))
                .map(|(_, val)| *val)
                .unwrap_or(0.0);

            assert!(
                v2 > 0.5 && v2 < 1.0,
                "Diode forward voltage {} should be ~0.6-0.7V",
                v2
            );
        }
        _ => panic!("Expected OP result"),
    }
}

/// Convergence Detection Test
///
/// **Given** a circuit that should converge
/// **When** OP simulation runs
/// **Then** has_converged returns true and simulation completes
#[test]
fn test_convergence_detection() {
    // Given: simple convergent circuit
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        None,
        Some(node_1.clone()),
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
        options: vec![],
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).unwrap();

    // When: OP simulation runs
    let result = simulator.run();

    // Then: simulation converges (Ok result)
    assert!(
        result.is_ok(),
        "Convergence test failed: simulation should converge"
    );
}

/// Find Op - Linear Circuit Path Test (tests the ! in !has_nonlinear_elements)
///
/// **Given** a linear circuit (only resistors and voltage sources)
/// **When** find_op() is called (via run_op)
/// **Then** it takes the linear path (!has_nonlinear_elements = true)
/// and solves directly without Newton-Raphson
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::find_op`
///   (line 277: kills the ! negation; verifies linear circuit path)
#[test]
fn test_find_op_linear_circuit_takes_direct_solve_path() {
    // Given: purely linear circuit (no diodes, BJTs, etc.)
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let node_2 = Variable::new(Arc::from("2"), Unit::Volt, 2);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        None,
        Some(node_1.clone()),
        10.0,
        None,
    ));

    let r1 = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        Some(node_2.clone()),
        1000.0,
    ));

    let r2 = Element::Resistor(ResistorBundle::new(
        Arc::from("R2"),
        Some(node_2.clone()),
        None,
        1000.0,
    ));

    let elements = vec![vsource, r1, r2];
    let variables = vec![branch_1, node_1, node_2];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![],
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).unwrap();

    // When: OP simulation runs (find_op takes linear path due to !)
    let result = simulator.run().unwrap();

    // Then: linear circuit solves directly (no Newton iterations needed)
    match &result.results[0] {
        Sim::Op(items) => {
            // Voltage divider: V2 = V1 * R2/(R1+R2) = 10 * 0.5 = 5V
            let v2 = items
                .iter()
                .find(|(v, _)| v.name() == Arc::from("2"))
                .map(|(_, val)| *val)
                .unwrap_or(0.0);
            assert!(
                (v2 - 5.0).abs() < 0.1,
                "Linear circuit should solve to voltage divider value, got {}V",
                v2
            );
        }
        _ => panic!("Expected OP result"),
    }
}

/// Find Op - Nonlinear Circuit Path Test
///
/// **Given** a nonlinear circuit (with diode)
/// **When** find_op() is called
/// **Then** it takes the nonlinear path (Newton-Raphson with Armijo)
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::find_op`
///   (line 277: kills the ! negation; verifies nonlinear circuit requires Newton)
///
/// FIXME: Test fails to converge after DiodeOptions refactoring (IS changed from Option<Numeric>
/// to 1e-14). Test circuits designed for original IS=None behavior, causing Newton-Raphson
/// non-convergence with default IS=1e-14 and nonlinear circuit component values.
#[test]
#[ignore = "DiodeOptions refactoring: IS changed from Option<Numeric> to 1e-14; test circuits designed for IS=None behavior"]
fn test_find_op_nonlinear_circuit_takes_newton_path() {
    // Given: nonlinear circuit with diode
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let node_2 = Variable::new(Arc::from("2"), Unit::Volt, 2);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        None,
        Some(node_1.clone()),
        5.0,
        None,
    ));

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        Some(node_2.clone()),
        1000.0,
    ));

    let diode = Element::Diode(crate::models::DiodeBundle::new(
        Arc::from("D1"),
        Some(node_2.clone()),
        None,
        None, // Use default diode options
        None, // model_name
    ));

    let elements = vec![vsource, resistor, diode];
    let variables = vec![branch_1, node_1, node_2];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![],
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).unwrap();

    // When: OP simulation runs (find_op takes nonlinear Newton path)
    let result = simulator.run().unwrap();

    // Then: nonlinear circuit solves via Newton-Raphson
    match &result.results[0] {
        Sim::Op(items) => {
            // Diode forward voltage ~0.6-0.7V
            let v2 = items
                .iter()
                .find(|(v, _)| v.name() == Arc::from("2"))
                .map(|(_, val)| *val)
                .unwrap_or(0.0);
            assert!(
                v2 > 0.5 && v2 < 1.0,
                "Nonlinear circuit should solve to diode forward voltage, got {}V",
                v2
            );
        }
        _ => panic!("Expected OP result"),
    }
}

/// Has Nonlinear Elements - Detection Test
///
/// **Given** circuits with and without nonlinear elements
/// **When** `has_nonlinear_elements()` is called
/// **Then** it correctly identifies presence of nonlinear elements
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::has_nonlinear_elements`
///   (kills true/false return mutations; verifies correct detection)
#[test]
fn test_has_nonlinear_elements_detection() {
    // Given: linear circuit (resistors only)
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        None,
        Some(node_1.clone()),
        10.0,
        None,
    ));

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        None,
        1000.0,
    ));

    let linear_sim = Simulation {
        subcircuits: vec![],
        commands: vec![SimulationCommand::Op],
        options: vec![],
        elements: vec![vsource, resistor],
        variables: vec![branch_1, node_1],
        models: HashMap::new(),
    };
    let linear_simulator: Simulator<FaerSolver> = Simulator::try_from(linear_sim).unwrap();

    // When: has_nonlinear_elements is called on linear circuit
    // Then: should return false
    assert!(
        !linear_simulator.has_nonlinear_elements(),
        "Resistor circuit should not have nonlinear elements"
    );

    // Given: nonlinear circuit (with diode)
    let node_2 = Variable::new(Arc::from("2"), Unit::Volt, 2);
    let branch_2 = Variable::new(Arc::from("V2#branch"), Unit::Ampere, 0);

    let vsource2 = Element::VSource(VSourceBundle::new(
        Arc::from("V2"),
        branch_2.clone(),
        None,
        Some(node_2.clone()),
        5.0,
        None,
    ));

    let diode = Element::Diode(crate::models::DiodeBundle::new(
        Arc::from("D1"),
        Some(node_2.clone()),
        None,
        None,
        None, // model_name
    ));

    let nonlinear_sim = Simulation {
        subcircuits: vec![],
        commands: vec![SimulationCommand::Op],
        options: vec![],
        elements: vec![vsource2, diode],
        variables: vec![branch_2, node_2],
        models: HashMap::new(),
    };
    let nonlinear_simulator: Simulator<FaerSolver> = Simulator::try_from(nonlinear_sim).unwrap();

    // When: has_nonlinear_elements is called on nonlinear circuit
    // Then: should return true
    assert!(
        nonlinear_simulator.has_nonlinear_elements(),
        "Diode circuit should have nonlinear elements"
    );
}

/// Add Var Name - Preserves Variable Association Test
///
/// **Given** a solution vector and variable list
/// **When** `add_var_name()` is called
/// **Then** each value is correctly paired with its variable
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::add_var_name`
///   (kills vec![] return, wrong pairing; verifies correct zip operation)
#[test]
fn test_add_var_name_preserves_association() {
    // Given: variables and solution
    let node_1 = Variable::new(Arc::from("V1"), Unit::Volt, 1);
    let node_2 = Variable::new(Arc::from("V2"), Unit::Volt, 2);
    let branch = Variable::new(Arc::from("I1"), Unit::Ampere, 0);

    let variables = vec![branch.clone(), node_1.clone(), node_2.clone()];
    let solution = vec![1.0, 2.0, 3.0];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![],
        elements: vec![],
        variables,
    };

    let simulator: Simulator<FaerSolver> = Simulator::try_from(sim).unwrap();

    // When: add_var_name is called
    let result = simulator.add_var_name(solution);

    // Then: correct pairing
    assert_eq!(result.len(), 3, "Should have 3 variable-value pairs");
    assert_eq!(result[0].0, branch, "First pair should be branch variable");
    assert_eq!(result[0].1, 1.0, "First value should be 1.0");
    assert_eq!(result[1].0, node_1, "Second pair should be node_1");
    assert_eq!(result[1].1, 2.0, "Second value should be 2.0");
    assert_eq!(result[2].0, node_2, "Third pair should be node_2");
    assert_eq!(result[2].1, 3.0, "Third value should be 3.0");
}

/// Has Converged - Correctly Detects Convergence Test
///
/// **Given** two solution vectors with known difference
/// **When** `has_converged()` is called with tolerance
/// **Then** it correctly reports convergence based on tolerance
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::has_converged`
///   (kills true/false return, comparison operator mutations; verifies tolerance check)
#[test]
fn test_has_converged_correctly_detects() {
    // Given: simulator and two solution vectors
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        None,
        Some(node_1.clone()),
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
        options: vec![
            SimulationOption::AbsTol(1e-6),
            SimulationOption::RelTol(0.0),
        ],
        elements,
        variables,
    };

    let simulator: Simulator<FaerSolver> = Simulator::try_from(sim).unwrap();

    // Test case 1: vectors are identical (should converge)
    let x1 = vec![1.0, 2.0];
    let x2 = vec![1.0, 2.0];

    assert!(
        simulator.has_converged(&x1, &x2),
        "Identical vectors should converge"
    );

    // Test case 2: vectors differ by less than tolerance (should converge)
    let x3 = vec![1.0, 2.0];
    let x4 = vec![1.0 + 1e-7, 2.0 + 1e-7];

    assert!(
        simulator.has_converged(&x3, &x4),
        "Small difference should converge"
    );

    // Test case 3: vectors differ by more than tolerance (should not converge)
    let x5 = vec![1.0, 2.0];
    let x6 = vec![1.0 + 1e-5, 2.0 + 1e-5];

    assert!(
        !simulator.has_converged(&x5, &x6),
        "Large difference should not converge"
    );
}

/// Node Voltage - Handles Ground Correctly Test
///
/// **Given** a node variable that may be None (ground)
/// **When** `node_voltage()` is called
/// **Then** it returns 0.0 for None, actual voltage for Some
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::node_voltage`
///   (kills Default::default() return, map_or logic; verifies ground handling)
#[test]
fn test_node_voltage_handles_ground() {
    // Given: solution vector
    let x_vec = vec![0.0, 5.0, 10.0];

    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);

    // When: node_voltage is called with Some node
    let v1 = Simulator::<FaerSolver>::node_voltage(Some(&node_1), &x_vec);

    // Then: returns correct voltage
    assert_eq!(v1, 5.0, "Node 1 voltage should be 5.0");

    // When: node_voltage is called with None (ground)
    let v_ground = Simulator::<FaerSolver>::node_voltage(None, &x_vec);

    // Then: returns 0.0
    assert_eq!(v_ground, 0.0, "Ground voltage should be 0.0");
}

/// Is VSource With Name - Correct Matching Test
///
/// **Given** elements including a VSource with specific name
/// **When** `is_vsource_with_name()` is called
/// **Then** it correctly identifies the matching VSource
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `is_vsource_with_name`
///   (kills true/false return, == mutation; verifies name matching)
#[test]
fn test_is_vsource_with_name_matching() {
    // Given: VSource element
    let branch = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);
    let node = Variable::new(Arc::from("1"), Unit::Volt, 1);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch,
        None,
        Some(node),
        10.0,
        None,
    ));

    // When: checking with matching name
    assert!(
        is_vsource_with_name(&vsource, &Arc::from("V1")),
        "Should match V1"
    );

    // When: checking with non-matching name
    assert!(
        !is_vsource_with_name(&vsource, &Arc::from("V2")),
        "Should not match V2"
    );

    // When: checking non-VSource element
    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(Variable::new(Arc::from("1"), Unit::Volt, 1)),
        None,
        1000.0,
    ));

    assert!(
        !is_vsource_with_name(&resistor, &Arc::from("V1")),
        "Resistor should not match VSource name"
    );
}

/// Get VSource Value - Extracts Value Test
///
/// **Given** a VSource element with known value
/// **When** `get_vsource_value()` is called
/// **Then** it returns Some(value) for VSource, None for others
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `get_vsource_value`
///   (kills None return, Some mutation; verifies value extraction)
#[test]
fn test_get_vsource_value_extracts() {
    // Given: VSource with value 12.5V
    let branch = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);
    let node = Variable::new(Arc::from("1"), Unit::Volt, 1);

    let mut vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch,
        None,
        Some(node),
        12.5,
        None,
    ));

    // When: get_vsource_value is called on VSource
    let value = get_vsource_value(&mut vsource);

    // Then: returns Some(12.5)
    assert_eq!(value, Some(12.5), "Should extract VSource value");

    // When: called on non-VSource
    let mut resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(Variable::new(Arc::from("1"), Unit::Volt, 1)),
        None,
        1000.0,
    ));

    let value_resistor = get_vsource_value(&mut resistor);
    assert_eq!(value_resistor, None, "Should return None for non-VSource");
}
