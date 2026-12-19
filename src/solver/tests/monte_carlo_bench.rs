//! Monte Carlo benchmark over random circuits.
//!
//! Draws random circuits - random size, density, topology and element
//! values - for the linear, nonlinear and reactive classes, runs each
//! through the full simulation pipeline with both in-house solvers and
//! reports the timings. Run with
//! `cargo test --release --lib monte_carlo_bench -- --ignored --nocapture`.
//!
//! `SPLICE_MC_REPORT_DIR` saves the inputs (netlists) and outputs under that
//! directory: `runs.csv` gets one row per successful timed run and
//! `failures.csv` one row per failed run with its error.
//! `SPLICE_MC_SAMPLES` circuits are drawn per class (default 9) with
//! log-uniform `n` between `SPLICE_MC_NODES_MIN`/`SPLICE_MC_NODES_MAX`
//! (default 20/400) and uniform density `e/n` between
//! `SPLICE_MC_DENSITY_MIN`/`SPLICE_MC_DENSITY_MAX` (default 1.0/6.0).
//! `SPLICE_MC_RUN_SEED` reproduces a run (the seed is printed otherwise).

use std::collections::BTreeMap;
use std::time::Instant;

use rand::prelude::*;
use rand::rngs::StdRng;

use crate::frontends::create_simulation_from_spice;
use crate::sim::options::SimulationOption;
use crate::solver::Solvers;

/// Circuit flavor of one generated netlist.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Class {
    Linear,
    Nonlinear,
    Reactive,
}

impl Class {
    /// Every class.
    const ALL: [Self; 3] = [Self::Linear, Self::Nonlinear, Self::Reactive];

    /// Display name.
    const fn name(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Nonlinear => "nonlinear",
            Self::Reactive => "reactive",
        }
    }
}

/// Generates a random circuit netlist.
///
/// Linear circuits use resistors, nonlinear ones mix resistors and diodes,
/// reactive ones mix resistors and capacitors with a transient analysis.
fn random_netlist(seed: u64, class: Class, nodes: usize, edges: usize) -> String {
    let mut rng = StdRng::seed_from_u64(seed);
    let mut lines: Vec<String> = vec![
        "* monte carlo circuit".to_string(),
        "V1 0 1 5".to_string(),
        ".model DMOD D (is=1e-14 n=1)".to_string(),
    ];
    (0..edges).for_each(|edge| {
        let a = rng.random_range(1..=nodes);
        let b = rng.random_range(1..=nodes);
        if a == b {
            return;
        }
        let roll = rng.random_range(0..10);
        let value = 10.0 * f64::from(rng.random_range(1..100));
        let element = match class {
            Class::Linear => format!("R{edge} {a} {b} {value}"),
            Class::Nonlinear if roll < 4 => format!("D{edge} {a} {b} DMOD"),
            Class::Nonlinear => format!("R{edge} {a} {b} {value}"),
            Class::Reactive if roll < 4 => format!("C{edge} {a} {b} 1n"),
            Class::Reactive => format!("R{edge} {a} {b} {value}"),
        };
        lines.push(element);
    });
    lines.push(match class {
        Class::Reactive => ".tran 1u 20u".to_string(),
        Class::Linear | Class::Nonlinear => ".op".to_string(),
    });
    lines.join("\n") + "\n"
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
    /// Record one failed run.
    fn new(class: Class, config: &Config, seed: u64, solver: Solvers, error: String) -> Self {
        Self {
            class,
            nodes: config.nodes,
            edges: config.edges,
            seed,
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

/// One sampled circuit configuration.
struct Config {
    nodes: usize,
    edges: usize,
}

impl Config {
    /// Average elements per node.
    fn density(&self) -> f64 {
        self.edges as f64 / self.nodes as f64
    }
}

/// Single-value environment override.
fn env_param<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|raw| raw.trim().parse().ok())
        .unwrap_or(default)
}

/// Draw a random configuration: log-uniform size, uniform density.
///
/// Log-uniform size spreads the samples evenly over the decades, so most
/// circuits stay small and cheap while the large ones still appear.
fn random_config(
    rng: &mut StdRng,
    nodes_min: usize,
    nodes_max: usize,
    density_min: f64,
    density_max: f64,
) -> Config {
    let span = nodes_max as f64 / nodes_min as f64;
    let scale: f64 = rng.random_range(0.0..=1.0);
    let nodes = (nodes_min as f64 * span.powf(scale)).round() as usize;
    let density: f64 = rng.random_range(density_min..=density_max);
    Config {
        nodes,
        edges: (nodes as f64 * density).round() as usize,
    }
}

/// Runs the netlist `repeats` times with one solver, returning every time.
///
/// Failed runs are pushed to `failures` with their error message instead of
/// being silently dropped.
fn time_solver(
    netlist: &str,
    class: Class,
    config: &Config,
    seed: u64,
    solver: Solvers,
    repeats: usize,
    failures: &mut Vec<Failure>,
) -> Vec<f64> {
    let outcomes: Vec<Result<f64, String>> = (0..repeats)
        .map(|_| time_once(netlist, solver))
        .collect();
    outcomes
        .iter()
        .filter_map(|outcome| outcome.as_ref().err())
        .for_each(|error| failures.push(Failure::new(class, config, seed, solver, error.clone())));
    outcomes.into_iter().filter_map(Result::ok).collect()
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

/// Mean of the samples (NaN when empty).
fn mean(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        f64::NAN
    } else {
        samples.iter().sum::<f64>() / samples.len() as f64
    }
}

/// Save a generated netlist when `SPLICE_MC_REPORT_DIR` is set.
///
/// `reports/` is the conventional target for generated artifacts:
/// `SPLICE_MC_REPORT_DIR=reports/monte-carlo` writes every benchmark input
/// next to the captured output.
fn save_netlist(class: Class, nodes: usize, edges: usize, seed: u64, netlist: &str) {
    let Some(dir) = std::env::var_os("SPLICE_MC_REPORT_DIR") else {
        return;
    };
    let path = std::path::Path::new(&dir).join(format!(
        "{}-n{nodes}-e{edges}-s{seed}.cir",
        class.name()
    ));
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create report dir");
    }
    std::fs::write(&path, netlist).expect("write netlist");
}

/// Measures both solvers on one sampled circuit.
///
/// Every timed run is appended to `runs` and every failed one to
/// `failures`; the returned values are the mean time per solver.
fn measure_config(
    class: Class,
    config: &Config,
    seed: u64,
    runs: &mut Vec<Run>,
    failures: &mut Vec<Failure>,
) -> (f64, f64) {
    let netlist = random_netlist(seed, class, config.nodes, config.edges);
    save_netlist(class, config.nodes, config.edges, seed, &netlist);
    let mut splice = Vec::new();
    let mut klu = Vec::new();
    [(Solvers::Splice, &mut splice), (Solvers::SpliceKlu, &mut klu)]
        .into_iter()
        .for_each(|(solver, samples)| {
            let times = time_solver(&netlist, class, config, seed, solver, 2, failures);
            runs.extend(times.iter().map(|&time_ms| Run {
                class,
                nodes: config.nodes,
                edges: config.edges,
                seed,
                solver,
                time_ms,
            }));
            samples.extend(times);
        });
    (mean(&splice), mean(&klu))
}

/// [Bench] Monte Carlo comparison of the solvers over random circuits
///
/// **Given** random linear, nonlinear and reactive circuits with random
/// sizes, densities, topologies and element values
/// **When** every circuit runs through the full pipeline with each solver
/// **Then** the times and the winner per sampled circuit are printed
#[test]
#[ignore = "manual benchmark - run with --release --ignored --nocapture"]
fn monte_carlo_bench() {
    let samples = env_param("SPLICE_MC_SAMPLES", 9usize);
    let nodes_min = env_param("SPLICE_MC_NODES_MIN", 20usize);
    let nodes_max = env_param("SPLICE_MC_NODES_MAX", 400usize);
    let density_min = env_param("SPLICE_MC_DENSITY_MIN", 1.0f64);
    let density_max = env_param("SPLICE_MC_DENSITY_MAX", 6.0f64);
    let run_seed = env_param("SPLICE_MC_RUN_SEED", rand::rng().random::<u64>());

    println!("run seed: {run_seed} (set SPLICE_MC_RUN_SEED to reproduce)");
    let mut rng = StdRng::seed_from_u64(run_seed);
    let mut runs: Vec<Run> = Vec::new();
    let mut failures: Vec<Failure> = Vec::new();
    let mut wins: BTreeMap<&'static str, usize> = BTreeMap::new();
    println!(
        "{:<10} {:>4} {:>6} {:>12} {:>12} {:>7}",
        "class", "n", "e/n", "splice ms", "splice-klu ms", "ratio"
    );
    Class::ALL.iter().for_each(|&class| {
        (0..samples).for_each(|sample| {
            let config = random_config(
                &mut rng,
                nodes_min,
                nodes_max,
                density_min,
                density_max,
            );
            // Unique topology seed per (run, class, sample).
            let seed = run_seed ^ ((sample as u64) << 8) ^ (class as u64);
            let winner = report_config(class, &config, seed, &mut runs, &mut failures);
            *wins.entry(winner).or_insert(0) += 1;
        });
    });
    println!("wins: {wins:?}");
    println!("failures: {}", failures.len());
    failures.iter().for_each(|failure| {
        println!(
            "  {:<10} n={:<4} e/n={:<5.2} {:<10} {}",
            failure.class.name(),
            failure.nodes,
            failure.edges as f64 / failure.nodes as f64,
            failure.solver.name(),
            failure.error
        );
    });
    write_runs(&runs);
    write_failures(&failures);
}

/// Measures one sampled circuit, prints it and returns the winning solver.
fn report_config(
    class: Class,
    config: &Config,
    seed: u64,
    runs: &mut Vec<Run>,
    failures: &mut Vec<Failure>,
) -> &'static str {
    let (splice, klu) = measure_config(class, config, seed, runs, failures);
    let winner = if splice <= klu { "splice" } else { "splice-klu" };
    println!(
        "{:<10} {:>4} {:>6.2} {splice:>12.3} {klu:>12.3} {:>7.2}",
        class.name(),
        config.nodes,
        config.density(),
        splice / klu
    );
    winner
}

/// Append every timed run to `runs.csv` when `SPLICE_MC_REPORT_DIR` is set.
///
/// The header is written only for a new (or empty) file, so repeated runs
/// accumulate into one dataset.
fn write_runs(runs: &[Run]) {
    use std::io::Write;

    let Some(dir) = std::env::var_os("SPLICE_MC_REPORT_DIR") else {
        return;
    };
    let path = std::path::Path::new(&dir).join("runs.csv");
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

/// Append every failed run to `failures.csv` when `SPLICE_MC_REPORT_DIR` is set.
fn write_failures(failures: &[Failure]) {
    use std::io::Write;

    let Some(dir) = std::env::var_os("SPLICE_MC_REPORT_DIR") else {
        return;
    };
    if failures.is_empty() {
        return;
    }
    let path = std::path::Path::new(&dir).join("failures.csv");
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
