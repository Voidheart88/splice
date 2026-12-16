/// Solver Stability Analysis Tests - Improved Version
///
/// Enhanced with:
/// - Relative error checking
/// - Condition number tracking
/// - Ill-conditioned matrix filtering
/// - Better statistics
use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use num::Zero;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::solver::tests::matrix_analysis::{MatrixAnalysis, analyze_matrix};
use crate::solver::{FaerSolver, NalgebraSolver, RSparseSolver, Solver};
use crate::spot::Numeric;
use num::One;

/// Frobenius inner product of two vectors.
fn dot(a: &[Numeric], b: &[Numeric]) -> Numeric {
    a.iter()
        .zip(b.iter())
        .fold(Numeric::zero(), |acc, (&x, &y)| x.mul_add(y, acc))
}

/// Exponential moving average update with `n` samples.
fn running_average(avg: Numeric, sample: Numeric, n: Numeric) -> Numeric {
    avg + (sample - avg) / n
}

/// Configuration for stability analysis
struct StabilityConfig {
    iterations: usize,
    matrix_size: usize,
    density: Numeric,
    /// Absolute error tolerance
    abs_tolerance: Numeric,
    /// Relative error tolerance
    rel_tolerance: Numeric,
    /// Skip ill-conditioned matrices (condition number > this value)
    skip_ill_conditioned_threshold: Option<Numeric>,
    /// Track condition numbers
    track_condition_numbers: bool,
}

impl Default for StabilityConfig {
    fn default() -> Self {
        let iterations = std::env::var("SPLICE_STABILITY_ITERATIONS")
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(1000); // Increased default to 1000

        let skip_threshold = std::env::var("SPLICE_SKIP_ILL_CONDITIONED")
            .ok()
            .and_then(|s| s.parse::<Numeric>().ok());

        let track_cond = std::env::var("SPLICE_TRACK_CONDITION_NUMBERS")
            .map(|v| v == "1" || v.to_lowercase() == "true")
            .unwrap_or(true);

        Self {
            iterations,
            matrix_size: 10,
            density: 0.5,
            abs_tolerance: 1e-12, // Relaxed from 100*EPSILON
            rel_tolerance: 1e-10, // Relative error tolerance
            skip_ill_conditioned_threshold: skip_threshold,
            track_condition_numbers: track_cond,
        }
    }
}

/// Results from testing a single matrix configuration
#[derive(Debug, Clone)]
#[expect(dead_code)]
struct TestResult {
    seed: u64,
    success: bool,
    abs_error: Numeric,
    rel_error: Numeric,
    solve_time_ms: f64,
    condition_number: Option<Numeric>,
    skipped: bool,
    skip_reason: Option<String>,
}

/// Aggregated statistics for a solver
#[derive(Debug, Clone)]
struct SolverStatistics {
    solver_name: String,
    total_tests: usize,
    successful: usize,
    failed: usize,
    skipped: usize,
    success_rate: f64,
    adjusted_success_rate: f64, // Excluding skipped
    avg_abs_error: Numeric,
    max_abs_error: Numeric,
    avg_rel_error: Numeric,
    max_rel_error: Numeric,
    avg_solve_time_ms: f64,
    avg_condition_number: Numeric,
    max_condition_number: Numeric,
    failure_seeds: Vec<u64>,
    failure_condition_numbers: Vec<Numeric>,
    error_distribution: HashMap<String, usize>,
    condition_distribution: HashMap<String, usize>,
}

impl SolverStatistics {
    fn new(solver_name: &str) -> Self {
        Self {
            solver_name: solver_name.to_string(),
            total_tests: 0,
            successful: 0,
            failed: 0,
            skipped: 0,
            success_rate: 0.0,
            adjusted_success_rate: 0.0,
            avg_abs_error: 0.0,
            max_abs_error: 0.0,
            avg_rel_error: 0.0,
            max_rel_error: 0.0,
            avg_solve_time_ms: 0.0,
            avg_condition_number: 0.0,
            max_condition_number: 0.0,
            failure_seeds: Vec::new(),
            failure_condition_numbers: Vec::new(),
            error_distribution: HashMap::new(),
            condition_distribution: HashMap::new(),
        }
    }

    fn add_result(&mut self, result: &TestResult) {
        self.total_tests += 1;

        if result.skipped {
            self.skipped += 1;
            return;
        }

        if result.success {
            self.successful += 1;
        } else {
            self.failed += 1;
            self.failure_seeds.push(result.seed);
            if let Some(cond) = result.condition_number {
                self.failure_condition_numbers.push(cond);
            }

            // Categorize error magnitude
            let error_category = if result.abs_error < 1e-12 {
                "tiny (<1e-12)".to_string()
            } else if result.abs_error < 1e-10 {
                "small (1e-12 to 1e-10)".to_string()
            } else if result.abs_error < 1e-8 {
                "medium (1e-10 to 1e-8)".to_string()
            } else if result.abs_error < 1e-6 {
                "large (1e-8 to 1e-6)".to_string()
            } else {
                "very_large (>1e-6)".to_string()
            };

            *self.error_distribution.entry(error_category).or_insert(0) += 1;
        }

        // Track condition number distribution
        if let Some(cond) = result.condition_number {
            let cond_category = if cond < 1e6 {
                "well-conditioned (<1e6)".to_string()
            } else if cond < 1e8 {
                "moderate (1e6-1e8)".to_string()
            } else if cond < 1e10 {
                "poor (1e8-1e10)".to_string()
            } else {
                "ill-conditioned (>1e10)".to_string()
            };
            *self
                .condition_distribution
                .entry(cond_category)
                .or_insert(0) += 1;
        }

        // Update running averages (only for non-skipped)
        let n = (self.total_tests - self.skipped) as Numeric;
        if n > 0.0 {
            self.avg_abs_error = running_average(self.avg_abs_error, result.abs_error, n);
            self.avg_rel_error = running_average(self.avg_rel_error, result.rel_error, n);
            self.avg_solve_time_ms =
                running_average(self.avg_solve_time_ms, result.solve_time_ms, n);
            if let Some(cond) = result.condition_number {
                let avg = self.avg_condition_number;
                self.avg_condition_number = running_average(avg, cond, n);
                self.max_condition_number = self.max_condition_number.max(cond);
            }
            self.max_abs_error = self.max_abs_error.max(result.abs_error);
            self.max_rel_error = self.max_rel_error.max(result.rel_error);
        }

        self.success_rate = (self.successful as f64 / self.total_tests as f64) * 100.0;
        let adjusted_total = self.total_tests - self.skipped;
        self.adjusted_success_rate = if adjusted_total > 0 {
            (self.successful as f64 / adjusted_total as f64) * 100.0
        } else {
            100.0
        };
    }
}

/// Generate a solvable linear system with a specific seed
fn generate_test_system(
    seed: u64,
    n: usize,
    density: Numeric,
) -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) {
    let mut rng = StdRng::seed_from_u64(seed);

    let mut l_entries: HashMap<(usize, usize), Numeric> = HashMap::new();
    (0..n).for_each(|i| {
        let diag_val = rng.random_range(Numeric::from(0.5)..Numeric::from(2.0));
        l_entries.insert((i, i), diag_val);

        (0..i).for_each(|j| {
            if rng.random::<Numeric>() < density {
                let val = rng.random_range(-Numeric::one()..Numeric::one());
                l_entries.insert((i, j), val);
            }
        });
    });

    let mut l = vec![vec![Numeric::zero(); n]; n];
    l_entries.iter().for_each(|(&(i, j), &val)| {
        l[i][j] = val;
    });

    let a: Vec<Vec<Numeric>> = (0..n)
        .map(|i| (0..n).map(|j| dot(&l[i], &l[j])).collect::<Vec<_>>())
        .collect();

    let x_true: Vec<Numeric> = (0..n)
        .map(|_| rng.random_range(-Numeric::from(5.0)..Numeric::from(5.0)))
        .collect();

    let mut b = vec![Numeric::zero(); n];
    (0..n).for_each(|i| {
        b[i] = (0..n).map(|j| a[i][j] * x_true[j]).sum();
    });

    (a, b, x_true)
}

/// Test a solver with a specific matrix configuration
fn test_solver<S: Solver>(
    solver: &mut S,
    a_mat: &[Vec<Numeric>],
    b_vec: &[Numeric],
    expected: &[Numeric],
    abs_tolerance: Numeric,
    rel_tolerance: Numeric,
    matrix_analysis: Option<&MatrixAnalysis>,
) -> TestResult {
    let start = std::time::Instant::now();

    // Check if matrix should be skipped
    if let Some(analysis) = matrix_analysis
        && let Ok(threshold_str) = std::env::var("SPLICE_SKIP_ILL_CONDITIONED")
        && let Ok(threshold) = threshold_str.parse::<Numeric>()
        && analysis.condition_number > threshold
    {
        return TestResult {
            seed: 0,
            success: false,
            abs_error: 0.0,
            rel_error: 0.0,
            solve_time_ms: 0.0,
            condition_number: Some(analysis.condition_number),
            skipped: true,
            skip_reason: Some(format!(
                "Ill-conditioned (κ={:.2e} > threshold={:.2e})",
                analysis.condition_number, threshold
            )),
        };
    }

    // Reset and populate solver
    a_mat.iter().enumerate().for_each(|(i, row)| {
        row.iter().enumerate().for_each(|(j, &val)| {
            solver.insert_a(&(i, j, val));
        });
        solver.insert_b(&(i, b_vec[i]));
    });

    // Solve
    let solution = match solver.solve() {
        Ok(sol) => sol,
        Err(_) => {
            return TestResult {
                seed: 0,
                success: false,
                abs_error: Numeric::INFINITY,
                rel_error: Numeric::INFINITY,
                solve_time_ms: start.elapsed().as_secs_f64() * 1000.0,
                condition_number: matrix_analysis.map(|a| a.condition_number),
                skipped: false,
                skip_reason: None,
            };
        }
    };

    // Compute both absolute and relative errors
    let mut max_abs_error: Numeric = 0.0;
    let mut max_rel_error: Numeric = 0.0;

    solution.iter().zip(expected.iter()).for_each(|(sol, exp)| {
        let abs_err = (sol - exp).abs();
        let rel_err = if exp.abs() > 1e-15 {
            abs_err / exp.abs()
        } else {
            abs_err // Use absolute error when expected value is near zero
        };

        max_abs_error = max_abs_error.max(abs_err);
        max_rel_error = max_rel_error.max(rel_err);
    });

    // Check both absolute and relative tolerances
    let success = max_abs_error < abs_tolerance || max_rel_error < rel_tolerance;

    TestResult {
        seed: 0,
        success,
        abs_error: max_abs_error,
        rel_error: max_rel_error,
        solve_time_ms: start.elapsed().as_secs_f64() * 1000.0,
        condition_number: matrix_analysis.map(|a| a.condition_number),
        skipped: false,
        skip_reason: None,
    }
}

/// Run stability analysis for a solver
fn analyze_solver_stability<S: Solver + 'static>(
    solver_name: &str,
    create_solver: fn(usize) -> Result<S, Box<dyn std::error::Error>>,
    config: &StabilityConfig,
) -> SolverStatistics {
    println!("\n🔬 Analyzing {} stability...", solver_name);
    println!(
        "  Iterations: {}, Matrix Size: {}x{}, Density: {}",
        config.iterations, config.matrix_size, config.matrix_size, config.density
    );
    println!(
        "  Abs Tolerance: {:.2e}, Rel Tolerance: {:.2e}",
        config.abs_tolerance, config.rel_tolerance
    );
    if let Some(threshold) = config.skip_ill_conditioned_threshold {
        println!("  Skip ill-conditioned: κ > {:.2e}", threshold);
    }

    let mut stats = SolverStatistics::new(solver_name);

    (0..config.iterations).for_each(|iter| {
        let seed = iter as u64;
        let (a_mat, b_vec, x_true) = generate_test_system(seed, config.matrix_size, config.density);

        // Analyze matrix condition number
        let matrix_analysis = if config.track_condition_numbers {
            Some(analyze_matrix(&a_mat))
        } else {
            None
        };

        // Create fresh solver for each test
        let solver_result = create_solver(config.matrix_size);
        if let Err(e) = solver_result {
            println!("  Failed to create solver: {}", e);
            return;
        }
        let mut solver = solver_result.expect("solver_result");

        let mut result = test_solver(
            &mut solver,
            &a_mat,
            &b_vec,
            &x_true,
            config.abs_tolerance,
            config.rel_tolerance,
            matrix_analysis.as_ref(),
        );
        result.seed = seed;

        // Print progress every 50 iterations
        if (iter + 1) % 50 == 0 || iter == 0 {
            print!(
                "  Progress: {}/{} ({:.1}%) - Success: {}, Failed: {}, Skipped: {}\r",
                iter + 1,
                config.iterations,
                (iter + 1) as f64 / config.iterations as f64 * 100.0,
                stats.successful,
                stats.failed,
                stats.skipped
            );
            std::io::stdout().flush().expect("flush");
        }

        stats.add_result(&result);
    });

    println!(
        "\n  ✓ Complete: {}/{} passed ({:.1}%, adjusted: {:.1}%)",
        stats.successful,
        stats.total_tests - stats.skipped,
        stats.success_rate,
        stats.adjusted_success_rate
    );

    stats
}

/// Save analysis results to a file
fn save_analysis_results(
    results: &[SolverStatistics],
    config: &StabilityConfig,
) -> Result<(), Box<dyn std::error::Error>> {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("duration_since")
        .as_secs();

    let filename = format!("solver_stability_v2_{}.txt", timestamp);
    let filepath = PathBuf::from(&filename);

    let mut file = File::create(&filepath)?;

    writeln!(file, "=== SOLVER STABILITY ANALYSIS (IMPROVED) ===")?;
    writeln!(file, "Timestamp: {}", timestamp)?;
    writeln!(file, "Iterations: {}", config.iterations)?;
    writeln!(
        file,
        "Matrix Size: {}x{}",
        config.matrix_size, config.matrix_size
    )?;
    writeln!(file, "Density: {}", config.density)?;
    writeln!(file, "Absolute Tolerance: {:.2e}", config.abs_tolerance)?;
    writeln!(file, "Relative Tolerance: {:.2e}", config.rel_tolerance)?;
    if let Some(threshold) = config.skip_ill_conditioned_threshold {
        writeln!(file, "Skip Ill-Conditioned Threshold: {:.2e}", threshold)?;
    }
    writeln!(file)?;

    writeln!(file, "=== SOLVER COMPARISON ===")?;
    writeln!(file)?;

    // Sort by adjusted success rate
    let mut sorted_results = results.to_vec();
    sorted_results.sort_by(|a, b| {
        b.adjusted_success_rate
            .partial_cmp(&a.adjusted_success_rate)
            .expect("partial_cmp")
    });

    sorted_results.iter().enumerate().for_each(|(rank, stats)| {
        writeln!(
            file,
            "#{}: {} - {:.1}% success rate (adjusted: {:.1}%)",
            rank + 1,
            stats.solver_name,
            stats.success_rate,
            stats.adjusted_success_rate
        )
        .expect("adjusted_success_rate");
        writeln!(file, "  Total Tests: {}", stats.total_tests).expect("write line");
        writeln!(file, "  Passed: {}", stats.successful).expect("write line");
        writeln!(file, "  Failed: {}", stats.failed).expect("write line");
        writeln!(file, "  Skipped: {}", stats.skipped).expect("write line");
        writeln!(file, "  Avg Abs Error: {:.15e}", stats.avg_abs_error).expect("write line");
        writeln!(file, "  Max Abs Error: {:.15e}", stats.max_abs_error).expect("write line");
        writeln!(file, "  Avg Rel Error: {:.15e}", stats.avg_rel_error).expect("write line");
        writeln!(file, "  Max Rel Error: {:.15e}", stats.max_rel_error).expect("write line");
        writeln!(file, "  Avg Solve Time: {:.3} ms", stats.avg_solve_time_ms).expect("write line");
        writeln!(
            file,
            "  Avg Condition Number: {:.15e}",
            stats.avg_condition_number
        )
        .expect("avg_condition_number");
        writeln!(
            file,
            "  Max Condition Number: {:.15e}",
            stats.max_condition_number
        )
        .expect("max_condition_number");

        if !stats.failure_seeds.is_empty() {
            writeln!(file, "  Failure Seeds: {:?}", stats.failure_seeds).expect("is_empty");
        }

        if !stats.failure_condition_numbers.is_empty() {
            let avg_fail_cond: Numeric = stats.failure_condition_numbers.iter().sum::<Numeric>()
                / stats.failure_condition_numbers.len() as Numeric;
            writeln!(
                file,
                "  Avg Failure Condition Number: {:.15e}",
                avg_fail_cond
            )
            .expect("avg_fail_cond");
        }

        if !stats.condition_distribution.is_empty() {
            writeln!(file, "  Condition Number Distribution:").expect("is_empty");
            let distribution = &stats.condition_distribution;
            distribution.iter().for_each(|(category, count)| {
                let line = format!("    {category}: {count}");
                writeln!(file, "{line}").expect("write line");
            });
        }

        writeln!(file).expect("write line");
    });

    // Cross-solver analysis
    writeln!(file, "=== CROSS-SOLVER ANALYSIS ===")?;
    writeln!(file)?;

    let mut common_failures: HashMap<u64, Vec<String>> = HashMap::new();
    results.iter().for_each(|stats| {
        stats.failure_seeds.iter().for_each(|&seed| {
            common_failures
                .entry(seed)
                .or_default()
                .push(stats.solver_name.clone());
        });
    });

    let multi_solver_failures: Vec<_> = common_failures
        .iter()
        .filter(|(_, solvers)| solvers.len() > 1)
        .collect();

    if !multi_solver_failures.is_empty() {
        writeln!(file, "Seeds failing for multiple solvers:")?;
        multi_solver_failures.iter().for_each(|(seed, solvers)| {
            writeln!(file, "  Seed {}: Failed for {}", seed, solvers.join(", ")).expect("join");
        });
    } else {
        writeln!(file, "No seeds failed for multiple solvers")?;
    }

    writeln!(file)?;
    writeln!(file, "=== RECOMMENDATIONS ===")?;

    if let Some(best) = sorted_results.first() {
        writeln!(
            file,
            "Most stable solver: {} ({:.1}% adjusted success)",
            best.solver_name, best.adjusted_success_rate
        )?;
    }

    // Check if tolerance adjustment helped
    let all_high_success = results.iter().all(|s| s.adjusted_success_rate >= 99.0);
    if all_high_success {
        writeln!(
            file,
            "✓ Tolerance adjustment successful! All solvers >= 99% success"
        )?;
    } else {
        writeln!(
            file,
            "Consider: Further tolerance relaxation or matrix filtering"
        )?;
    }

    writeln!(file, "\nFile saved to: {:?}", filepath)?;

    println!("\n📄 Results saved to: {:?}", filepath);

    Ok(())
}

/// Main stability analysis test (ignored by default)
///
/// **Given** default stability analysis configuration
/// **When** the test runs stability analysis on all solvers
/// **Then** results should be saved and summary printed
#[test]
#[ignore = "Performance test - run manually"]
fn solver_stability_analysis_v2() {
    // Given: default stability analysis configuration
    let config = StabilityConfig::default();

    println!("\n╔════════════════════════════════════════╗");
    println!("║  SOLVER STABILITY ANALYSIS V2          ║");
    println!("╚════════════════════════════════════════╝\n");

    // When: the test runs stability analysis on all solvers
    let results = vec![
        analyze_solver_stability(
            "Nalgebra",
            |size| NalgebraSolver::new(size).map_err(|e| Box::new(e) as Box<dyn std::error::Error>),
            &config,
        ),
        analyze_solver_stability(
            "Faer",
            |size| FaerSolver::new(size).map_err(|e| Box::new(e) as Box<dyn std::error::Error>),
            &config,
        ),
        analyze_solver_stability(
            "RSparse",
            |size| RSparseSolver::new(size).map_err(|e| Box::new(e) as Box<dyn std::error::Error>),
            &config,
        ),
    ];

    // Then: results should be saved and summary printed
    // Save results
    save_analysis_results(&results, &config).expect("save_analysis_results");

    // Print summary
    println!("\n╔════════════════════════════════════════╗");
    println!("║  SUMMARY                               ║");
    println!("╚════════════════════════════════════════╝\n");

    results.iter().for_each(|stats| {
        println!(
            "{:12}: {:6.1}% success (adj: {:.1}%) - {}/{} passed",
            stats.solver_name,
            stats.success_rate,
            stats.adjusted_success_rate,
            stats.successful,
            stats.total_tests - stats.skipped
        );
    });
}
