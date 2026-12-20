//! Shared pieces of the Monte Carlo benchmark pair.
//!
//! [`super::monte_carlo_generate`] writes a batch of random circuit netlists;
//! [`super::monte_carlo_bench`] runs them. Both agree on the file-name
//! convention `{class}-n{nodes}-e{edges}-s{seed}.cir`.

use rand::prelude::*;
use rand::rngs::StdRng;

/// Circuit flavor of one generated netlist.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    Linear,
    Nonlinear,
    Reactive,
    /// Resistors, diodes and capacitors with a transient analysis.
    Mixed,
}

impl Class {
    /// Every class.
    pub const ALL: [Self; 4] = [Self::Linear, Self::Nonlinear, Self::Reactive, Self::Mixed];

    /// Display name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Nonlinear => "nonlinear",
            Self::Reactive => "reactive",
            Self::Mixed => "mixed",
        }
    }

    /// Parse the display name.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|class| class.name() == name)
    }
}

/// One sampled circuit configuration.
pub struct Config {
    pub nodes: usize,
    pub edges: usize,
}

impl Config {
    /// Average elements per node.
    pub fn density(&self) -> f64 {
        self.edges as f64 / self.nodes as f64
    }
}

/// Classes selected by `SPLICE_MC_CLASSES` (comma-separated names, all by
/// default).
pub fn selected_classes() -> Vec<Class> {
    let classes: Vec<Class> = std::env::var("SPLICE_MC_CLASSES")
        .unwrap_or_default()
        .split(',')
        .filter_map(|name| Class::from_name(name.trim()))
        .collect();
    if classes.is_empty() {
        Class::ALL.to_vec()
    } else {
        classes
    }
}

/// Single-value environment override.
pub fn env_param<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|raw| raw.trim().parse().ok())
        .unwrap_or(default)
}

/// Draw a random configuration: log-uniform size, uniform density.
///
/// Log-uniform size spreads the samples evenly over the decades, so most
/// circuits stay small and cheap while the large ones still appear.
pub fn random_config(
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

/// Generates a random circuit netlist.
///
/// Linear circuits use resistors, nonlinear ones mix resistors and diodes,
/// reactive ones mix resistors and capacitors with a transient analysis.
pub fn random_netlist(seed: u64, class: Class, nodes: usize, edges: usize) -> String {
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
            Class::Mixed if roll < 2 => format!("D{edge} {a} {b} DMOD"),
            Class::Mixed if roll < 5 => format!("C{edge} {a} {b} 1n"),
            Class::Mixed => format!("R{edge} {a} {b} {value}"),
        };
        lines.push(element);
    });
    lines.push(match class {
        Class::Reactive | Class::Mixed => ".tran 1u 20u".to_string(),
        Class::Linear | Class::Nonlinear => ".op".to_string(),
    });
    lines.join("\n") + "\n"
}

/// Save a netlist to `dir`, named after its configuration.
pub fn save_netlist(
    dir: &std::path::Path,
    class: Class,
    config: &Config,
    seed: u64,
    netlist: &str,
) {
    let path = dir.join(format!(
        "{}-n{}-e{}-s{seed}.cir",
        class.name(),
        config.nodes,
        config.edges
    ));
    std::fs::create_dir_all(dir).expect("create report dir");
    std::fs::write(&path, netlist).expect("write netlist");
}

/// Parse a batch file name back into `(class, config, seed)`.
pub fn parse_name(stem: &str) -> Option<(Class, Config, u64)> {
    let mut parts = stem.split('-');
    let class = Class::from_name(parts.next()?)?;
    let nodes = parts.next()?.strip_prefix('n')?.parse().ok()?;
    let edges = parts.next()?.strip_prefix('e')?.parse().ok()?;
    let seed = parts.next()?.strip_prefix('s')?.parse().ok()?;
    Some((class, Config { nodes, edges }, seed))
}
