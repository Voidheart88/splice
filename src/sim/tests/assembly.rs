//! Matrix/rhs assembly and solver initialization tests

use crate::models::Elements;
use crate::solver::system::LinearSystem;
use std::sync::Arc;

use super::*;
use crate::models::{CapacitorBundle, DiodeBundle};
use crate::sim::PreparedSimulation;
use crate::sim::options::defaults;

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

    let sim = Simulation::new(
        vec![SimulationCommand::Op],
        vec![],
        Elements::from_elements(&elements),
        variables,
        vec![],
        HashMap::new(),
    );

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

    let sim = Simulation::new(
        vec![SimulationCommand::Op],
        vec![],
        Elements::from_elements(&elements),
        variables,
        vec![],
        HashMap::new(),
    );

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

    let sim = Simulation::new(
        vec![SimulationCommand::Ac(AcSweep::new(
            100.0,
            100.0,
            1,
            ACMode::Lin,
        ))],
        vec![],
        Elements::from_elements(&elements),
        variables,
        vec![],
        HashMap::new(),
    );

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
    let sim_trap = Simulation::new(
        vec![SimulationCommand::Tran(1e-4, 5e-4, false)],
        vec![SimulationOption::IntegrationMethod(
            IntegrationMethodEnum::Trapezoidal,
        )],
        Elements::from_elements(&elements),
        variables.clone(),
        vec![],
        HashMap::new(),
    );
    let mut simulator_trap: Simulator<NalgebraSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim_trap).expect("prepare"))
            .expect("conversion");
    let result_trap = simulator_trap.run().expect("run");

    // Test with BDF method
    let sim_bdf = Simulation::new(
        vec![SimulationCommand::Tran(1e-4, 5e-4, false)],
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

    let sim = Simulation::new(
        vec![SimulationCommand::Op],
        vec![],
        Elements::from_elements(&elements),
        variables,
        vec![],
        HashMap::new(),
    );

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

    let sim = Simulation::new(
        vec![SimulationCommand::Op],
        // Both zero
        vec![SimulationOption::GMin(0.0), SimulationOption::RShunt(0.0)],
        Elements::from_elements(&elements),
        variables,
        vec![],
        HashMap::new(),
    );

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

/// Add GMIN floating guard - shunts only floating nodes
///
/// **Given** a circuit with connected voltage rows and one floating row
/// **When** the constant system assembles with the default options
/// (RSHUNT off, GMIN = 1e-12 S)
/// **Then** the floating row carries exactly the GMIN guard, the connected
/// rows keep their exact element stamps and the solve pulls the floating
/// node to ground
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::add_gmin_floating_guard`
///   (kills function replacement, arithmetic mutations, filter removals)
///
/// **Characterization**
/// - Direct stamp inspection: node 3 hangs only on C1 (open in DC), so its
///   constant diagonal is zero and it gains `gmin`; nodes 1-2 are
///   connected through R1 and must not be touched.
///
/// Tags: [invariant,simulation,numerical]
#[test]
fn test_add_gmin_rshunt_shunts_only_floating_nodes() {
    // Given: R1 connects nodes 1-2; node 3 hangs only on C1 (open in DC)
    let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
    let node_2 = Variable::new(Arc::from("2"), Unit::Volt, 2);
    let node_3 = Variable::new(Arc::from("3"), Unit::Volt, 3);
    let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);

    let sim = Simulation::new(
        vec![SimulationCommand::Op],
        vec![],
        Elements::from_elements(&[
            Element::VSource(VSourceBundle::new(
                Arc::from("V1"),
                branch_1.clone(),
                None,
                Some(node_1.clone()),
                10.0,
                None,
            )),
            Element::Resistor(ResistorBundle::new(
                Arc::from("R1"),
                Some(node_1.clone()),
                Some(node_2.clone()),
                1000.0,
            )),
            Element::Capacitor(CapacitorBundle::new(
                Arc::from("C1"),
                Some(node_2.clone()),
                Some(node_3.clone()),
                1e-6,
            )),
        ]),
        vec![branch_1, node_1, node_2, node_3],
        vec![],
        HashMap::new(),
    );

    let mut simulator: Simulator<FaerSolver> =
        Simulator::try_from(PreparedSimulation::try_from(sim).expect("prepare"))
            .expect("conversion");

    // When: the constant system assembles with the default options
    // (RSHUNT off - ngspice-compatible default - GMIN guard active)
    let system = simulator.assemble_constant();

    // Then: the floating row (node 3) carries exactly the GMIN guard
    let g_guard = defaults::GMIN;
    assert!(
        system
            .a()
            .iter()
            .any(|&(r, c, v)| r == 3 && c == 3 && v == g_guard),
        "floating node must receive the GMIN guard"
    );

    // And: connected rows keep their exact element stamps (R1 gives 1e-3 S)
    assert!(
        !system
            .a()
            .iter()
            .any(|&(r, _, v)| (r == 1 || r == 2) && v == g_guard),
        "connected rows must not receive a shunt"
    );

    // And: the solve succeeds and pulls the floating node to ground
    let solution = simulator.solver.solve(&system).expect("solve");
    assert_eq!(solution[3], 0.0, "floating node must be pulled to ground");
}

/// Add RShunt - Every-Node Shunt Pin The ngspice Semantics
///
/// **Given** two copies of the same circuit - a 2 V source through a 1 kΩ
/// resistor, a 1 MΩ-probed node hanging off the source and a
/// capacitor-opened floating node - one with `RShunt(1e9)` stated and one
/// with RSHUNT off
/// **When** the constant and the AC base systems assemble
/// **Then** the position-wise diagonal delta is exactly 1/RShunt on every
/// voltage row - connected rows included, branch rows never - in both the
/// real and the complex system, and the probed node sits at
/// 2 V · 1e-6 S / (1e-6 S + 1e-9 S) = 1.998001998002, the value the
/// ngspice probe printed with 12 digits
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` — `Simulator::add_rshunt` / `add_ac_rshunt`
///   (filter removals, conductance arithmetic, early returns)
///
/// **Characterization**
/// - ngspice shunts *every* node unconditionally when RSHUNT is set
///   (probed 2026-12-29: `VIN in 0 2`, `RG in g 1meg`,
///   `.options rshunt=1e9` gives v(g) = 1.998001998002). The MOS corpus
///   harness states RSHUNT in both decks, so splice must reproduce this
///   to keep the corpus comparisons honest.
///
/// Tags: [invariant,simulation,numerical]
#[test]
fn test_add_rshunt_shunts_every_node_in_dc_and_ac() {
    // Given: V1 (2 V) - R1 (1k) - node 2; R2 (1 meg) from node 1 to the
    // probed node 4; C1 (1 µF) from node 2 to the DC-floating node 3.
    let build = |rshunt: Option<Numeric>| -> Simulator<FaerSolver> {
        let branch_1 = Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0);
        let node_1 = Variable::new(Arc::from("1"), Unit::Volt, 1);
        let node_2 = Variable::new(Arc::from("2"), Unit::Volt, 2);
        let node_3 = Variable::new(Arc::from("3"), Unit::Volt, 3);
        let node_4 = Variable::new(Arc::from("4"), Unit::Volt, 4);
        let elements = [
            Element::VSource(VSourceBundle::new(
                Arc::from("V1"),
                branch_1.clone(),
                Some(node_1.clone()),
                None,
                2.0,
                None,
            )),
            Element::Resistor(ResistorBundle::new(
                Arc::from("R1"),
                Some(node_1.clone()),
                Some(node_2.clone()),
                1000.0,
            )),
            Element::Resistor(ResistorBundle::new(
                Arc::from("R2"),
                Some(node_1.clone()),
                Some(node_4.clone()),
                1e6,
            )),
            Element::Capacitor(CapacitorBundle::new(
                Arc::from("C1"),
                Some(node_2.clone()),
                Some(node_3.clone()),
                1e-6,
            )),
        ];
        let options = rshunt
            .map(SimulationOption::RShunt)
            .into_iter()
            .collect::<Vec<_>>();
        let sim = Simulation::new(
            vec![SimulationCommand::Op],
            options,
            Elements::from_elements(&elements),
            vec![branch_1, node_1, node_2, node_3, node_4],
            vec![],
            HashMap::new(),
        );
        let prepared = PreparedSimulation::try_from(sim).expect("prepare");
        Simulator::try_from(prepared).expect("conversion")
    };

    let g_shunt = 1e-9;
    let mut shunted = build(Some(1e9));
    let plain = build(None);

    // When/Then: the DC diagonal delta is exactly 1/RShunt on every
    // voltage row (rows 1-4, connected or floating) and zero on the
    // branch row (row 0).
    let dc_diag = |system: &LinearSystem, row: usize| {
        system
            .a()
            .iter()
            .filter(|&&(r, c, _)| r == row && c == row)
            .map(|&(_, _, v)| v)
            .sum::<Numeric>()
    };
    (1..=4).for_each(|row| {
        let delta =
            dc_diag(&shunted.assemble_constant(), row) - dc_diag(&plain.assemble_constant(), row);
        assert!(
            (delta - g_shunt).abs() <= 1e-15,
            "DC shunt delta at voltage row {row}: expected {g_shunt}, got {delta}"
        );
    });
    let branch_delta =
        dc_diag(&shunted.assemble_constant(), 0) - dc_diag(&plain.assemble_constant(), 0);
    assert_eq!(branch_delta, 0.0, "branch rows must never be shunted");

    // And: the probed node sits at the ngspice value (node 4 is row 4).
    let system = shunted.assemble_constant();
    let solution = shunted.solver.solve(&system).expect("solve");
    let expected = 2.0 * 1e-6 / (1e-6 + g_shunt);
    assert!(
        (solution[4] - expected).abs() <= 1e-9 * expected.abs(),
        "probed node: expected {expected} (ngspice: 1.998001998002), got {}",
        solution[4]
    );

    // And: the AC base system carries the same real conductance on every
    // voltage diagonal (a resistor to ground is frequency-independent).
    let ac_diag_re = |system: &LinearSystem, row: usize| {
        system
            .cplx_a()
            .iter()
            .filter(|&&(r, c, _)| r == row && c == row)
            .map(|&(_, _, v)| v.re)
            .sum::<Numeric>()
    };
    (1..=4).for_each(|row| {
        let delta =
            ac_diag_re(&shunted.assemble_ac(1e3), row) - ac_diag_re(&plain.assemble_ac(1e3), row);
        assert!(
            (delta - g_shunt).abs() <= 1e-15,
            "AC shunt delta at voltage row {row}: expected {g_shunt}, got {delta}"
        );
    });
    let ac_branch_delta =
        ac_diag_re(&shunted.assemble_ac(1e3), 0) - ac_diag_re(&plain.assemble_ac(1e3), 0);
    assert_eq!(ac_branch_delta, 0.0, "branch rows must never be shunted");
}
