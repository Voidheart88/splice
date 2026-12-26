//! Matrix/rhs assembly and solver initialization tests

use std::sync::Arc;

use super::*;
use crate::models::DiodeBundle;
use crate::sim::PreparedSimulation;

/// Build Constant A Matrix - Has Non-Empty Entries Test
///
/// **Given** a circuit with resistors and voltage sources
/// **When** `build_constant_a_mat()` is called
/// **Then** the solver's matrix has non-zero entries stamped
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::build_constant_a_mat`
///   (kills function replacement with (); verifies matrix is populated)
///
/// **Characterization**
/// - Solves the assembled constant system and requires a non-trivial solution;
///   catches an empty or all-zero stamp. Weak oracle: a wrong non-zero stamp passes.
///
/// Tags: [invariant,simulation]
#[test]
fn test_build_constant_a_mat_has_entries() {
    // Given: simple resistor circuit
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

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: the constant part of the system is assembled
    let system = simulator.assemble_constant();

    // Then: matrix has been populated (verified by successful OP solve)
    let solution = simulator.solver.solve(&system).expect("solve");

    // Solution should have values (not all zeros due to circuit excitation)
    assert!(
        solution.iter().any(|&v| v.abs() > 1e-6),
        "Constant A matrix should produce non-trivial solution"
    );
}

/// Build Nonlinear A Matrix - Changes With Voltage Test
///
/// **Given** a circuit with a diode at two different operating points
/// **When** `build_nonlinear_a_mat()` is called for each voltage
/// **Then** the function executes without error (nonlinear stamps work)
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::build_nonlinear_a_mat`
///   (kills function replacement with (); verifies voltage-dependent stamps)
///
/// **Characterization**
/// - Despite the name, assembles one operating point and only asserts the
///   matrix is non-empty; never compares two voltages. Coupled to variable order.
///
/// Tags: [mirror,simulation,fragile]
#[test]
fn test_build_nonlinear_a_mat_changes_with_voltage() {
    // Given: diode circuit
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

    let diode = Element::Diode(DiodeBundle::new(
        Arc::from("D1"),
        Some(node_2.clone()),
        None,
        None,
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

    let simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: the operating-point system is assembled at a diode voltage
    // (This is called internally during Newton-Raphson iterations)
    let x = vec![0.0, 5.0, 0.6]; // Diode at ~0.6V forward bias
    let system = simulator.assemble_op(&x);
    assert!(!system.a().is_empty(), "nonlinear stamps should be present");

    // Then: function completes without error
    // The matrix is stamped (mutation would leave it empty)
    // We verify by checking the solver has entries (not panicking)

    // Note: Nonlinear matrices alone may not be solvable without
    // the constant matrix contributions, so we just verify execution
    // completes without panic.
}

/// Build AC A Matrix - Has Complex Entries Test
///
/// **Given** an RC circuit for AC analysis
/// **When** `build_ac_a_mat()` is called at a frequency
/// **Then** the complex matrix has non-zero entries
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::build_ac_a_mat`
///   (kills function replacement with (); verifies complex matrix population)
///
/// **Characterization**
/// - Requires a non-trivial complex AC solution; catches an empty complex matrix
///   but not a wrong capacitor or source stamp.
///
/// Tags: [invariant,simulation]
#[test]
fn test_build_ac_a_mat_has_complex_entries() {
    // Given: simple RC circuit
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let node_2 = Variable::new(Arc::from("2"), Unit::Volt, 2);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let vsource = Element::VSource(VSourceBundle::new(
        Arc::from("V1"),
        branch_1.clone(),
        None,
        Some(node_1.clone()),
        1.0,
        Some(1.0), // AC amplitude
    ));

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
        1e-6,
    ));

    let elements = vec![vsource, resistor, capacitor];
    let variables = vec![branch_1, node_1, node_2];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Ac(AcSweep::new(
            100.0,
            100.0,
            1,
            ACMode::Lin,
        ))],
        options: vec![],
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: the AC system is assembled at 100 Hz
    let freq = 100.0;
    let system = simulator.assemble_ac(freq);

    // Then: complex matrix has been populated (verified by AC solve)
    let solution = simulator.solver.solve_cplx(&system).expect("complex solve");

    // Solution should have non-zero complex values
    assert!(
        solution.iter().any(|&v| v.norm() > 1e-6),
        "AC A matrix should produce non-trivial complex solution"
    );
}

/// Build Time Variant A Matrix - Uses Integration Method Test
///
/// **Given** a capacitor circuit with different integration methods
/// **When** transient simulation runs with Trapezoidal vs BDF
/// **Then** both methods complete successfully (integration methods are used)
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::build_time_variant_a_mat`
/// - `src/sim/mod.rs` — `Simulator::build_time_variant_a_mat_trapezoidal`
///   (kills method-specific build functions; verifies successful execution)
///
/// **Characterization**
/// - Both integration methods must charge the RC node into (5, 10] V; catches a
///   broken transient path, not method-specific differences.
///
/// Tags: [invariant,simulation]
#[test]
fn test_build_time_variant_uses_integration_method() {
    // Given: capacitor circuit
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
        1e-6,
    ));

    let elements = vec![vsource, resistor, capacitor];
    let variables = vec![branch_1, node_1];

    // Test with Trapezoidal method
    let sim_trap = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Tran(1e-4, 5e-4)],
        options: vec![SimulationOption::IntegrationMethod(
            IntegrationMethodEnum::Trapezoidal,
        )],
        elements: elements.clone(),
        variables: variables.clone(),
    };
    let mut simulator_trap: Simulator<NalgebraSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim_trap).expect("prepare"))
            .expect("conversion");
    let result_trap = simulator_trap.run().expect("run");

    // Test with BDF method
    let sim_bdf = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Tran(1e-4, 5e-4)],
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

    // Extract final voltages
    let get_final_v = |result: &SimulationResults| -> Numeric {
        match &result.results[0] {
            Sim::Tran(items) => result
                .variables
                .resolve(&items.last().expect("last element").1)
                .iter()
                .find(|(v, _)| v.name() == Arc::from("1"))
                .map(|(_, val)| *val)
                .unwrap_or(0.0),
            _ => panic!("Expected Tran result"),
        }
    };

    let v_trap = get_final_v(&result_trap);
    let v_bdf = get_final_v(&result_bdf);

    // Then: both methods should produce valid results (capacitor charges toward 10V)
    // Note: For this simple circuit, both methods may converge to similar values
    // The key test is that both complete successfully using their respective methods
    assert!(
        v_trap > 5.0 && v_trap <= 10.0,
        "Trapezoidal should produce valid charging voltage: {}",
        v_trap
    );
    assert!(
        v_bdf > 5.0 && v_bdf <= 10.0,
        "BDF should produce valid charging voltage: {}",
        v_bdf
    );
}

// ============================================================================
// FINAL 8 MUTANTS - Targeting remaining missed mutants in src/sim/mod.rs
// ============================================================================

/// Init Solver - Matrix Initialization Test
///
/// **Given** a Simulator with elements
/// **When** run() is called (which calls init_solver internally)
/// **Then** solver matrices are initialized and simulation succeeds
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::init_solver`
///   (line 218: kills function body; verifies solver initialization)
///
/// **Characterization**
/// - Only asserts run() is Ok and never inspects the initialized matrices, so
///   any non-crashing implementation passes.
///
/// Tags: [tautology,simulation]
#[test]
fn test_init_solver_initializes_matrices() {
    // Given: simple circuit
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

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: run() is called (internally calls init_solver)
    let result = simulator.run();

    // Then: simulation succeeds (init_solver must have initialized matrices)
    assert!(
        result.is_ok(),
        "init_solver must initialize matrices for simulation to succeed"
    );
}

/// Add GMin RShunt - Zero Conductance Skip Test
///
/// **Given** a circuit with GMin=0 and RShunt=0
/// **When** add_gmin_rshunt() is called
/// **Then** it skips adding conductances (g_total <= 0.0 check)
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::add_gmin_rshunt`
///   (line 390: kills <= comparison; verifies zero conductance skip)
///
/// **Characterization**
/// - Asserts run() succeeds with GMin=RShunt=0; adding zero conductance would
///   also succeed, so the skip branch is not actually verified.
///
/// Tags: [tautology,simulation]
#[test]
fn test_add_gmin_rshunt_skips_when_both_zero() {
    // Given: circuit with both GMin and RShunt set to zero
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
        options: vec![SimulationOption::GMin(0.0), SimulationOption::RShunt(0.0)], // Both zero
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: OP simulation runs (add_gmin_rshunt called, should skip due to g_total <= 0)
    let result = simulator.run();

    // Then: simulation still succeeds (circuit is not floating, so no singularity)
    // The key is that add_gmin_rshunt correctly skips when g_total <= 0
    assert!(
        result.is_ok(),
        "add_gmin_rshunt should skip when g_total <= 0, simulation should succeed"
    );
}

/// Add GMIN RSHUNT - Modifies Matrix Diagonal Test
///
/// **Given** a circuit matrix before and after add_gmin_rshunt
/// **When** called with gmin=1e-12, rshunt=1e12
/// **Then** matrix diagonal entries are modified
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::add_gmin_rshunt`
///   (kills function replacement, arithmetic mutations; verifies diagonal modification)
///
/// **Characterization**
/// - Differential oracle: the solution must change when GMin/RShunt are added;
///   a no-op add_gmin_rshunt gives diff=0 and fails. The 1e-15 threshold is fragile.
///
/// Tags: [invariant,simulation,numerical]
#[test]
fn test_add_gmin_rshunt_modifies_matrix() {
    // Given: simple circuit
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

    let resistor = Element::Resistor(ResistorBundle::new(
        Arc::from("R1"),
        Some(node_1.clone()),
        Some(node_2.clone()),
        1000.0,
    ));

    let elements = vec![vsource, resistor];
    let variables = vec![branch_1, node_1, node_2];

    let sim = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![],
        elements,
        variables,
    };

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // Build matrix without GMIN/RSHUNT first (temporarily set to zero)
    let sim_no_gmin = Simulation {
        subcircuits: vec![],
        models: HashMap::new(),
        commands: vec![SimulationCommand::Op],
        options: vec![SimulationOption::GMin(0.0), SimulationOption::RShunt(0.0)],
        elements: vec![
            Element::VSource(VSourceBundle::new(
                Arc::from("V1"),
                Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0),
                None,
                Some(Variable::new(Arc::from("1"), Unit::Volt, 1)),
                10.0,
                None,
            )),
            Element::Resistor(ResistorBundle::new(
                Arc::from("R1"),
                Some(Variable::new(Arc::from("1"), Unit::Volt, 1)),
                Some(Variable::new(Arc::from("2"), Unit::Volt, 2)),
                1000.0,
            )),
        ],
        variables: vec![
            Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0),
            Variable::new(Arc::from("1"), Unit::Volt, 1),
            Variable::new(Arc::from("2"), Unit::Volt, 2),
        ],
    };
    let mut simulator_no_gmin: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim_no_gmin).expect("prepare"))
            .expect("conversion");
    let system_no_gmin = simulator_no_gmin.assemble_constant();
    let sol_no_gmin = simulator_no_gmin
        .solver
        .solve(&system_no_gmin)
        .expect("solve");

    // Now with default GMIN/RSHUNT
    let system = simulator.assemble_constant();
    let sol_with_gmin = simulator.solver.solve(&system).expect("solve");

    // Then: solutions should differ slightly due to GMIN/RSHUNT conductances
    let diff: Numeric = sol_no_gmin
        .iter()
        .zip(sol_with_gmin.iter())
        .map(|(&a, &b)| (a - b).abs())
        .sum();

    // GMIN is small but should still cause a detectable difference
    assert!(
        diff > 1e-15,
        "GMIN/RSHUNT should modify matrix (diff={})",
        diff
    );
}
