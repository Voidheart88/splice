//! Allocation tests for the simulation hot loop.
//!
//! A counting global allocator records heap allocations **per thread** (the
//! test harness runs tests in parallel, so a shared counter would be racy).
//! The hot paths must not allocate once their buffers are warm.

// `unsafe` is required by the counting allocator's `unsafe impl GlobalAlloc`.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use crate::models::mosfet::Mos0Bundle;
use crate::sim::Simulator;
use crate::sim::integration::CompanionCoeffs;
use crate::sim::options::IntegrationMethodEnum;
use crate::solver::SolverError;
use crate::solver::{LinearSystem, Solver};
use crate::spot::ComplexNumeric;
use crate::spot::Numeric;
use crate::spot::UT;

thread_local! {
    /// Allocations made by the current thread.
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
    /// Bytes allocated by the current thread.
    static ALLOCATED_BYTES: Cell<usize> = const { Cell::new(0) };
}

/// Global allocator that counts allocations per thread.
struct CountingAllocator;

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.with(|count| count.set(count.get() + 1));
        ALLOCATED_BYTES.with(|bytes| bytes.set(bytes.get() + layout.size()));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// Allocation measurements of one code region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllocationStats {
    /// Number of allocations.
    pub(crate) count: usize,
    /// Total bytes allocated.
    pub(crate) bytes: usize,
}

/// Current per-thread allocation counters.
fn allocation_stats() -> AllocationStats {
    AllocationStats {
        count: ALLOCATIONS.with(Cell::get),
        bytes: ALLOCATED_BYTES.with(Cell::get),
    }
}

/// Runs `f` and returns how many allocations (and bytes) it made on this thread.
pub fn measure_allocations(f: impl FnOnce()) -> AllocationStats {
    let before = allocation_stats();
    f();
    let after = allocation_stats();
    AllocationStats {
        count: after.count - before.count,
        bytes: after.bytes - before.bytes,
    }
}

/// No-allocation assertion helper.
fn assert_no_allocations(stats: AllocationStats) {
    assert_eq!(
        stats,
        AllocationStats { count: 0, bytes: 0 },
        "hot loop allocated {} times ({} bytes)",
        stats.count,
        stats.bytes
    );
}

/// Number of repeated hot-loop calls per measurement.
const REPEATS: usize = 10;

/// The counting allocator actually sees allocations
///
/// **Given** code that allocates a `Vec`
/// **When** it is measured with `measure_allocations()`
/// **Then** at least one allocation is reported
///
/// This guards the two hot-loop tests against a broken counter passing
/// vacuously.
///
/// **Characterization**
/// - Guards the counting allocator itself: a Vec allocation must be seen, so hot-loop zero checks are meaningful.
///
/// Tags: [resource,simulation]
#[test]
fn test_allocation_counter_detects_allocations() {
    let stats = measure_allocations(|| {
        let values: Vec<usize> = (0..16).collect();
        std::hint::black_box(values);
    });
    assert!(
        stats.count >= 1,
        "counter should see the Vec allocation, saw {stats:?}"
    );
}

/// The BC546B-like series-resistance option set for the allocation guard.
fn bjt1_r_options() -> crate::models::bjt::Bjt1Options {
    crate::models::bjt::Bjt1Options {
        is: 1.822e-14,
        beta: 230.0,
        va: 105.0,
        ikf: Some(0.42),
        ise: Some(3.279e-14),
        ne: 1.906,
        br: 4.0,
        var: 2.5,
        ikr: Some(0.03),
        isc: Some(6.728e-15),
        nc: 1.242,
        rb: Some(250.0),
        irb: Some(1e-5),
        rbm: Some(40.0),
        re: Some(0.585),
        rc: Some(70.0),
        ..Default::default()
    }
}

/// The series-resistance set with junction capacitances stated, so the
/// transient fold-in path (`fold_capacitors_into_resistive_wrap`) is live
/// compute rather than the reactive-free short circuit.
fn bjt1_r_tran_options() -> crate::models::bjt::Bjt1Options {
    crate::models::bjt::Bjt1Options {
        cje: Some(1.35e-14),
        cjc: Some(4.28e-14),
        tf: Some(5.088e-10),
        ..bjt1_r_options()
    }
}

/// Element nonlinear stamping does not allocate
///
/// **Given** `Elements` stores built from bundles with all terminals
/// connected (a MOSFET, a Gummel-Poon Bjt1 at the neutral defaults, a
/// Bjt1 with the full series-resistance set RB/IRB/RBM/RE/RC stated, the
/// same resistive Bjt1 with junction capacitances stated and stamped under
/// backward-Euler coefficients, and an Ebers-Moll Bjt0), plus reused
/// triplet/pair buffers
/// **When** each family's `nonlinear_stamps()` is called repeatedly into
/// those buffers (after one warm-up)
/// **Then** no heap allocation happens - including the resistive wrap's
/// inner solve and 3x3 condensation, and the transient capacitance
/// fold-in (`fold_capacitors_into_resistive_wrap`), which are fixed-size
/// stack arrays
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0/nonlinear.rs` - `nonlinear_stamps_for`,
///   `triples_from`, `pairs_from`
///   (kills replacements that reintroduce `Vec` building)
/// - `src/models/bjt/bjt1/nonlinear.rs` - `build_triples`, `build_pairs`
///   (kills the boxed `ThreeTerminalBuilder` handlers that allocated 14
///   times per device per Newton iteration), `resistive_wrap`/`solve3`
///   (kill allocations in the series-resistance path), and
///   `fold_capacitors_into_resistive_wrap`/`previous_internal_junctions`
///   (kill allocations the transient capacitance fold-in would reintroduce)
///
/// **Characterization**
/// - Repeated nonlinear stamping after warm-up must make zero allocations.
///   The buffers are cleared between calls like the production Newton hot
///   path does (`Simulator::stamp_nonlinear` clears its scratch buffers
///   before stamping the families), so the append growth is absorbed by
///   the warm-up and the measured loop reuses the capacity.
///
/// Tags: [resource,models]
#[test]
fn test_element_stamping_does_not_allocate() {
    use crate::models::bjt::bjt0::Bjt0Bundle;
    use crate::models::bjt::bjt1::Bjt1Bundle;
    use crate::models::{Element, Elements, Unit, Variable};
    use std::sync::Arc;

    // Given: devices with all terminals connected, stamped via the store
    let var = |name: &str, idx: usize| Variable::new(Arc::from(name), Unit::Volt, idx);
    let stores = [
        (
            "mos0",
            Elements::from_elements(&[Element::Mos0(Mos0Bundle::new(
                Arc::from("M1"),
                Some(var("G", 0)),
                Some(var("D", 1)),
                Some(var("S", 2)),
                Some(var("B", 3)),
                None,
            ))]),
        ),
        (
            "bjt1",
            Elements::from_elements(&[Element::Bjt1(Bjt1Bundle::new(
                Arc::from("Q1"),
                Some(var("B", 0)),
                Some(var("C", 1)),
                Some(var("E", 2)),
                None,
                None,
            ))]),
        ),
        (
            "bjt1_r",
            Elements::from_elements(&[Element::Bjt1(Bjt1Bundle::new(
                Arc::from("Q3"),
                Some(var("B", 0)),
                Some(var("C", 1)),
                Some(var("E", 2)),
                Some(bjt1_r_options()),
                None,
            ))]),
        ),
        (
            "bjt1_r_tran",
            Elements::from_elements(&[Element::Bjt1(Bjt1Bundle::new(
                Arc::from("Q4"),
                Some(var("B", 0)),
                Some(var("C", 1)),
                Some(var("E", 2)),
                Some(bjt1_r_tran_options()),
                None,
            ))]),
        ),
        (
            "bjt0",
            Elements::from_elements(&[Element::Bjt0(Bjt0Bundle::new(
                Arc::from("Q2"),
                Some(var("B", 0)),
                Some(var("C", 1)),
                Some(var("E", 2)),
                None,
                None,
            ))]),
        ),
    ];
    let x = [0.5, 2.0, 0.0, 0.0];
    let mut triplets = Vec::new();
    let mut pairs = Vec::new();

    stores.into_iter().for_each(|(family, store)| {
        // Warm-up: the buffers grow to their final capacity once.
        stamp_family(family, &store, &x, &mut triplets, &mut pairs);

        // When: stamping repeatedly into the same (cleared) buffers
        let stats = measure_allocations(|| {
            (0..REPEATS).for_each(|_| {
                triplets.clear();
                pairs.clear();
                stamp_family(family, &store, &x, &mut triplets, &mut pairs);
            })
        });

        // Then: no allocation happens
        assert_no_allocations(stats);
    });
}

/// Stamps one family's nonlinear stamps into the reused buffers.
fn stamp_family(
    family: &str,
    store: &crate::models::Elements,
    x: &[Numeric],
    triplets: &mut Vec<(usize, usize, Numeric)>,
    pairs: &mut Vec<(usize, Numeric)>,
) {
    match family {
        "mos0" => store
            .mosfets
            .nonlinear_stamps(x, UT, &CompanionCoeffs::dc(), x, triplets, pairs),
        "bjt1" | "bjt1_r" => {
            store
                .bjt1s
                .nonlinear_stamps(x, UT, &CompanionCoeffs::dc(), x, triplets, pairs)
        }
        "bjt1_r_tran" => {
            let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 1e-9);
            store
                .bjt1s
                .nonlinear_stamps(x, UT, &coeffs, x, triplets, pairs)
        }
        _ => store
            .bjt0s
            .nonlinear_stamps(x, UT, &CompanionCoeffs::dc(), x, triplets, pairs),
    }
}

/// System assembly reuses its buffers
///
/// **Given** a prepared diode circuit
/// **When** the OP system is assembled repeatedly into the same buffer
/// **Then** no heap allocation happens after warm-up
///
/// **Mutation coverage**
/// - `src/sim/mod.rs` - `assemble_op_into`
///   (kills implementations that build a fresh `LinearSystem` per call)
///
/// **Characterization**
/// - Repeated OP assembly into one buffer must make zero allocations.
///
/// Tags: [resource,simulation]
#[test]
fn test_system_assembly_does_not_allocate() {
    use crate::frontends::create_simulation_from_spice;
    use crate::sim::PreparedSimulation;
    use crate::solver::FaerSolver;

    // Given: a prepared diode circuit
    let netlist = r#"
V1 in 0 5
R1 in out 1000
D1 out 0 DMOD
.model DMOD D (is=1e-14 n=1)
.op
"#;
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("simulator");
    let x = vec![0.0; simulator.vars.len()];
    let mut system = LinearSystem::new(simulator.vars.len());

    // Warm-up: buffers grow to their final capacity.
    simulator.assemble_op_into(&x, &mut system);

    // When: assembling repeatedly into the same buffer
    let stats = measure_allocations(|| {
        (0..REPEATS).for_each(|_| simulator.assemble_op_into(&x, &mut system));
    });

    // Then: no allocation happens
    assert_no_allocations(stats);
}

/// Allocation report of one full OP solve
///
/// **Given** a prepared diode circuit
/// **When** one operating point solve and one full run execute
/// **Then** the reported allocation volume stays within the solver budget
///
/// Run with `--nocapture` to see the numbers. The remaining allocations are
/// inside the solver backends (matrix + LU rebuild per solve), not in the
/// simulator's stamping or Newton buffers.
///
/// **Characterization**
/// - Asserts only the OP-solve byte volume is under 5 MB; the other numbers are printed.
///
/// Tags: [resource,solver]
#[test]
fn test_solver_allocation_report() {
    use crate::frontends::create_simulation_from_spice;
    use crate::sim::PreparedSimulation;
    use crate::solver::FaerSolver;

    // Given: a prepared diode circuit
    let netlist = r#"
V1 in 0 5
R1 in out 1000
D1 out 0 DMOD
.model DMOD D (is=1e-14 n=1)
.op
"#;
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSolver> = Simulator::try_from(sim).expect("simulator");

    // When: one Newton solve runs
    let solve = measure_allocations(|| {
        simulator.find_op().expect("op solve");
    });
    println!(
        "OP Newton solve: {} allocations, {} bytes",
        solve.count, solve.bytes
    );

    // Where: one linear solve alone (assembly is allocation-free)
    let x = vec![0.0; simulator.vars.len()];
    let mut system = LinearSystem::new(simulator.vars.len());
    simulator.assemble_op_into(&x, &mut system);
    let linear = measure_allocations(|| {
        simulator.solver.solve(&system).expect("linear solve");
    });
    println!(
        "One linear solve: {} allocations, {} bytes",
        linear.count, linear.bytes
    );

    // And: a complete run, which also stores results and clones commands
    let run = measure_allocations(|| {
        simulator.run().expect("run");
    });
    println!(
        "Full OP run:      {} allocations, {} bytes",
        run.count, run.bytes
    );

    // Then: the volume stays within the solver budget
    assert!(
        solve.bytes < 5_000_000,
        "unexpected OP solve allocation volume: {solve:?}"
    );
}

/// Allocation report of one linear solve per solver backend
///
/// **Given** the same diode circuit for every backend
/// **When** one linear solve runs on each
/// **Then** the printed allocation counts show where hot-loop
///       allocations remain (run with `--nocapture`)
///
/// **Characterization**
/// - Prints allocations per backend and asserts nothing - a report, not a check.
///
/// Tags: [resource,solver,needs-oracle]
#[test]
fn test_solver_allocation_report_by_backend() {
    use crate::frontends::create_simulation_from_spice;
    use crate::sim::PreparedSimulation;
    use crate::solver::{
        FaerSolver, FaerSparseSolver, NalgebraSolver, RSparseSolver, SpliceSolver,
    };

    /// Measure one linear solve for a backend.
    fn measure_solve<SO: Solver>() -> AllocationStats {
        let netlist = r#"
V1 in 0 5
R1 in out 1000
D1 out 0 DMOD
.model DMOD D (is=1e-14 n=1)
.op
"#;
        let sim = create_simulation_from_spice(netlist).expect("parse");
        let sim = PreparedSimulation::try_from(sim).expect("prepare");
        let mut simulator: Simulator<SO> = Simulator::try_from(sim).expect("simulator");
        let x = vec![0.0; simulator.vars.len()];
        let mut system = LinearSystem::new(simulator.vars.len());
        simulator.assemble_op_into(&x, &mut system);
        // Warm-up: any internal capacity grows once.
        simulator.solver.solve(&system).expect("warm-up solve");
        measure_allocations(|| {
            simulator.solver.solve(&system).expect("solve");
        })
    }

    println!("faer-sparse: {:?}", measure_solve::<FaerSparseSolver>());
    println!("faer:        {:?}", measure_solve::<FaerSolver>());
    println!("nalgebra:    {:?}", measure_solve::<NalgebraSolver>());
    println!("rsparse:     {:?}", measure_solve::<RSparseSolver>());
    println!("splice:      {:?}", measure_solve::<SpliceSolver>());
}

/// Allocation report of a transient run
///
/// **Given** an RC circuit with a transient analysis
/// **When** the transient simulation runs
/// **Then** the printed numbers show the per-timestep allocation cost
///       (run with `--nocapture`)
///
/// **Characterization**
/// - Prints transient allocation numbers and asserts nothing - a report, not a check.
///
/// Tags: [resource,simulation,needs-oracle]
#[test]
fn test_tran_allocation_report() {
    use crate::frontends::create_simulation_from_spice;
    use crate::sim::PreparedSimulation;
    use crate::solver::FaerSparseSolver;

    // Given: an RC circuit with 10 timesteps
    let netlist = r#"
V1 in 0 5
R1 in out 1000
C1 out 0 1u
.tran 1m 10m
"#;
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<FaerSparseSolver> = Simulator::try_from(sim).expect("simulator");

    // When: the transient run executes
    let stats = measure_allocations(|| {
        simulator.run().expect("tran run");
    });
    println!(
        "Tran run:         {} allocations, {} bytes",
        stats.count, stats.bytes
    );
}

/// Allocation-free solver used to isolate the Newton driver.
///
/// All buffers are allocated in `new()` (init), so every later operation is
/// heap-free - any allocation measured during a solve comes from the driver.
struct MockSolver {
    a: Vec<(usize, usize, Numeric)>,
    b: Vec<(usize, Numeric)>,
    x: Vec<Numeric>,
    cplx_a: Vec<(usize, usize, ComplexNumeric)>,
    cplx_b: Vec<(usize, ComplexNumeric)>,
    cplx_x: Vec<ComplexNumeric>,
}

impl Solver for MockSolver {
    fn new(vars: usize) -> Result<Self, SolverError> {
        Ok(Self {
            a: Vec::with_capacity(vars * vars),
            b: Vec::with_capacity(vars),
            x: vec![1.0; vars],
            cplx_a: Vec::new(),
            cplx_b: Vec::new(),
            cplx_x: vec![ComplexNumeric::default(); vars],
        })
    }

    fn try_init(
        &mut self,
        _: Vec<(usize, usize)>,
        _: Vec<(usize, usize)>,
    ) -> Result<(), SolverError> {
        Ok(())
    }

    fn insert_a(&mut self, a_mat: &(usize, usize, Numeric)) {
        self.a.push(*a_mat);
    }

    fn insert_b(&mut self, b_vec: &(usize, Numeric)) {
        self.b.push(*b_vec);
    }

    fn insert_cplx_a(&mut self, a_mat: &(usize, usize, ComplexNumeric)) {
        self.cplx_a.push(*a_mat);
    }

    fn insert_cplx_b(&mut self, b_vec: &(usize, ComplexNumeric)) {
        self.cplx_b.push(*b_vec);
    }

    /// Constant solution: once the iterate reaches it the Newton direction is
    /// exactly zero, and no Armijo trial can improve on it before that.
    fn solve(&mut self) -> Result<&[Numeric], SolverError> {
        Ok(&self.x)
    }

    fn solve_cplx(&mut self) -> Result<&[ComplexNumeric], SolverError> {
        Ok(&self.cplx_x)
    }

    fn clear_values(&mut self) {
        self.a.clear();
        self.b.clear();
        self.cplx_a.clear();
        self.cplx_b.clear();
    }

    fn reset(&mut self) {
        self.clear_values();
    }
}

/// The Newton loop itself does not allocate
///
/// **Given** a nonlinear circuit with an allocation-free solver and a
/// warmed-up Newton workspace
/// **When** the Newton solve runs again
/// **Then** the Armijo trial sequence and its honest fallback run without any
/// heap allocation
///
/// The constant mock solution is not the operating point, so the third
/// iteration - the first with backtracking - rejects every trial of the plain
/// attempt and of all four damped retries and fails the step:
/// 2 full steps (2 assemblies each) + 1 assembly + 5 attempts x 21 trials
/// (20 backtracking trials + 1 fallback trial) = 110 assemblies. Pinning the
/// count keeps the trial loop and the damping ladder covered: if the direction
/// vanished earlier, the zero-direction guard would abort the run and the
/// count would drop.
///
/// **Mutation coverage**
/// - `src/sim/newton_armijo.rs` - `newton_step`, `next_iterate`,
///   `armijo_backtrack`, `fallback_trial`, `BestTrial::consider`,
///   `damped_attempt`, `damping`
///   (kills replacements that reintroduce `Vec` construction per iteration or
///   per rejected trial, and a shortened damping ladder)
///
/// **Characterization**
/// - Pins the exact 110-assembly trial sequence and the honest non-convergence, and requires zero allocations.
///
/// Tags: [resource,newton,numerical]
#[test]
fn test_newton_loop_does_not_allocate() {
    use crate::frontends::create_simulation_from_spice;
    use crate::sim::PreparedSimulation;
    use crate::sim::SimulatorError;
    use crate::sim::newton_armijo::{NewtonArmijo, NewtonWorkspace};

    // Given: a nonlinear circuit with the mock solver
    let netlist = r#"
V1 in 0 5
R1 in out 1000
D1 out 0 DMOD
.model DMOD D (is=1e-14 n=1)
.op
"#;
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<MockSolver> = Simulator::try_from(sim).expect("simulator");
    let armijo = NewtonArmijo::new();
    let mut workspace = NewtonWorkspace::new(simulator.vars.len());

    // Counts assembly calls without allocating, so the measured region stays
    // heap-free.
    let builds = Cell::new(0usize);
    let build =
        |sim: &Simulator<MockSolver>, x: &[Numeric], _: &[Numeric], system: &mut LinearSystem| {
            builds.set(builds.get() + 1);
            sim.assemble_op_into(x, system);
        };

    // Warm-up: a full run grows the workspace and system capacities once.
    let x = simulator.generate_initial_guess();
    let _ = armijo.solve_with_strategy(&mut simulator, x, &mut workspace, build);

    // When: solving again with the warmed-up workspace
    builds.set(0);
    let x = simulator.generate_initial_guess();
    let mut measured = None;
    let stats = measure_allocations(|| {
        measured = Some(armijo.solve_with_strategy(&mut simulator, x, &mut workspace, build));
    });

    // Then: the full trial sequence ran and failed honestly, without allocating
    assert!(
        matches!(
            measured,
            Some(Err(SimulatorError::NonConvergentMaxIter {
                max_iter: 3,
                ..
            }))
        ),
        "expected the honest fallback at iteration 3, got {measured:?}"
    );
    assert_eq!(
        builds.get(),
        110,
        "expected 2 full steps (4) + 1 assembly + 5 damping attempts x 21 trials"
    );
    assert_no_allocations(stats);
}
