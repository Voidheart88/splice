//! Monte Carlo benchmark over a generated batch of random circuits.
//!
//! Reads the netlists written by `monte_carlo_generate` from
//! `SPLICE_MC_INPUT_DIR` (default: `SPLICE_MC_REPORT_DIR`, itself defaulting
//! to `reports/monte-carlo`), runs each through the full simulation pipeline
//! with both in-house solvers and appends the timings to `runs.csv` (failed
//! runs go to `failures.csv`) in the report dir.
//!
//! Run with
//! `cargo test --release --lib monte_carlo_bench -- --ignored --nocapture`.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use super::monte_carlo_common::{Class, Config, parse_name};
use crate::frontends::create_simulation_from_spice;
use crate::sim::options::SimulationOption;
use crate::solver::Solvers;

/// One generated circuit of the batch.
struct BatchEntry {
    class: Class,
    config: Config,
    seed: u64,
    netlist: String,
}

/// One timed solver run.
struct Run {
    class: Class,
    nodes: usize,
    edges: usize,
    seed: u64,
    solver: Solvers,
    time_ms: f64,
}

impl Run {
    /// CSV row: `class,nodes,edges,e_per_n,seed,solver,time_ms`.
    fn csv_row(&self) -> String {
        let e_per_n = self.edges as f64 / self.nodes as f64;
        format!(
            "{},{},{},{e_per_n:.3},{},{},{:.6}",
            self.class.name(),
            self.nodes,
            self.edges,
            self.seed,
            self.solver.name(),
            self.time_ms
        )
    }
}

/// One solver run that failed (parse or solve error).
struct Failure {
    class: Class,
    nodes: usize,
    edges: usize,
    seed: u64,
    solver: Solvers,
    error: String,
}

impl Failure {
    /// Record one failed run of `entry`.
    fn new(entry: &BatchEntry, solver: Solvers, error: String) -> Self {
        Self {
            class: entry.class,
            nodes: entry.config.nodes,
            edges: entry.config.edges,
            seed: entry.seed,
            solver,
            error,
        }
    }

    /// CSV row: `class,nodes,edges,e_per_n,seed,solver,error`.
    fn csv_row(&self) -> String {
        let e_per_n = self.edges as f64 / self.nodes as f64;
        format!(
            "{},{},{},{e_per_n:.3},{},{},\"{}\"",
            self.class.name(),
            self.nodes,
            self.edges,
            self.seed,
            self.solver.name(),
            self.error.replace('"', "'").replace('\n', " ")
        )
    }
}

/// One timed run; returns the elapsed milliseconds or the error message.
fn time_once(netlist: &str, solver: Solvers) -> Result<f64, String> {
    let mut simulation =
        create_simulation_from_spice(netlist).map_err(|error| format!("parse: {error}"))?;
    simulation.options.push(SimulationOption::Solver(solver));
    let start = Instant::now();
    let results =
        crate::SimulationResults::try_from(simulation).map_err(|error| error.to_string())?;
    let _ = results.results.len();
    Ok(start.elapsed().as_secs_f64() * 1e3)
}

/// Runs one batch circuit `repeats` times with one solver, returning every
/// time. Failed runs are pushed to `failures` instead of being dropped.
fn time_solver(
    entry: &BatchEntry,
    solver: Solvers,
    repeats: usize,
    failures: &mut Vec<Failure>,
) -> Vec<f64> {
    let outcomes: Vec<Result<f64, String>> = (0..repeats)
        .map(|_| time_once(&entry.netlist, solver))
        .collect();
    outcomes
        .iter()
        .filter_map(|outcome| outcome.as_ref().err())
        .for_each(|error| failures.push(Failure::new(entry, solver, error.clone())));
    outcomes.into_iter().filter_map(Result::ok).collect()
}

/// Mean of the samples (NaN when empty).
fn mean(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        f64::NAN
    } else {
        samples.iter().sum::<f64>() / samples.len() as f64
    }
}

/// Load and sort the generated batch from `dir`.
fn load_batch(dir: &Path) -> Vec<BatchEntry> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut batch: Vec<BatchEntry> = entries
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            if path.extension().and_then(std::ffi::OsStr::to_str) != Some("cir") {
                return None;
            }
            let (class, config, seed) = parse_name(path.file_stem()?.to_str()?)?;
            let netlist = std::fs::read_to_string(&path).ok()?;
            Some(BatchEntry {
                class,
                config,
                seed,
                netlist,
            })
        })
        .collect();
    batch.sort_by_key(|entry| {
        (
            entry.class,
            entry.config.nodes,
            entry.config.edges,
            entry.seed,
        )
    });
    batch
}

/// Measures both solvers on one batch circuit.
///
/// Every timed run is appended to `runs` and every failed one to
/// `failures`; the returned values are the mean time per solver.
fn measure_config(
    entry: &BatchEntry,
    runs: &mut Vec<Run>,
    failures: &mut Vec<Failure>,
) -> (f64, f64) {
    let mut splice = Vec::new();
    let mut klu = Vec::new();
    [(Solvers::Splice, &mut splice), (Solvers::SpliceKlu, &mut klu)]
        .into_iter()
        .for_each(|(solver, samples)| {
            let times = time_solver(entry, solver, 2, failures);
            runs.extend(times.iter().map(|&time_ms| Run {
                class: entry.class,
                nodes: entry.config.nodes,
                edges: entry.config.edges,
                seed: entry.seed,
                solver,
                time_ms,
            }));
            samples.extend(times);
        });
    (mean(&splice), mean(&klu))
}

/// Measures one batch circuit, prints it and returns the winning solver.
fn report_config(
    entry: &BatchEntry,
    runs: &mut Vec<Run>,
    failures: &mut Vec<Failure>,
) -> &'static str {
    let (splice, klu) = measure_config(entry, runs, failures);
    let winner = match (splice.is_nan(), klu.is_nan()) {
        (true, true) => "both-failed",
        (true, false) => "splice-klu",
        (false, true) => "splice",
        (false, false) if splice <= klu => "splice",
        (false, false) => "splice-klu",
    };
    println!(
        "{:<10} {:>4} {:>6.2} {splice:>12.3} {klu:>12.3} {:>7.2}",
        entry.class.name(),
        entry.config.nodes,
        entry.config.density(),
        splice / klu
    );
    winner
}

/// Print one failure line.
fn print_failure(failure: &Failure) {
    println!(
        "  {:<10} n={:<4} e/n={:<5.2} {:<10} {}",
        failure.class.name(),
        failure.nodes,
        failure.edges as f64 / failure.nodes as f64,
        failure.solver.name(),
        failure.error
    );
}

/// [Bench] Monte Carlo comparison of the solvers over a generated batch
///
/// **Given** a batch of random circuits written by `monte_carlo_generate`
/// **When** every circuit runs through the full pipeline with each solver
/// **Then** the times, the winner per circuit and every failure are printed
/// and appended to the report CSVs
#[test]
#[ignore = "manual benchmark - run with --release --ignored --nocapture"]
fn monte_carlo_bench() {
    let report_dir = std::env::var("SPLICE_MC_REPORT_DIR")
        .unwrap_or_else(|_| "reports/monte-carlo".to_string());
    let input_dir =
        std::env::var("SPLICE_MC_INPUT_DIR").unwrap_or_else(|_| report_dir.clone());
    let batch = load_batch(Path::new(&input_dir));
    if batch.is_empty() {
        println!("no netlists in {input_dir} - run monte_carlo_generate first");
        return;
    }

    let mut runs: Vec<Run> = Vec::new();
    let mut failures: Vec<Failure> = Vec::new();
    let mut wins: BTreeMap<&'static str, usize> = BTreeMap::new();
    println!(
        "{:<10} {:>4} {:>6} {:>12} {:>12} {:>7}",
        "class", "n", "e/n", "splice ms", "splice-klu ms", "ratio"
    );
    batch.iter().for_each(|entry| {
        let winner = report_config(entry, &mut runs, &mut failures);
        *wins.entry(winner).or_insert(0) += 1;
    });
    println!("wins: {wins:?}");
    println!("failures: {}", failures.len());
    failures.iter().for_each(print_failure);
    write_runs(&report_dir, &runs);
    write_failures(&report_dir, &failures);
}

/// Append every timed run to `runs.csv` in `dir`.
///
/// The header is written only for a new (or empty) file, so repeated runs
/// accumulate into one dataset.
fn write_runs(dir: &str, runs: &[Run]) {
    use std::io::Write;

    let path = Path::new(dir).join("runs.csv");
    let fresh = std::fs::metadata(&path).map_or(true, |meta| meta.len() == 0);
    let mut csv = String::new();
    if fresh {
        csv.push_str("class,nodes,edges,e_per_n,seed,solver,time_ms\n");
    }
    runs.iter().for_each(|run| {
        csv.push_str(&run.csv_row());
        csv.push('\n');
    });
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .expect("open runs csv");
    file.write_all(csv.as_bytes()).expect("append runs csv");
    println!("runs appended: {}", path.display());
}

/// Append every failed run to `failures.csv` in `dir`.
fn write_failures(dir: &str, failures: &[Failure]) {
    use std::io::Write;

    if failures.is_empty() {
        return;
    }
    let path = Path::new(dir).join("failures.csv");
    let fresh = std::fs::metadata(&path).map_or(true, |meta| meta.len() == 0);
    let mut csv = String::new();
    if fresh {
        csv.push_str("class,nodes,edges,e_per_n,seed,solver,error\n");
    }
    failures.iter().for_each(|failure| {
        csv.push_str(&failure.csv_row());
        csv.push('\n');
    });
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .expect("open failures csv");
    file.write_all(csv.as_bytes()).expect("append failures csv");
    println!("failures appended: {}", path.display());
}
