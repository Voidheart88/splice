//! Phase-0 baseline measurement for the AoS -> SoA goal plan
//! (`docs/notes/aos-soa-goal-plan-2026-12-27.md`).
//!
//! Manual benchmark, ignored by default. Run with:
//! `cargo test --lib baseline_timing -- --ignored --nocapture`
//!
//! Reports per deck: the full Newton-iteration assembly time
//! (`assemble_op_into` = constant + nonlinear device evaluation + stamping,
//! the path the SoA store optimizes) and the warm SpliceSolver solve time,
//! both as medians over repeated runs after warm-up. Also prints the
//! `size_of` table of the current AoS layout.

use std::path::Path;
use std::time::Instant;

use crate::Variable;
use crate::frontends::spice::SpiceFrontend;
use crate::models::{DiodeBundle, Element, Mos0Bundle};
use crate::sim::PreparedSimulation;
use crate::sim::Simulator;
use crate::solver::SpliceSolver;
use crate::solver::system::LinearSystem;
use crate::spot::Numeric;

/// The D6 benchmark decks: (label, path). The Monte Carlo deck lives under
/// the gitignored `reports/mc-repro/` and is measured only when present.
const DECKS: [&str; 5] = [
    "src/tests/e2e/netlists/spice/mosfet_switch.cir",
    "src/tests/e2e/netlists/spice/jfet_amp.cir",
    "src/tests/e2e/netlists/vendors/bjt_bc546.cir",
    "src/tests/e2e/netlists/spice/rd-ladder-1k.cir",
    "reports/mc-repro/nonlinear-n229-e682-s16398103458263136475.cir",
];

const WARMUP: usize = 10;
const RUNS: usize = 200;

/// Median of `RUNS` timed executions of `op` in microseconds.
fn median_us(op: &mut dyn FnMut()) -> f64 {
    let mut samples: Vec<f64> = (0..RUNS)
        .map(|_| {
            let start = Instant::now();
            op();
            start.elapsed().as_secs_f64() * 1e6
        })
        .collect();
    samples.sort_by(|a, b| a.partial_cmp(b).expect("no NaN"));
    samples[samples.len() / 2]
}

/// One deck: build the simulator, report element count, assembly and solve
/// medians.
fn time_deck(label: &str, path: &str) {
    let deck = match std::fs::read_to_string(path) {
        Ok(deck) => deck,
        Err(_) => {
            println!("{label:<24} skipped (deck not present: {path})");
            return;
        }
    };
    let simulation = SpiceFrontend::parse_spice_code_at(&deck, path)
        .unwrap_or_else(|error| panic!("{label}: {error}"));
    let prepared = PreparedSimulation::try_from(simulation).expect("prepare");
    let mut simulator: Simulator<SpliceSolver> = Simulator::try_from(prepared).expect("simulator");
    let x = simulator.generate_initial_guess();
    let mut system = LinearSystem::new(simulator.vars.len());

    (0..WARMUP).for_each(|_| {
        simulator.assemble_op_into(&x, &mut system);
        let _ = simulator.solver.solve(&system);
    });

    let assembly = median_us(&mut || simulator.assemble_op_into(&x, &mut system));
    let solve = median_us(&mut || {
        let _ = simulator.solver.solve(&system);
    });
    println!(
        "{label:<24} elements {:>5}   assembly {:>9.2} us   solve {:>9.2} us",
        simulator.elements.len(),
        assembly,
        solve
    );
}

/// Phase 0 Baseline: AoS Layout Sizes And Newton Assembly Costs
///
/// **Given** the D6 benchmark decks of the AoS -> SoA goal plan
/// **When** the ignored benchmark runs
/// **Then** it prints the `size_of` table of the current layout and the
/// per-deck assembly/solve medians for the baseline table in the goal note.
///
/// **Characterization**
/// - Measurement only; asserts nothing. Numbers are recorded manually in
///   `docs/notes/aos-soa-goal-plan-2026-12-27.md`.
///
/// Tags: [manual,benchmark]
#[test]
#[ignore = "manual benchmark: cargo test --lib baseline_timing -- --ignored --nocapture"]
fn test_baseline_timing_and_sizes() {
    println!("=== size_of (bytes), current AoS layout");
    println!(
        "Element {:>5}  DiodeBundle {:>5}  Mos0Bundle {:>5}  DiodeOptions {:>5}",
        std::mem::size_of::<Element>(),
        std::mem::size_of::<DiodeBundle>(),
        std::mem::size_of::<Mos0Bundle>(),
        std::mem::size_of::<crate::models::diode::DiodeOptions>(),
    );
    println!(
        "Variable {:>4}  Numeric {:>4}",
        std::mem::size_of::<Variable>(),
        std::mem::size_of::<Numeric>()
    );

    println!("=== Newton-iteration costs (median of {RUNS}, after {WARMUP} warm-up)");
    DECKS.iter().for_each(|deck| {
        let label = Path::new(deck)
            .file_name()
            .expect("file name")
            .to_string_lossy()
            .to_string();
        time_deck(&label, deck);
    });
}

// Keep the imports honest when bundles are renamed during the migration.
const _: fn() = || {
    let _ = std::mem::size_of::<Element>;
    let _ = std::mem::size_of::<DiodeBundle>;
    let _ = std::mem::size_of::<Mos0Bundle>;
};
