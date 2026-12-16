//! Allocation tests for the simulation hot loop.
//!
//! A counting global allocator records heap allocations **per thread** (the
//! test harness runs tests in parallel, so a shared counter would be racy).
//! The hot paths must not allocate once their buffers are warm.

#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use crate::spot::Numeric;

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

/// Element nonlinear stamping does not allocate
///
/// **Given** a MOSFET with all four terminals connected
/// **When** `get_nonlinear_stamps()` is called repeatedly (after one warm-up)
/// **Then** no heap allocation happens
///
/// **Mutation coverage**
/// - `src/models/mosfet/mos0.rs` - `triples_from`, `pairs_from`
///   (kills replacements that reintroduce `Vec` building)
#[test]
fn test_element_stamping_does_not_allocate() {
    use crate::models::{Element, Unit, Variable};
    use std::sync::Arc;

    // Given: a MOSFET with all terminals connected
    let var = |name: &str, idx: usize| Variable::new(Arc::from(name), Unit::Volt, idx);
    let element = Element::Mos0(crate::models::mosfet::Mos0Bundle::new(
        Arc::from("M1"),
        Some(var("G", 0)),
        Some(var("D", 1)),
        Some(var("S", 2)),
        Some(var("B", 3)),
        None,
    ));
    let x = [0.5, 2.0, 0.0, 0.0];

    // Warm-up: any internal capacity grows once.
    element.get_nonlinear_stamps(&x, crate::spot::UT);

    // When: stamping repeatedly
    let stats = measure_allocations(|| {
        (0..REPEATS).for_each(|_| {
            element.get_nonlinear_stamps(&x, crate::spot::UT);
        })
    });

    // Then: no allocation happens
    assert_no_allocations(stats);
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
#[test]
fn test_system_assembly_does_not_allocate() {
    use crate::frontends::create_simulation_from_spice;
    use crate::sim::PreparedSimulation;
    use crate::solver::{FaerSolver, LinearSystem};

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
    let simulator: crate::sim::Simulator<FaerSolver> =
        crate::sim::Simulator::try_from(sim).expect("simulator");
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
    let mut simulator: crate::sim::Simulator<FaerSolver> =
        crate::sim::Simulator::try_from(sim).expect("simulator");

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
    let mut system = crate::solver::LinearSystem::new(simulator.vars.len());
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
#[test]
fn test_solver_allocation_report_by_backend() {
    use crate::frontends::create_simulation_from_spice;
    use crate::sim::PreparedSimulation;
    use crate::solver::{
        FaerSolver, FaerSparseSolver, NalgebraSolver, RSparseSolver, Solver, SpliceSolver,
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
        let mut simulator: crate::sim::Simulator<SO> =
            crate::sim::Simulator::try_from(sim).expect("simulator");
        let x = vec![0.0; simulator.vars.len()];
        let mut system = crate::solver::LinearSystem::new(simulator.vars.len());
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
    let mut simulator: crate::sim::Simulator<FaerSparseSolver> =
        crate::sim::Simulator::try_from(sim).expect("simulator");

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
    cplx_a: Vec<(usize, usize, crate::spot::ComplexNumeric)>,
    cplx_b: Vec<(usize, crate::spot::ComplexNumeric)>,
    cplx_x: Vec<crate::spot::ComplexNumeric>,
}

impl crate::solver::Solver for MockSolver {
    fn new(vars: usize) -> Result<Self, crate::solver::SolverError> {
        Ok(Self {
            a: Vec::with_capacity(vars * vars),
            b: Vec::with_capacity(vars),
            x: vec![1.0; vars],
            cplx_a: Vec::new(),
            cplx_b: Vec::new(),
            cplx_x: vec![crate::spot::ComplexNumeric::default(); vars],
        })
    }

    fn try_init(
        &mut self,
        _: Vec<(usize, usize)>,
        _: Vec<(usize, usize)>,
    ) -> Result<(), crate::solver::SolverError> {
        Ok(())
    }

    fn insert_a(&mut self, a_mat: &(usize, usize, Numeric)) {
        self.a.push(*a_mat);
    }

    fn insert_b(&mut self, b_vec: &(usize, Numeric)) {
        self.b.push(*b_vec);
    }

    fn insert_cplx_a(&mut self, a_mat: &(usize, usize, crate::spot::ComplexNumeric)) {
        self.cplx_a.push(*a_mat);
    }

    fn insert_cplx_b(&mut self, b_vec: &(usize, crate::spot::ComplexNumeric)) {
        self.cplx_b.push(*b_vec);
    }

    /// Constant solution: Newton converges once the iterate stops changing.
    fn solve(&mut self) -> Result<&[Numeric], crate::solver::SolverError> {
        Ok(&self.x)
    }

    fn solve_cplx(&mut self) -> Result<&[crate::spot::ComplexNumeric], crate::solver::SolverError> {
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
/// **Then** no heap allocation happens
///
/// **Mutation coverage**
/// - `src/sim/newton_armijo.rs` - `newton_step`, `next_iterate`,
///   `armijo_backtrack`
///   (kills replacements that reintroduce `Vec` construction per iteration)
#[test]
fn test_newton_loop_does_not_allocate() {
    use crate::frontends::create_simulation_from_spice;
    use crate::sim::PreparedSimulation;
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
    let mut simulator: crate::sim::Simulator<MockSolver> =
        crate::sim::Simulator::try_from(sim).expect("simulator");
    let armijo = NewtonArmijo::new();
    let mut workspace = NewtonWorkspace::new(simulator.vars.len());

    let build = |sim: &crate::sim::Simulator<MockSolver>,
                 x: &[Numeric],
                 system: &mut crate::solver::LinearSystem| {
        sim.assemble_op_into(x, system);
    };

    // Warm-up: a full run grows the workspace and system capacities once.
    // The constant mock solution never converges, which exercises every
    // iteration (including the Armijo path after the first iterations).
    let x = simulator.generate_initial_guess();
    let _ = armijo.solve_with_strategy(&mut simulator, x, &mut workspace, build);

    // When: solving again with the warmed-up workspace
    let x = simulator.generate_initial_guess();
    let mut exhausted_cap = false;
    let stats = measure_allocations(|| {
        exhausted_cap = armijo
            .solve_with_strategy(&mut simulator, x, &mut workspace, build)
            .is_err();
    });

    // Then: the run really iterated to the cap, without allocating
    assert!(
        exhausted_cap,
        "the mock run should exhaust the iteration cap"
    );
    assert_no_allocations(stats);
}
