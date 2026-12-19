//! Monte Carlo benchmark over random circuits.
//!
//! Generates random linear, nonlinear and reactive circuits at several
//! sizes and sparsities, runs each through the full simulation pipeline
//! with several solvers and reports the timings. Run with
//! `cargo test --release --lib monte_carlo_bench -- --ignored --nocapture`.
//!
//! `SPLICE_MC_REPORT_DIR` saves the inputs (netlists) and outputs
//! (`runs.csv`, one row per timed run) under that directory.
//! `SPLICE_MC_NODES`, `SPLICE_MC_EDGES_PER_10` and `SPLICE_MC_SEEDS`
//! override the swept grid for quick runs.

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

/// Parse a comma-separated environment override (default list otherwise).
fn env_list<T: std::str::FromStr + Clone>(name: &str, default: &[T]) -> Vec<T> {
    std::env::var(name).map_or_else(
        |_| default.to_vec(),
        |raw| {
            raw.split(',')
                .filter_map(|item| item.trim().parse().ok())
                .collect()
        },
    )
}

/// Runs the netlist `repeats` times with one solver, returning every time.
fn time_solver(netlist: &str, solver: Solvers, repeats: usize) -> Vec<f64> {
    (0..repeats)
        .filter_map(|_| {
            let mut simulation = create_simulation_from_spice(netlist).ok()?;
            simulation.options.push(SimulationOption::Solver(solver));
            let start = Instant::now();
            let results = crate::SimulationResults::try_from(simulation).ok()?;
            let _ = results.results.len();
            Some(start.elapsed().as_secs_f64() * 1e3)
        })
        .collect()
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

/// Measures both solvers on one configuration over several seeds.
///
/// Every timed run is appended to `runs`; the returned means come from each
/// run's best time.
fn measure_config(
    class: Class,
    nodes: usize,
    edges_per_10: usize,
    seeds: &[u64],
    runs: &mut Vec<Run>,
) -> (f64, f64) {
    let edges = nodes * edges_per_10 / 10;
    let mut splice = Vec::new();
    let mut klu = Vec::new();
    seeds.iter().for_each(|&seed| {
        let netlist = random_netlist(seed, class, nodes, edges);
        save_netlist(class, nodes, edges, seed, &netlist);
        [(Solvers::Splice, &mut splice), (Solvers::SpliceKlu, &mut klu)]
            .into_iter()
            .for_each(|(solver, samples)| {
                let times = time_solver(&netlist, solver, 2);
                runs.extend(times.iter().map(|&time_ms| Run {
                    class,
                    nodes,
                    edges,
                    seed,
                    solver,
                    time_ms,
                }));
                samples.extend(times.iter().copied().reduce(f64::min));
            });
    });
    (mean(&splice), mean(&klu))
}

/// [Bench] Monte Carlo comparison of the solvers over random circuits
///
/// **Given** random linear, nonlinear and reactive circuits at several
/// sizes and sparsities (3 seeds each)
/// **When** every circuit runs through the full pipeline with each solver
/// **Then** the mean times and the winner per configuration are printed
#[test]
#[ignore = "manual benchmark - run with --release --ignored --nocapture"]
fn monte_carlo_bench() {
    let nodes_list = env_list("SPLICE_MC_NODES", &[50usize, 150, 400]);
    let edges_list = env_list("SPLICE_MC_EDGES_PER_10", &[15usize, 30, 60]);
    let seeds = env_list("SPLICE_MC_SEEDS", &[0u64, 1, 2]);

    let mut runs: Vec<Run> = Vec::new();
    let mut wins: BTreeMap<&'static str, usize> = BTreeMap::new();
    println!(
        "{:<10} {:>4} {:>6} {:>12} {:>12} {:>7}",
        "class", "n", "e/n", "splice ms", "splice-klu ms", "ratio"
    );
    Class::ALL.iter().for_each(|&class| {
        nodes_list.iter().for_each(|&nodes| {
            edges_list.iter().for_each(|&edges_per_10| {
                let winner = report_config(class, nodes, edges_per_10, &seeds, &mut runs);
                *wins.entry(winner).or_insert(0) += 1;
            });
        });
    });
    println!("wins: {wins:?}");
    write_runs(&runs);
}

/// Measures one configuration, prints it and returns the winning solver.
fn report_config(
    class: Class,
    nodes: usize,
    edges_per_10: usize,
    seeds: &[u64],
    runs: &mut Vec<Run>,
) -> &'static str {
    let (splice, klu) = measure_config(class, nodes, edges_per_10, seeds, runs);
    let winner = if splice <= klu { "splice" } else { "splice-klu" };
    println!(
        "{:<10} {:>4} {:>6.1} {splice:>12.3} {klu:>12.3} {:>7.2}",
        class.name(),
        nodes,
        edges_per_10 as f64 / 10.0,
        splice / klu
    );
    winner
}

/// Write every timed run as CSV when `SPLICE_MC_REPORT_DIR` is set.
fn write_runs(runs: &[Run]) {
    let Some(dir) = std::env::var_os("SPLICE_MC_REPORT_DIR") else {
        return;
    };
    let path = std::path::Path::new(&dir).join("runs.csv");
    let mut csv = String::from("class,nodes,edges,e_per_n,seed,solver,time_ms\n");
    runs.iter().for_each(|run| {
        csv.push_str(&run.csv_row());
        csv.push('\n');
    });
    std::fs::write(&path, csv).expect("write runs csv");
    println!("runs written: {}", path.display());
}
