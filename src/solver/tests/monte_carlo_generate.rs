//! Generates a Monte Carlo batch of random circuit netlists.
//!
//! Writes one netlist per circuit to `SPLICE_MC_REPORT_DIR` (default
//! `reports/monte-carlo`), named `{class}-n{nodes}-e{edges}-s{seed}.cir`.
//! `SPLICE_MC_SAMPLES` circuits are drawn per class (default 9) or exactly
//! `SPLICE_MC_TOTAL` across the classes selected by `SPLICE_MC_CLASSES`
//! (comma-separated names, all by default), with log-uniform `n` between
//! `SPLICE_MC_NODES_MIN`/`SPLICE_MC_NODES_MAX` (default 20/400) and uniform
//! density `e/n` between `SPLICE_MC_DENSITY_MIN`/`SPLICE_MC_DENSITY_MAX`
//! (default 1.0/6.0). `SPLICE_MC_RUN_SEED` reproduces a batch (the seed is
//! printed otherwise).
//!
//! Run with
//! `cargo test --release --lib monte_carlo_generate -- --ignored --nocapture`.

use rand::prelude::*;
use rand::rngs::StdRng;

use super::monte_carlo_common::{
    env_param, random_config, random_netlist, save_netlist, selected_classes,
};

/// [Bench] Generate a Monte Carlo batch of random circuit netlists
///
/// **Given** the configured sampling ranges
/// **When** the generator runs
/// **Then** one netlist per sampled circuit is written to the report dir
///
/// **Characterization**
/// - Ignored generator: writes netlists; no assertion on the produced batch.
///
/// Tags: [resource,solver,needs-oracle]
#[test]
#[ignore = "manual batch generation - run with --release --ignored --nocapture"]
fn monte_carlo_generate() {
    let samples = env_param("SPLICE_MC_SAMPLES", 9usize);
    // Exact batch size across the selected classes (takes precedence over SAMPLES).
    let total = env_param("SPLICE_MC_TOTAL", 0usize);
    let classes = selected_classes();
    let counts: Vec<usize> = if total == 0 {
        vec![samples; classes.len()]
    } else {
        // Spread the total over the classes; the remainder goes first.
        (0..classes.len())
            .map(|index| total / classes.len() + usize::from(index < total % classes.len()))
            .collect()
    };
    let nodes_min = env_param("SPLICE_MC_NODES_MIN", 20usize);
    let nodes_max = env_param("SPLICE_MC_NODES_MAX", 400usize);
    let density_min = env_param("SPLICE_MC_DENSITY_MIN", 1.0f64);
    let density_max = env_param("SPLICE_MC_DENSITY_MAX", 6.0f64);
    let run_seed = env_param("SPLICE_MC_RUN_SEED", rand::rng().random::<u64>());
    let dir = std::env::var("SPLICE_MC_REPORT_DIR")
        .unwrap_or_else(|_| "reports/monte-carlo".to_string());
    let dir = std::path::Path::new(&dir);

    println!("run seed: {run_seed} (set SPLICE_MC_RUN_SEED to reproduce)");
    let mut rng = StdRng::seed_from_u64(run_seed);
    classes.iter().zip(counts).for_each(|(&class, count)| {
        (0..count).for_each(|sample| {
            let config = random_config(
                &mut rng,
                nodes_min,
                nodes_max,
                density_min,
                density_max,
            );
            // Unique topology seed per (run, class, sample).
            let seed = run_seed ^ ((sample as u64) << 8) ^ (class as u64);
            let netlist = random_netlist(seed, class, config.nodes, config.edges);
            println!(
                "{:<10} n={:<4} e/n={:<5.2} seed={seed}",
                class.name(),
                config.nodes,
                config.density()
            );
            save_netlist(dir, class, &config, seed, &netlist);
        });
    });
}
