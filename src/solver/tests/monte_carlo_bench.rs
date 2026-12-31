//! Monte Carlo benchmark over a generated batch of random circuits.
//!
//! Reads the netlists written by `monte_carlo_generate` from
//! `SPLICE_MC_INPUT_DIR` (default: `SPLICE_MC_REPORT_DIR`, itself defaulting
//! to `reports/monte-carlo`), runs each through the full simulation pipeline
//! with both in-house solvers and appends to the report dir: `runs.csv` (one
//! row per successful timed run), `points.csv` (the solution point count of
//! each run - timesteps for TRAN, frequency points for AC - the runtime
//! normalizer) and `failures.csv` (one row per failed run with its error).
//!
//! Run with
//! `cargo test --release --lib monte_carlo_bench -- --ignored --nocapture`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Instant;

use super::monte_carlo_common::{Class, Config, parse_name};
use crate::frontends::create_simulation_from_spice;
use crate::sim::options::SimulationOption;
use crate::sim::simulation_result::{Sim, SimulationResults};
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
    /// Solution points of the analysis (timesteps for TRAN, frequencies for AC,
    /// sweep points for DC, 1 for OP) - the normalizer for the time.
    points: usize,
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

    /// CSV row: `class,nodes,edges,e_per_n,seed,solver,points`.
    fn points_row(&self) -> String {
        let e_per_n = self.edges as f64 / self.nodes as f64;
        format!(
            "{},{},{},{e_per_n:.3},{},{},{}",
            self.class.name(),
            self.nodes,
            self.edges,
            self.seed,
            self.solver.name(),
            self.points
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

/// Number of solution points of a result.
///
/// TRAN counts timesteps, AC frequency points, DC sweep points, OP one point.
/// Dividing the runtime by it makes runs of different analyses comparable.
fn data_points(results: &SimulationResults) -> usize {
    results
        .results
        .iter()
        .map(|sim| match sim {
            Sim::Op(_) => 1,
            Sim::Dc(dc) => dc.steps.len(),
            Sim::Tran(points) => points.len(),
            Sim::Ac(points) => points.len(),
            Sim::Noise(points) => points.points.len(),
        })
        .sum()
}

/// One timed run; returns the elapsed milliseconds and the data point count,
/// or the error message.
fn time_once(netlist: &str, solver: Solvers) -> Result<(f64, usize), String> {
    let mut simulation =
        create_simulation_from_spice(netlist).map_err(|error| format!("parse: {error}"))?;
    simulation.options.push(SimulationOption::Solver(solver));
    let start = Instant::now();
    let results = SimulationResults::try_from(simulation).map_err(|error| error.to_string())?;
    let time_ms = start.elapsed().as_secs_f64() * 1e3;
    Ok((time_ms, data_points(&results)))
}

/// Runs one batch circuit `repeats` times with one solver, returning every
/// time and point count. Failed runs are pushed to `failures`.
fn time_solver(
    entry: &BatchEntry,
    solver: Solvers,
    repeats: usize,
    failures: &mut Vec<Failure>,
) -> Vec<(f64, usize)> {
    let outcomes: Vec<Result<(f64, usize), String>> = (0..repeats)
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
    [
        (Solvers::Splice, &mut splice),
        (Solvers::SpliceKlu, &mut klu),
    ]
    .into_iter()
    .for_each(|(solver, samples)| {
        let times = time_solver(entry, solver, 2, failures);
        runs.extend(times.iter().map(|&(time_ms, points)| Run {
            class: entry.class,
            nodes: entry.config.nodes,
            edges: entry.config.edges,
            seed: entry.seed,
            solver,
            time_ms,
            points,
        }));
        samples.extend(times.iter().map(|&(time_ms, _)| time_ms));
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

/// Records one CSV row's `(seed, solver)` pair if it names a bench solver.
fn record_row(
    covered: &mut BTreeMap<u64, BTreeSet<&'static str>>,
    bench_solvers: &[&'static str],
    line: &str,
) {
    // `class,nodes,edges,e_per_n,seed,solver,...` - split from the left
    // only: the trailing error field is quoted and may itself contain
    // commas.
    let fields: Vec<&str> = line.split(',').collect();
    if fields.len() < 6 {
        return;
    }
    let Ok(seed) = fields[4].parse::<u64>() else {
        return;
    };
    if let Some(&solver) = bench_solvers.iter().find(|&&s| s == fields[5]) {
        covered.entry(seed).or_default().insert(solver);
    }
}

/// Seeds already fully recorded in the report CSVs, with the solver names
/// that have a run or failure row.
///
/// A circuit counts as recorded once every bench solver appears for its seed
/// in `runs.csv` or `failures.csv` - both are flushed per circuit, so a
/// resumed run can skip everything completed before the interruption.
fn recorded_seeds(dir: &str) -> BTreeMap<u64, BTreeSet<&'static str>> {
    let bench_solvers = [Solvers::Splice.name(), Solvers::SpliceKlu.name()];
    let mut covered: BTreeMap<u64, BTreeSet<&'static str>> = BTreeMap::new();
    ["runs.csv", "failures.csv"]
        .iter()
        .filter_map(|name| std::fs::read_to_string(Path::new(dir).join(name)).ok())
        .flat_map(|contents| {
            contents
                .lines()
                .skip(1)
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .for_each(|line| record_row(&mut covered, &bench_solvers, &line));
    covered
}

/// [Bench] Monte Carlo comparison of the solvers over a generated batch
///
/// **Given** a batch of random circuits written by `monte_carlo_generate`
/// **When** every circuit runs through the full pipeline with each solver
/// **Then** the times, the winner per circuit and every failure are printed
/// and appended to the report CSVs
///
/// **Characterization**
/// - Ignored benchmark: prints timings and writes CSVs; no assertion, so it cannot fail.
/// - Resume: circuits whose seed is already fully recorded in the report
///   CSVs (every bench solver has a run or failure row) are skipped.
///
/// Tags: [resource,solver,needs-oracle]
#[test]
#[ignore = "manual benchmark - run with --release --ignored --nocapture"]
fn monte_carlo_bench() {
    let report_dir =
        std::env::var("SPLICE_MC_REPORT_DIR").unwrap_or_else(|_| "reports/monte-carlo".to_string());
    let input_dir = std::env::var("SPLICE_MC_INPUT_DIR").unwrap_or_else(|_| report_dir.clone());
    let batch = load_batch(Path::new(&input_dir));
    if batch.is_empty() {
        println!("no netlists in {input_dir} - run monte_carlo_generate first");
        return;
    }
    let recorded = recorded_seeds(&report_dir);

    let mut wins: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut skipped = 0usize;
    println!(
        "{:<10} {:>4} {:>6} {:>12} {:>12} {:>7}",
        "class", "n", "e/n", "splice ms", "splice-klu ms", "ratio"
    );
    batch.iter().for_each(|entry| {
        // Resume: skip circuits every bench solver already recorded.
        let complete = recorded.get(&entry.seed).is_some_and(|covered| {
            covered.contains(Solvers::Splice.name()) && covered.contains(Solvers::SpliceKlu.name())
        });
        if complete {
            skipped += 1;
            return;
        }
        let mut runs: Vec<Run> = Vec::new();
        let mut failures: Vec<Failure> = Vec::new();
        let winner = report_config(entry, &mut runs, &mut failures);
        *wins.entry(winner).or_insert(0) += 1;
        failures.iter().for_each(print_failure);
        // Flush per circuit: an interrupted run loses at most this circuit.
        write_runs(&report_dir, &runs);
        write_points(&report_dir, &runs);
        write_failures(&report_dir, &failures);
    });
    println!("wins: {wins:?}");
    if skipped > 0 {
        println!("skipped {skipped} already recorded circuits (resume)");
    }
}

/// Append rows to `name` in `dir`, writing `header` only for a new file.
fn append_csv(dir: &str, name: &str, header: &str, rows: &[String]) {
    use std::io::Write;

    if rows.is_empty() {
        return;
    }
    let path = Path::new(dir).join(name);
    let fresh = std::fs::metadata(&path).map_or(true, |meta| meta.len() == 0);
    let mut csv = String::new();
    if fresh {
        csv.push_str(header);
        csv.push('\n');
    }
    rows.iter().for_each(|row| {
        csv.push_str(row);
        csv.push('\n');
    });
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .expect("open csv");
    file.write_all(csv.as_bytes()).expect("append csv");
    println!("appended: {}", path.display());
}

/// Append every timed run to `runs.csv` in `dir`.
fn write_runs(dir: &str, runs: &[Run]) {
    let rows: Vec<String> = runs.iter().map(Run::csv_row).collect();
    append_csv(
        dir,
        "runs.csv",
        "class,nodes,edges,e_per_n,seed,solver,time_ms",
        &rows,
    );
}

/// Append the solution point count of every timed run to `points.csv` in
/// `dir` - the normalizer for the runtime (timesteps, frequency points, ...).
fn write_points(dir: &str, runs: &[Run]) {
    let rows: Vec<String> = runs.iter().map(Run::points_row).collect();
    append_csv(
        dir,
        "points.csv",
        "class,nodes,edges,e_per_n,seed,solver,points",
        &rows,
    );
}

/// Append every failed run to `failures.csv` in `dir`.
fn write_failures(dir: &str, failures: &[Failure]) {
    let rows: Vec<String> = failures.iter().map(Failure::csv_row).collect();
    append_csv(
        dir,
        "failures.csv",
        "class,nodes,edges,e_per_n,seed,solver,error",
        &rows,
    );
}
