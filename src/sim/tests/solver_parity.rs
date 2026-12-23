//! Cross-backend parity tests: the SpliceSolver must reproduce the
//! reference backend's results on full simulation analyses.
//!
//! Each test runs the identical netlist through `Simulator<FaerSolver>`
//! (reference) and `Simulator<SpliceSolver>` and compares node-level
//! results. The Newton iteration, companion models and assembly are
//! shared, so any difference isolates the linear solver.

use std::sync::Arc;

use crate::frontends::create_simulation_from_spice;
use crate::models::Unit;
use crate::sim::simulation_result::Sim;
use crate::sim::{PreparedSimulation, Simulator};
use crate::solver::{FaerSolver, Solver, SpliceKluSolver, SpliceSolver};
use crate::spot::{ComplexNumeric, Numeric};

/// Run a netlist to completion on one backend and return the results.
fn run<SO: Solver>(netlist: &str) -> crate::SimulationResults {
    let sim = create_simulation_from_spice(netlist).expect("parse");
    let sim = PreparedSimulation::try_from(sim).expect("prepare");
    let mut simulator: Simulator<SO> = Simulator::try_from(sim).expect("simulator");
    simulator.run().expect("run")
}

/// Extract the operating-point node voltages as (name, value) pairs.
fn op_voltages(results: &crate::SimulationResults) -> Vec<(Arc<str>, Numeric)> {
    let op = results
        .results
        .iter()
        .find_map(|result| match result {
            Sim::Op(vars) => Some(vars.as_slice()),
            _ => None,
        })
        .expect("OP results");
    results
        .variables
        .resolve(op)
        .into_iter()
        .filter(|(var, _)| var.unit() == Unit::Volt)
        .map(|(var, value)| (var.name(), value))
        .collect()
}

/// Extract the final transient voltages as (name, value) pairs.
fn tran_final_voltages(results: &crate::SimulationResults) -> Vec<(Arc<str>, Numeric)> {
    let points = results
        .results
        .iter()
        .find_map(|result| match result {
            Sim::Tran(points) => Some(points),
            _ => None,
        })
        .expect("transient results");
    let (_, last) = points.last().expect("at least one timestep");
    results
        .variables
        .resolve(last)
        .into_iter()
        .filter(|(var, _)| var.unit() == Unit::Volt)
        .map(|(var, value)| (var.name(), value))
        .collect()
}

/// Extract the AC sweep as (frequency, position-ordered complex values).
fn ac_sweep(results: &crate::SimulationResults) -> Vec<(Numeric, Vec<ComplexNumeric>)> {
    let points = results
        .results
        .iter()
        .find_map(|result| match result {
            Sim::Ac(points) => Some(points),
            _ => None,
        })
        .expect("AC results");
    points.iter().map(ac_point).collect()
}

/// Convert one AC sweep point to (frequency, position-ordered values).
fn ac_point(point: &(Numeric, Vec<(usize, ComplexNumeric)>)) -> (Numeric, Vec<ComplexNumeric>) {
    let (freq, values) = point;
    (*freq, values.iter().map(|(_, v)| *v).collect())
}

/// Assert both backends produced matching (name, value) lists.
fn assert_parity(reference: &[(Arc<str>, Numeric)], splice: &[(Arc<str>, Numeric)], label: &str) {
    assert_eq!(
        reference.len(),
        splice.len(),
        "{label}: node count differs between backends"
    );
    reference
        .iter()
        .zip(splice.iter())
        .for_each(|((name_r, vr), (name_s, vs))| {
            assert_eq!(
                name_r, name_s,
                "{label}: node order differs between backends"
            );
            let diff = (vr - vs).abs();
            assert!(
                diff < 1e-9,
                "{label}: node {name_r} differs by {diff} (faer={vr}, splice={vs})"
            );
        });
}

/// Diode rectifier circuit exercising the nonlinear Newton loop.
const DIODE_NETLIST: &str = r#"
V1 in 0 5
R1 in out 1000
D1 out 0 DMOD
.model DMOD D (is=1e-14 n=1)
.op
"#;

/// RC circuit exercising the transient companion models.
const RC_TRAN_NETLIST: &str = r#"
V1 0 1 5.0
R1 1 2 1000
C1 2 0 0.000001
.tran 1m 10m
"#;

/// RC low-pass filter exercising the complex AC solve.
const RC_AC_NETLIST: &str = r#"
V1 1 0 5 ac 1
R1 1 2 1000
C1 2 0 0.000001
.ac 10 1000 10 lin
"#;

/// SpliceSolver OP analysis matches the reference backend
///
/// **Given** a nonlinear diode circuit solved with both backends
/// **When** the OP analysis completes on each
/// **Then** every node voltage agrees within 1e-9, proving the
///         allocation-free LU reproduces the reference results through
///         the full Newton loop
///
/// **Characterization**
/// - Cross-backend parity against faer on a nonlinear OP; an independent
///   solver implementation makes this a real oracle for the SPLICE LU.
///
/// Tags: [invariant,solver,integration]
#[test]
fn test_splice_solver_op_matches_faer() {
    let reference = run::<FaerSolver>(DIODE_NETLIST);
    let splice = run::<SpliceSolver>(DIODE_NETLIST);

    let reference_op = op_voltages(&reference);
    let splice_op = op_voltages(&splice);
    assert!(!reference_op.is_empty(), "OP must produce node voltages");

    assert_parity(&reference_op, &splice_op, "OP");
}

/// SpliceSolver transient analysis matches the reference backend
///
/// **Given** an RC circuit solved with both backends
/// **When** the transient analysis (10 steps) completes on each
/// **Then** the final node voltages agree within 1e-9, proving the
///         solver works through the companion-model timesteps
///
/// **Characterization**
/// - Cross-backend parity on final transient voltages; the independent faer
///   reference catches a wrong companion-model solve.
///
/// Tags: [invariant,solver,integration]
#[test]
fn test_splice_solver_tran_matches_faer() {
    let reference = run::<FaerSolver>(RC_TRAN_NETLIST);
    let splice = run::<SpliceSolver>(RC_TRAN_NETLIST);

    let reference_final = tran_final_voltages(&reference);
    let splice_final = tran_final_voltages(&splice);
    assert!(
        !reference_final.is_empty(),
        "transient must produce node voltages"
    );

    assert_parity(&reference_final, &splice_final, "tran");
}

/// SpliceSolver AC analysis matches the reference backend
///
/// **Given** an RC low-pass filter (fc = 159.15 Hz) solved with both
///         backends
/// **When** the AC sweep completes on each
/// **Then** the complex node values agree within 1e-9 per component at
///         every frequency point, proving the complex LU path works
///         end-to-end through the linearized circuit
///
/// **Characterization**
/// - Cross-backend parity per complex component plus an RC roll-off sanity
///   check; the roll-off assertion assumes node index 2.
///
/// Tags: [invariant,solver,integration]
#[test]
fn test_splice_solver_ac_matches_faer() {
    let reference = run::<FaerSolver>(RC_AC_NETLIST);
    let splice = run::<SpliceSolver>(RC_AC_NETLIST);

    let reference_ac = ac_sweep(&reference);
    let splice_ac = ac_sweep(&splice);
    assert!(!reference_ac.is_empty(), "AC sweep must produce points");
    assert_eq!(
        reference_ac.len(),
        splice_ac.len(),
        "AC point count differs between backends"
    );

    // Sanity: the filter rolls off - the output magnitude (node index 2:
    // branch=0, node1=1, node2=2, following the AC test conventions) at
    // the highest frequency is clearly below the low-frequency value.
    let magnitude = |v: &ComplexNumeric| v.norm();
    let first_out = reference_ac.first().expect("first AC point").1[2];
    let last_out = reference_ac.last().expect("last AC point").1[2];
    assert!(
        magnitude(&last_out) < magnitude(&first_out) * 0.5,
        "RC low-pass must roll off: |Vout| went from {} to {}",
        magnitude(&first_out),
        magnitude(&last_out)
    );

    // Parity: every complex node value must agree per component at every
    // frequency point.
    reference_ac
        .iter()
        .zip(splice_ac.iter())
        .for_each(|((freq_r, values_r), (_, values_s))| {
            assert_ac_point_parity(*freq_r, values_r, values_s);
        });
}

/// Assert the complex node values of one frequency point agree per component.
fn assert_ac_point_parity(freq: Numeric, values_r: &[ComplexNumeric], values_s: &[ComplexNumeric]) {
    assert_eq!(values_r.len(), values_s.len(), "variable count differs");
    values_r
        .iter()
        .zip(values_s.iter())
        .enumerate()
        .for_each(|(idx, (&vr, &vs))| {
            let re_diff = (vr.re - vs.re).abs();
            let im_diff = (vr.im - vs.im).abs();
            assert!(
                re_diff < 1e-9 && im_diff < 1e-9,
                "AC value {idx} at {freq} Hz differs: faer={vr:?}, splice={vs:?}"
            );
        });
}

/// Full-circuit runtime per backend (manual benchmark)
///
/// **Given** the nonlinear diode circuit run to completion on each backend
/// **When** the full OP analysis (Newton loop) is timed
/// **Then** the per-backend wall time is logged (ignored by default)
///
/// **Characterization**
/// - Ignored benchmark that only prints wall times - no assertions and no
///   budget, so it cannot fail; the oracle is a human reading the output.
///
/// Tags: [resource,solver,needs-oracle]
#[test]
#[ignore = "Performance test - run manually"]
fn test_backend_full_circuit_runtime() {
    use std::time::Instant;

    let run_timed = |label: &str| {
        let start = Instant::now();
        match label {
            "faer" => {
                run::<FaerSolver>(DIODE_NETLIST);
            }
            "splice" => {
                run::<SpliceSolver>(DIODE_NETLIST);
            }
            _ => unreachable!("unknown backend"),
        }
        println!(
            "{label}: {:.6}s full diode OP",
            start.elapsed().as_secs_f64()
        );
    };

    let iterations = 10;
    // Warm up, then measure the average across repeated full simulations.
    run_timed("faer");
    run_timed("splice");
    (1..iterations).for_each(|_| {
        run_timed("faer");
        run_timed("splice");
    });
}

/// KLU-style solver OP analysis matches the reference backend
///
/// **Given** a nonlinear diode circuit solved with both backends
/// **When** the OP analysis completes on each
/// **Then** every node voltage agrees within 1e-9, proving the supernodal
///         LU reproduces the reference results through the Newton loop
///
/// **Characterization**
/// - Cross-backend parity against faer on a nonlinear OP for the KLU path;
///   the independent reference makes it a real oracle.
///
/// Tags: [invariant,solver,integration]
#[test]
fn test_klu_solver_op_matches_faer() {
    let reference = run::<FaerSolver>(DIODE_NETLIST);
    let klu = run::<SpliceKluSolver>(DIODE_NETLIST);

    let reference_op = op_voltages(&reference);
    let klu_op = op_voltages(&klu);
    assert!(!reference_op.is_empty(), "OP must produce node voltages");

    assert_parity(&reference_op, &klu_op, "KLU OP");
}

/// KLU-style solver transient analysis matches the reference backend
///
/// **Given** an RC circuit solved with both backends
/// **When** the transient analysis completes on each
/// **Then** the final node voltages agree within 1e-9
///
/// **Characterization**
/// - Cross-backend parity on final transient voltages for the KLU path;
///   catches a wrong solve in the companion-model timesteps.
///
/// Tags: [invariant,solver,integration]
#[test]
fn test_klu_solver_tran_matches_faer() {
    let reference = run::<FaerSolver>(RC_TRAN_NETLIST);
    let klu = run::<SpliceKluSolver>(RC_TRAN_NETLIST);

    let reference_final = tran_final_voltages(&reference);
    let klu_final = tran_final_voltages(&klu);
    assert!(
        !reference_final.is_empty(),
        "transient must produce node voltages"
    );

    assert_parity(&reference_final, &klu_final, "KLU tran");
}

/// KLU-style solver AC analysis matches the reference backend
///
/// **Given** an RC low-pass filter solved with both backends
/// **When** the AC sweep completes on each
/// **Then** the complex node values agree within 1e-9 per component
///
/// **Characterization**
/// - Cross-backend parity per complex component across the sweep for the KLU
///   path; independent faer reference, no roll-off check here.
///
/// Tags: [invariant,solver,integration]
#[test]
fn test_klu_solver_ac_matches_faer() {
    let reference = run::<FaerSolver>(RC_AC_NETLIST);
    let klu = run::<SpliceKluSolver>(RC_AC_NETLIST);

    let reference_ac = ac_sweep(&reference);
    let klu_ac = ac_sweep(&klu);
    assert!(!reference_ac.is_empty(), "AC sweep must produce points");
    assert_eq!(reference_ac.len(), klu_ac.len(), "AC point count differs");

    reference_ac
        .iter()
        .zip(klu_ac.iter())
        .for_each(|((freq_r, values_r), (_, values_s))| {
            assert_ac_point_parity(*freq_r, values_r, values_s);
        });
}
