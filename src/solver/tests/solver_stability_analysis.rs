/// Solver Stability Analysis Tests
///
/// This module collects data on solver stability across different random matrix configurations.
/// It runs multiple iterations with different seeds and compares solver performance.
///
/// # Usage
///
/// ```bash
/// # Run data collection (ignored by default)
/// cargo test --lib solver_stability_analysis -- --ignored
///
/// # Run with custom iteration count
/// SPLICE_STABILITY_ITERATIONS=1000 cargo test --lib solver_stability_analysis -- --ignored
///
/// # Run specific solver analysis
/// cargo test --lib solver_stability_nalgebra -- --ignored
/// ```

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use num::Zero;
use rand::rngs::StdRng;
use rand::{Rng, RngCore, RngExt, SeedableRng};

use crate::solver::{FaerSolver, NalgebraSolver, RSparseSolver, Solver};
use crate::spot::Numeric;

/// Configuration for stability analysis
struct StabilityConfig {
    iterations: usize,
    matrix_size: usize,
    density: Numeric,
    tolerance_multiplier: Numeric,
}

impl Default for StabilityConfig {
    fn default() -> Self {
        let iterations = std::env::var("SPLICE_STABILITY_ITERATIONS")
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(100);
        
        Self {
            iterations,
            matrix_size: 10,
            density: 0.5,
            tolerance_multiplier: 100.0,
        }
    }
}

/// Results from testing a single matrix configuration
#[derive(Debug, Clone)]
struct TestResult {
    seed: u64,
    success: bool,
    max_error: Numeric,
    solve_time_ms: f64,
    error_index: Option<usize>,
}

/// Aggregated statistics for a solver
#[derive(Debug, Clone)]
struct SolverStatistics {
    solver_name: String,
    total_tests: usize,
    successful: usize,
    failed: usize,
    success_rate: f64,
    avg_error: Numeric,
    max_error: Numeric,
    avg_solve_time_ms: f64,
    failure_seeds: Vec<u64>,
    error_distribution: HashMap<String, usize>,
}

impl SolverStatistics {
    fn new(solver_name: &str) -> Self {
        Self {
            solver_name: solver_name.to_string(),
            total_tests: 0,
            successful: 0,
            failed: 0,
            success_rate: 0.0,
            avg_error: 0.0,
            max_error: 0.0,
            avg_solve_time_ms: 0.0,
            failure_seeds: Vec::new(),
            error_distribution: HashMap::new(),
        }
    }
    
    fn add_result(&mut self, result: &TestResult) {
        self.total_tests += 1;
        
        if result.success {
            self.successful += 1;
        } else {
            self.failed += 1;
            self.failure_seeds.push(result.seed);
            
            // Categorize error magnitude
            let error_category = if result.max_error < 1e-12 {
                "tiny (<1e-12)".to_string()
            } else if result.max_error < 1e-10 {
                "small (1e-12 to 1e-10)".to_string()
            } else if result.max_error < 1e-8 {
                "medium (1e-10 to 1e-8)".to_string()
            } else if result.max_error < 1e-6 {
                "large (1e-8 to 1e-6)".to_string()
            } else {
                "very_large (>1e-6)".to_string()
            };
            
            *self.error_distribution.entry(error_category).or_insert(0) += 1;
        }
        
        // Update running averages
        let n = self.total_tests as Numeric;
        self.avg_error = self.avg_error + (result.max_error - self.avg_error) / n;
        self.avg_solve_time_ms = self.avg_solve_time_ms + (result.solve_time_ms - self.avg_solve_time_ms) / n;
        self.max_error = self.max_error.max(result.max_error);
        self.success_rate = (self.successful as f64 / self.total_tests as f64) * 100.0;
    }
}

/// Generate a solvable linear system with a specific seed
fn generate_test_system(
    seed: u64,
    n: usize,
    density: Numeric,
) -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) {
    let mut rng = StdRng::seed_from_u64(seed);
    
    let mut l_entries: HashMap<(usize, usize), f64> = HashMap::new();
    for i in 0..n {
        let diag_val = rng.random_range(0.5f64..2.0);
        l_entries.insert((i, i), diag_val);
        
        for j in 0..i {
            if rng.random::<f64>() < density {
                let val = rng.random_range(-1.0f64..1.0);
                l_entries.insert((i, j), val);
            }
        }
    }
    
    let mut l = vec![vec![Numeric::zero(); n]; n];
    for (&(i, j), &val) in l_entries.iter() {
        l[i][j] = val;
    }
    
    let mut a = vec![vec![Numeric::zero(); n]; n];
    for i in 0..n {
        for j in 0..n {
            for k in 0..n {
                a[i][j] += l[i][k] * l[j][k];
            }
        }
    }
    
    let x_true: Vec<Numeric> = (0..n).map(|_| rng.random_range(-5.0f64..5.0) as Numeric).collect();
    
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
    tolerance_multiplier: Numeric,
) -> TestResult {
    let start = std::time::Instant::now();
    
    // Reset and populate solver
    let size = a_mat.len();
    for i in 0..size {
        for j in 0..size {
            solver.insert_a(&(i, j, a_mat[i][j]));
        }
        solver.insert_b(&(i, b_vec[i]));
    }
    
    // Solve
    let solution = match solver.solve() {
        Ok(sol) => sol,
        Err(_) => {
            return TestResult {
                seed: 0, // Will be set by caller
                success: false,
                max_error: f64::INFINITY,
                solve_time_ms: start.elapsed().as_secs_f64() * 1000.0,
                error_index: None,
            };
        }
    };
    
    // Validate solution
    let mut max_error = 0.0;
    let mut error_index = None;
    let tolerance = tolerance_multiplier * Numeric::EPSILON;
    
    for (idx, (sol, exp)) in solution.iter().zip(expected.iter()).enumerate() {
        let error = (sol - exp).abs();
        if error > max_error {
            max_error = error;
            error_index = Some(idx);
        }
    }
    
    let success = max_error < tolerance;
    
    TestResult {
        seed: 0, // Will be set by caller
        success,
        max_error,
        solve_time_ms: start.elapsed().as_secs_f64() * 1000.0,
        error_index,
    }
}

/// Run stability analysis for a solver
fn analyze_solver_stability<S: Solver + 'static>(
    solver_name: &str,
    create_solver: fn(usize) -> Result<S, Box<dyn std::error::Error>>,
    config: &StabilityConfig,
) -> SolverStatistics {
    println!("\n🔬 Analyzing {} stability...", solver_name);
    println!("  Iterations: {}, Matrix Size: {}x{}, Density: {}", 
             config.iterations, config.matrix_size, config.matrix_size, config.density);
    
    let mut stats = SolverStatistics::new(solver_name);
    
    for iter in 0..config.iterations {
        let seed = iter as u64;
        let (a_mat, b_vec, x_true) = generate_test_system(
            seed,
            config.matrix_size,
            config.density,
        );
        
        // Create fresh solver for each test
        let solver_result = create_solver(config.matrix_size);
        if let Err(e) = solver_result {
            println!("  Failed to create solver: {}", e);
            continue;
        }
        let mut solver = solver_result.unwrap();
        
        let mut result = test_solver(
            &mut solver,
            &a_mat,
            &b_vec,
            &x_true,
            config.tolerance_multiplier,
        );
        result.seed = seed;
        
        // Print progress every 10 iterations
        if (iter + 1) % 10 == 0 || iter == 0 {
            print!("  Progress: {}/{} ({:.1}%) - Failures: {}\r", 
                   iter + 1, config.iterations, 
                   (iter + 1) as f64 / config.iterations as f64 * 100.0,
                   stats.failed);
            std::io::stdout().flush().unwrap();
        }
        
        stats.add_result(&result);
    }
    
    println!("\n  ✓ Complete: {}/{} passed ({:.1}%)", 
             stats.successful, stats.total_tests, stats.success_rate);
    
    stats
}

/// Save analysis results to a file
fn save_analysis_results(
    results: &[SolverStatistics],
    config: &StabilityConfig,
) -> Result<(), Box<dyn std::error::Error>> {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    
    let filename = format!("solver_stability_{}.txt", timestamp);
    let filepath = PathBuf::from(&filename);
    
    let mut file = File::create(&filepath)?;
    
    writeln!(file, "=== SOLVER STABILITY ANALYSIS ===")?;
    writeln!(file, "Timestamp: {}", timestamp)?;
    writeln!(file, "Iterations: {}", config.iterations)?;
    writeln!(file, "Matrix Size: {}x{}", config.matrix_size, config.matrix_size)?;
    writeln!(file, "Density: {}", config.density)?;
    writeln!(file, "Tolerance Multiplier: {}", config.tolerance_multiplier)?;
    writeln!(file)?;
    
    writeln!(file, "=== SOLVER COMPARISON ===")?;
    writeln!(file)?;
    
    // Sort by success rate
    let mut sorted_results = results.to_vec();
    sorted_results.sort_by(|a, b| b.success_rate.partial_cmp(&a.success_rate).unwrap());
    
    for (rank, stats) in sorted_results.iter().enumerate() {
        writeln!(file, "#{}: {} - {:.1}% success rate", 
                 rank + 1, stats.solver_name, stats.success_rate)?;
        writeln!(file, "  Total Tests: {}", stats.total_tests)?;
        writeln!(file, "  Passed: {}", stats.successful)?;
        writeln!(file, "  Failed: {}", stats.failed)?;
        writeln!(file, "  Avg Error: {:.15e}", stats.avg_error)?;
        writeln!(file, "  Max Error: {:.15e}", stats.max_error)?;
        writeln!(file, "  Avg Solve Time: {:.3} ms", stats.avg_solve_time_ms)?;
        
        if !stats.failure_seeds.is_empty() {
            writeln!(file, "  Failure Seeds: {:?}", stats.failure_seeds)?;
        }
        
        if !stats.error_distribution.is_empty() {
            writeln!(file, "  Error Distribution:")?;
            for (category, count) in &stats.error_distribution {
                writeln!(file, "    {}: {}", category, count)?;
            }
        }
        
        writeln!(file)?;
    }
    
    // Cross-solver analysis
    writeln!(file, "=== CROSS-SOLVER ANALYSIS ===")?;
    writeln!(file)?;
    
    // Find seeds that failed for multiple solvers
    let mut common_failures: HashMap<u64, Vec<String>> = HashMap::new();
    for stats in results {
        for &seed in &stats.failure_seeds {
            common_failures.entry(seed).or_insert_with(Vec::new).push(stats.solver_name.clone());
        }
    }
    
    let multi_solver_failures: Vec<_> = common_failures
        .iter()
        .filter(|(_, solvers)| solvers.len() > 1)
        .collect();
    
    if !multi_solver_failures.is_empty() {
        writeln!(file, "Seeds failing for multiple solvers:")?;
        for (seed, solvers) in multi_solver_failures {
            writeln!(file, "  Seed {}: Failed for {}", seed, solvers.join(", "))?;
        }
    } else {
        writeln!(file, "No seeds failed for multiple solvers")?;
    }
    
    writeln!(file)?;
    writeln!(file, "=== RECOMMENDATIONS ===")?;
    
    if let Some(best) = sorted_results.first() {
        writeln!(file, "Most stable solver: {} ({:.1}% success)", 
                 best.solver_name, best.success_rate)?;
    }
    
    if sorted_results.iter().any(|s| s.success_rate < 100.0) {
        writeln!(file, "Recommendation: Consider relaxing tolerance or filtering ill-conditioned matrices")?;
    }
    
    writeln!(file, "\nFile saved to: {:?}", filepath)?;
    
    println!("\n📄 Results saved to: {:?}", filepath);
    
    Ok(())
}

/// Main stability analysis test (ignored by default)
#[test]
#[ignore]
fn solver_stability_analysis() {
    let config = StabilityConfig::default();
    
    println!("\n╔════════════════════════════════════════╗");
    println!("║  SOLVER STABILITY ANALYSIS             ║");
    println!("╚════════════════════════════════════════╝\n");
    
    // Test each solver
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
    
    // Save results
    save_analysis_results(&results, &config).unwrap();
    
    // Print summary
    println!("\n╔════════════════════════════════════════╗");
    println!("║  SUMMARY                               ║");
    println!("╚════════════════════════════════════════╝\n");
    
    for stats in &results {
        println!("{:12}: {:6.1}% success ({}/{})", 
                 stats.solver_name, 
                 stats.success_rate,
                 stats.successful,
                 stats.total_tests);
    }
}

/// Individual solver tests (also ignored)
#[test]
#[ignore]
fn solver_stability_nalgebra() {
    let config = StabilityConfig::default();
    let stats = analyze_solver_stability(
        "Nalgebra",
        |size| NalgebraSolver::new(size).map_err(|e| Box::new(e) as Box<dyn std::error::Error>),
        &config,
    );
    
    assert!(stats.success_rate > 0.0, "Nalgebra solver failed on all test cases");
}

#[test]
#[ignore]
fn solver_stability_faer() {
    let config = StabilityConfig::default();
    let stats = analyze_solver_stability(
        "Faer",
        |size| FaerSolver::new(size).map_err(|e| Box::new(e) as Box<dyn std::error::Error>),
        &config,
    );
    
    assert!(stats.success_rate > 0.0, "Faer solver failed on all test cases");
}

#[test]
#[ignore]
fn solver_stability_rsparse() {
    let config = StabilityConfig::default();
    let stats = analyze_solver_stability(
        "RSparse",
        |size| RSparseSolver::new(size).map_err(|e| Box::new(e) as Box<dyn std::error::Error>),
        &config,
    );
    
    assert!(stats.success_rate > 0.0, "RSparse solver failed on all test cases");
}
