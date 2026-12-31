//! Tests for Newton-Armijo method

use std::cell::RefCell;

use crate::frontends::create_simulation_from_spice;
use crate::sim::newton_armijo::{ArmijoParameters, NewtonArmijo, NewtonWorkspace};
use crate::sim::options::SimulationOption;
use crate::sim::{PreparedSimulation, Simulator, SimulatorError};
use crate::solver::{LinearSystem, Solver, SolverError};
use crate::spot::{ComplexNumeric, Numeric};

/// ArmijoParameters Default Values Test
///
/// **Given** default ArmijoParameters construction
/// **When** parameter values are queried
/// **Then** beta=0.2, rho=0.6, alpha_min=1e-8, max_backtrack=20
///
/// **Characterization**
/// - Catches changed line-search defaults; the oracle is literal tuning
///   constants, so it is coupled to the current parameter choice.
///
/// Tags: [contract,newton,boundary]
#[test]
fn test_armijo_parameters_default() {
    // Given: default ArmijoParameters
    let params = ArmijoParameters::default();

    // When: parameters queried
    // Then: default values are correct
    assert_eq!(params.beta, 0.2);
    assert_eq!(params.rho, 0.6);
    assert_eq!(params.alpha_min, 1e-8);
    assert_eq!(params.max_backtrack, 20);
}

/// ArmijoParameters Custom Values Test
///
/// **Given** ArmijoParameters with custom values (beta=0.3, rho=0.5, alpha_min=1e-10, max_backtrack=30)
/// **When** NewtonArmijo is created with these parameters
/// **Then** stored parameters match the custom values
///
/// **Characterization**
/// - Catches a constructor dropping beta/rho; alpha_min and
///   max_backtrack are stored but never asserted.
///
/// Tags: [contract,newton,fragile]
#[test]
fn test_armijo_parameters_custom() {
    // Given: custom ArmijoParameters
    let params = ArmijoParameters {
        beta: 0.3,
        rho: 0.5,
        alpha_min: 1e-10,
        max_backtrack: 30,
    };

    // When: NewtonArmijo created with custom parameters
    let armijo = NewtonArmijo::with_parameters(params);

    // Then: parameters are stored correctly
    assert_eq!(armijo.parameters().beta, 0.3);
    assert_eq!(armijo.parameters().rho, 0.5);
}

/// Allocation-free solver returning the constant solution `VALUE`.
///
/// Every buffer is allocated in `new()`, so a solve never allocates. The
/// constant solution makes the Newton direction independent of the assembled
/// system: it is exactly zero once the iterate reaches `VALUE`.
struct ConstantSolver<const VALUE: u8> {
    x: Vec<Numeric>,
}

impl<const VALUE: u8> Solver for ConstantSolver<VALUE> {
    fn new(vars: usize) -> Result<Self, SolverError> {
        Ok(Self {
            x: vec![Numeric::from(VALUE); vars],
        })
    }

    fn try_init(
        &mut self,
        _: Vec<(usize, usize)>,
        _: Vec<(usize, usize)>,
    ) -> Result<(), SolverError> {
        Ok(())
    }

    fn insert_a(&mut self, _: &(usize, usize, Numeric)) {}

    fn insert_b(&mut self, _: &(usize, Numeric)) {}

    fn insert_cplx_a(&mut self, _: &(usize, usize, ComplexNumeric)) {}

    fn insert_cplx_b(&mut self, _: &(usize, ComplexNumeric)) {}

    fn solve(&mut self) -> Result<&[Numeric], SolverError> {
        Ok(&self.x)
    }

    fn solve_cplx(&mut self) -> Result<&[ComplexNumeric], SolverError> {
        Ok(&[])
    }

    fn clear_values(&mut self) {}

    fn reset(&mut self) {}
}

/// Build a simulator for `netlist` capped at `maxiter` Newton iterations.
fn simulator<SO: Solver>(netlist: &str, maxiter: usize) -> Simulator<SO> {
    let mut simulation = create_simulation_from_spice(netlist).expect("parse netlist");
    simulation.options.push(SimulationOption::MaxIter(maxiter));
    let prepared = PreparedSimulation::try_from(simulation).expect("prepare simulation");
    Simulator::try_from(prepared).expect("build simulator")
}

/// Run one Newton-Armijo solve of `netlist` (capped at `maxiter`) from `x`,
/// or from the generated initial guess when `x` is `None`.
fn solve<const VALUE: u8>(
    netlist: &str,
    maxiter: usize,
    x: Option<Vec<Numeric>>,
) -> Result<Vec<Numeric>, SimulatorError> {
    let mut simulator = simulator::<ConstantSolver<VALUE>>(netlist, maxiter);
    let x = x.unwrap_or_else(|| simulator.generate_initial_guess());
    let armijo = NewtonArmijo::new();
    let mut workspace = NewtonWorkspace::new(simulator.vars.len());
    let build = |sim: &Simulator<ConstantSolver<VALUE>>,
                 x: &[Numeric],
                 _: &[Numeric],
                 system: &mut LinearSystem| {
        sim.assemble_op_into(x, system);
    };
    armijo.solve_with_strategy(&mut simulator, x, &mut workspace, build)
}

/// Zero Newton direction fails the solve at the reached iteration
///
/// **Given** a 5 V source/resistor circuit whose solution is not the zero
/// vector, and a mock solver that always returns the zero solution (so every
/// Newton delta is exactly zero)
/// **When** the Newton-Armijo solve starts from `x = [0, 0]` with an
/// iteration cap of 10
/// **Then** it stops in the first iteration with
/// `NonConvergentMaxIter { max_iter: 1 }` instead of coasting to the cap
///
/// **Mutation coverage**
/// - `src/sim/newton_armijo.rs` - `NewtonArmijo::newton_step`
///   (kills removal of the zero-direction guard and `max_iter` substitutions:
///   without the guard the Armijo fallback only fails at iteration 3)
///
/// **Characterization**
/// - Catches a removed zero-direction guard; the mock solver makes the
///   oracle independent of the linear algebra and pins the reported
///   iteration and tolerance.
///
/// Tags: [invariant,newton,boundary]
#[test]
fn test_zero_direction_guard_fails_at_reached_iteration() {
    // Given: a circuit whose solution is not the zero vector
    // When: solving from the zero vector, where the mock direction vanishes
    let result = solve::<0>("V1 in 0 5\nR1 in 0 1000\n.op\n", 10, Some(vec![0.0, 0.0]));

    // Then: the solve stops at the first iteration, not at the cap
    assert!(
        matches!(
            result,
            Err(SimulatorError::NonConvergentMaxIter { max_iter: 1, tol, .. }) if tol == 1e-6
        ),
        "expected the zero-direction guard to fail at iteration 1, got {result:?}"
    );
}

/// Zero Newton direction at a converged point returns the solution
///
/// **Given** a 0 V source/resistor circuit whose solution is exactly
/// `x = [0, 0]`, and the zero-direction mock solver
/// **When** the Newton-Armijo solve starts from `x = [0, 0]`
/// **Then** it returns `Ok([0, 0])` instead of reporting a failed step
///
/// **Characterization**
/// - Catches a zero direction being reported as failure at a true
///   solution; independent of internals via the mock solver.
///
/// Tags: [invariant,newton,boundary]
#[test]
fn test_zero_direction_guard_returns_converged_point() {
    // Given: a circuit whose solution is the start vector
    // When: solving from the zero vector, where the mock direction vanishes
    let result = solve::<0>("V1 in 0 0\nR1 in 0 1000\n.op\n", 10, Some(vec![0.0, 0.0]));

    // Then: the guard accepts the point as the solution
    assert_eq!(result.expect("converged point"), vec![0.0, 0.0]);
}

/// A non-improving direction is never applied to the iterate
///
/// **Given** a diode circuit and a mock solver whose constant solution is not
/// the operating point, so no Armijo trial lowers the residual
/// **When** the Newton-Armijo solve starts from the generated initial guess
/// with an iteration cap of 10
/// **Then** the third iteration (the first with backtracking) fails with
/// `NonConvergentMaxIter { max_iter: 3 }`: the cap is not reached and the
/// rejected trial is not swapped into the iterate
///
/// **Mutation coverage**
/// - `src/sim/newton_armijo.rs` - `NewtonArmijo::armijo_backtrack`,
///   `NewtonArmijo::fallback_trial`, `NewtonArmijo::newton_step`
///   (kills unconditional-fallback, `Failed`-to-`Accepted` and
///   "apply the failed trial anyway" replacements; the pinned iteration is
///   the first backtracking iteration)
///
/// **Characterization**
/// - Catches a fallback that applies a rejected trial; the pinned
///   iteration 3 mirrors the internal line-search structure, so the
///   oracle is implementation-coupled.
///
/// Tags: [invariant,newton,fragile]
#[test]
fn test_non_improving_direction_fails_the_line_search() {
    // Given: a nonlinear circuit and a mock solution that is not its OP
    let netlist = "V1 in 0 5\nR1 in out 1000\nD1 out 0 DMOD\n.model DMOD D (is=1e-14 n=1)\n.op\n";

    // When: solving from the generated initial guess
    let result = solve::<1>(netlist, 10, None);

    // Then: the honest fallback reports the failure at the first
    // backtracking iteration instead of applying the rejected trial
    assert!(
        matches!(
            result,
            Err(SimulatorError::NonConvergentMaxIter { max_iter: 3, tol, .. }) if tol == 1e-6
        ),
        "expected the line search to fail at iteration 3, got {result:?}"
    );
}

thread_local! {
    /// `a`/`b` entries of every system solved by [`RecordingSolver`], in solve
    /// order (thread-local: the harness runs tests in parallel).
    static RECORDED_SOLVES: RefCell<Vec<RecordedSolve>> = const { RefCell::new(Vec::new()) };
}

/// One solved system as replayed into the solver: `(a entries, b entries)`.
type RecordedSolve = (Vec<(usize, usize, Numeric)>, Vec<(usize, Numeric)>);

/// Solver that records the entries of every system it solves.
///
/// The constant solution `VALUE` is not the operating point, so every Armijo
/// trial is rejected and the damping ladder of the failing iteration runs.
/// The recording vectors are fine here: this test is not allocation-measured.
struct RecordingSolver<const VALUE: u8> {
    x: Vec<Numeric>,
    a: Vec<(usize, usize, Numeric)>,
    b: Vec<(usize, Numeric)>,
}

impl<const VALUE: u8> Solver for RecordingSolver<VALUE> {
    fn new(vars: usize) -> Result<Self, SolverError> {
        Ok(Self {
            x: vec![Numeric::from(VALUE); vars],
            a: Vec::new(),
            b: Vec::new(),
        })
    }

    fn try_init(
        &mut self,
        _: Vec<(usize, usize)>,
        _: Vec<(usize, usize)>,
    ) -> Result<(), SolverError> {
        Ok(())
    }

    fn insert_a(&mut self, a_trpl: &(usize, usize, Numeric)) {
        self.a.push(*a_trpl);
    }

    fn insert_b(&mut self, b_pair: &(usize, Numeric)) {
        self.b.push(*b_pair);
    }

    fn insert_cplx_a(&mut self, _: &(usize, usize, ComplexNumeric)) {}

    fn insert_cplx_b(&mut self, _: &(usize, ComplexNumeric)) {}

    fn solve(&mut self) -> Result<&[Numeric], SolverError> {
        RECORDED_SOLVES.with(|solves| {
            solves
                .borrow_mut()
                .push((std::mem::take(&mut self.a), std::mem::take(&mut self.b)));
        });
        Ok(&self.x)
    }

    fn solve_cplx(&mut self) -> Result<&[ComplexNumeric], SolverError> {
        Ok(&[])
    }

    fn clear_values(&mut self) {
        self.a.clear();
        self.b.clear();
    }

    fn reset(&mut self) {
        self.clear_values();
    }
}

/// A failed direction is retried with a growing Levenberg-Marquardt damping
///
/// **Given** the diode circuit and a recording mock solver whose constant
/// solution is not the operating point (so every Armijo trial of the third
/// iteration is rejected)
/// **When** the Newton-Armijo solve starts from the generated initial guess
/// **Then** the plain attempt solves the undamped system, and the four retries
/// stamp the λ ladder 1e-3, 1e-2, 1e-1, 1.0 as `(i, i, λ·max_diag)` on the
/// diagonal plus exactly one `b` entry `λ·max_diag·x_i` per variable, each
/// retry starting from the undamped system (no shift accumulates)
///
/// **Mutation coverage**
/// - `src/sim/newton_armijo.rs` - `damping`, `stamp_damping`, `damped_system`
///   (kills ladder substitutions, an accumulating shift, a dropped `x` factor
///   and a wrong damping scale; the unpinned plain attempt is the first
///   entry-by-entry baseline)
///
/// **Characterization**
/// - Catches an accumulating damping shift, a wrong ladder or a dropped
///   x factor; the oracle checks structural invariants (exact prefix,
///   shift = lambda*max_diag*x) but pins the solve call order 2+1+4.
///
/// Tags: [invariant,newton,numerical]
#[test]
fn test_damping_ladder_retries_from_the_undamped_system() {
    use crate::sim::PreparedSimulation;
    use crate::sim::newton_armijo::{NewtonArmijo, NewtonWorkspace};

    // Given: a nonlinear circuit and a mock solution that is not its OP
    let netlist = "V1 in 0 5\nR1 in out 1000\nD1 out 0 DMOD\n.model DMOD D (is=1e-14 n=1)\n.op\n";
    let simulation = create_simulation_from_spice(netlist).expect("parse netlist");
    let prepared = PreparedSimulation::try_from(simulation).expect("prepare simulation");
    let mut simulator: Simulator<RecordingSolver<1>> =
        Simulator::try_from(prepared).expect("build simulator");
    let vars = simulator.vars.len();
    let armijo = NewtonArmijo::new();
    let mut workspace = NewtonWorkspace::new(vars);
    RECORDED_SOLVES.with(|solves| solves.borrow_mut().clear());

    // Every point handed to the assembly, in call order: the 5th call is the
    // failing iteration's iterate (two full steps assemble twice each).
    let assembled = RefCell::new(Vec::new());
    let build = |sim: &Simulator<RecordingSolver<1>>,
                 x: &[Numeric],
                 _: &[Numeric],
                 system: &mut LinearSystem| {
        assembled.borrow_mut().push(x.to_vec());
        sim.assemble_op_into(x, system);
    };

    // When: solving from the generated initial guess
    let x = simulator.generate_initial_guess();
    let result = armijo.solve_with_strategy(&mut simulator, x, &mut workspace, build);

    // Then: the third iteration exhausts the damping ladder and fails
    assert!(
        matches!(
            result,
            Err(SimulatorError::NonConvergentMaxIter { max_iter: 3, .. })
        ),
        "expected the damping ladder to exhaust at iteration 3, got {result:?}"
    );

    // Then: two full-step solves, then the plain attempt + four retries
    let solves = RECORDED_SOLVES.with(RefCell::take);
    assert_eq!(solves.len(), 7, "expected 2 + 1 + 4 solves, got {solves:?}");
    assert_eq!(vars, 3, "diode OP has 2 nodes plus the source current");
    let (plain_a, plain_b) = &solves[2];
    let x: &[Numeric] = &assembled.borrow()[4];

    // The plain attempt is the undamped system: its largest diagonal entry is
    // the scale every retry shifts by.
    let max_diag = plain_a
        .iter()
        .filter(|(row, col, _)| row == col)
        .map(|(_, _, value)| value.abs())
        .fold(0.0, Numeric::max);
    assert!(max_diag > 0.0, "assembled system needs a nonzero diagonal");

    let check_retry = |(retry_a, retry_b): &RecordedSolve, lambda: Numeric| {
        let shift = lambda * max_diag;
        // Each retry starts from the undamped system: the plain entries are an
        // exact prefix, so no shift accumulates across attempts.
        assert_eq!(
            retry_a.len(),
            plain_a.len() + vars,
            "λ = {lambda}: a length"
        );
        assert_eq!(
            retry_b.len(),
            plain_b.len() + vars,
            "λ = {lambda}: b length"
        );
        assert_eq!(
            &retry_a[..plain_a.len()],
            plain_a.as_slice(),
            "λ = {lambda}: a prefix"
        );
        assert_eq!(
            &retry_b[..plain_b.len()],
            plain_b.as_slice(),
            "λ = {lambda}: b prefix"
        );
        // Exactly one diagonal shift and one rhs shift per variable.
        (0..vars).for_each(|idx| {
            assert_eq!(
                retry_a[plain_a.len() + idx],
                (idx, idx, shift),
                "λ = {lambda}: diagonal shift of {idx}"
            );
            let (row, value) = retry_b[plain_b.len() + idx];
            assert_eq!(row, idx, "λ = {lambda}: rhs row {idx}");
            let expected = shift * x[idx];
            assert!(
                (value - expected).abs() <= 1e-12 * expected.abs().max(1.0),
                "λ = {lambda}: rhs shift of {idx}: got {value}, expected {expected}"
            );
        });
    };
    let ladder = [1e-3, 1e-2, 1e-1, 1.0];
    solves[3..]
        .iter()
        .zip(ladder)
        .for_each(|(solve, lambda)| check_retry(solve, lambda));
}
