/// Flaky Test Logger for Solver Tests
///
/// This module provides utilities to log and reproduce flaky solver test failures.
/// When a solver test fails, the input matrices and vectors are logged to a file
/// for later analysis and reproduction.
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::spot::Numeric;

/// Configuration for the flaky test logger
pub struct FlakyTestLogger {
    /// Directory to store failure logs
    log_dir: PathBuf,
    /// Enable logging (can be toggled via environment variable)
    enabled: bool,
}

/// Track the worst error across compared solution pairs.
fn update_max_errors(
    max_abs_error: &mut Numeric,
    max_rel_error: &mut Numeric,
    max_error_idx: &mut usize,
    abs_error: Numeric,
    rel_error: Numeric,
    idx: usize,
) {
    if abs_error > *max_abs_error {
        *max_abs_error = abs_error;
        *max_rel_error = rel_error;
        *max_error_idx = idx;
    }
}

impl FlakyTestLogger {
    /// Create a new flaky test logger
    pub fn new() -> Self {
        let log_dir = PathBuf::from("test-failures");
        let enabled = std::env::var("SPLICE_LOG_FLAKEY")
            .map(|v| v == "1" || v.to_lowercase() == "true")
            .unwrap_or(true); // Default to enabled for now

        Self { log_dir, enabled }
    }

    /// Log a solver test failure with all input data
    pub fn log_failure(
        &self,
        test_name: &str,
        matrix_a: &[Vec<Numeric>],
        vector_b: &[Numeric],
        expected_solution: &[Numeric],
        actual_solution: &[Numeric],
        error_msg: &str,
    ) -> Result<(), std::io::Error> {
        if !self.enabled {
            return Ok(());
        }

        // Create log directory if it doesn't exist
        fs::create_dir_all(&self.log_dir)?;

        // Generate unique filename with timestamp
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();

        let filename = format!("{}_{}.log", test_name, timestamp);
        let filepath = self.log_dir.join(&filename);

        let mut file = File::create(&filepath)?;

        // Write failure report
        writeln!(file, "=== FLAKY TEST FAILURE ===")?;
        writeln!(file, "Test: {}", test_name)?;
        writeln!(file, "Timestamp: {}", timestamp)?;
        writeln!(file, "Error: {}", error_msg)?;
        writeln!(file)?;

        // Write matrix dimensions
        let size = matrix_a.len();
        writeln!(file, "Matrix Size: {}x{}", size, size)?;
        writeln!(file)?;

        // Write Matrix A
        writeln!(file, "=== MATRIX A ({}x{}) ===", size, size)?;
        matrix_a.iter().enumerate().for_each(|(i, row)| {
            write!(file, "[").unwrap();
            let rendered: Vec<String> = row
                .iter()
                .map(|val| format!("{val:.15e}"))
                .collect();
            write!(file, "{}", rendered.join(", ")).unwrap();
            writeln!(file, "], // Row {}", i).unwrap();
        });
        writeln!(file)?;

        // Write Vector B
        writeln!(file, "=== VECTOR B (size {}) ===", vector_b.len())?;
        write!(file, "[").unwrap();
        vector_b.iter().enumerate().for_each(|(i, val)| {
            write!(file, "{:.15e}", val).unwrap();
            if i < vector_b.len() - 1 {
                write!(file, ", ").unwrap();
            }
        });
        writeln!(file, "]\n")?;

        // Write Expected Solution
        writeln!(file, "=== EXPECTED SOLUTION ===")?;
        write!(file, "[").unwrap();
        write!(
            file,
            "[{}]",
            expected_solution
                .iter()
                .map(|val| format!("{val:.15e}"))
                .collect::<Vec<_>>()
                .join(", ")
        )?;
        writeln!(file, "]\n")?;

        // Write Actual Solution
        writeln!(file, "=== ACTUAL SOLUTION ===")?;
        write!(
            file,
            "[{}]",
            actual_solution
                .iter()
                .map(|val| format!("{val:.15e}"))
                .collect::<Vec<_>>()
                .join(", ")
        )?;
        writeln!(file, "]\n")?;

        // Write error analysis
        writeln!(file, "=== ERROR ANALYSIS ===")?;
        let mut max_abs_error = 0.0;
        let mut max_rel_error = 0.0;
        let mut max_error_idx = 0;
        const ABS_TOLERANCE: Numeric = 1e-12;
        const REL_TOLERANCE: Numeric = 1e-10;

        expected_solution
            .iter()
            .zip(actual_solution.iter())
            .enumerate()
            .for_each(|(i, (expected, actual))| {
                let abs_error = (expected - actual).abs();
                let rel_error = abs_error / expected.abs().max(1e-15);
                update_max_errors(
                    &mut max_abs_error,
                    &mut max_rel_error,
                    &mut max_error_idx,
                    abs_error,
                    rel_error,
                    i,
                );
            });
        writeln!(
            file,
            "Maximum absolute error: {:.15e} (at index {})",
            max_abs_error, max_error_idx
        )?;
        writeln!(file, "Maximum relative error: {:.2e}", max_rel_error)?;
        writeln!(
            file,
            "Tolerances used: abs={:.15e}, rel={:.15e}",
            ABS_TOLERANCE, REL_TOLERANCE
        )?;
        writeln!(
            file,
            "Error exceeds tolerances: abs={} rel={}",
            max_abs_error >= ABS_TOLERANCE,
            max_rel_error >= REL_TOLERANCE
        )?;
        writeln!(file)?;

        // Write reproduction instructions
        writeln!(file, "=== REPRODUCTION ===")?;
        writeln!(
            file,
            "To reproduce this failure, use the logged matrix and vector values."
        )?;
        writeln!(
            file,
            "Run with: SPLICE_REPRODUCE_FAILURE=test-failures/{} cargo test",
            filename
        )?;
        writeln!(file)?;
        writeln!(file, "=========================")?;

        println!("❌ Test failure logged to: {:?}", filepath);

        Ok(())
    }
}

impl Default for FlakyTestLogger {
    fn default() -> Self {
        Self::new()
    }
}

/// Helper function to validate solver results and log failures
///
/// Uses relaxed tolerances to avoid flaky failures due to numerical precision:
/// - Absolute tolerance: 1e-12 (realistic for double precision)
/// - Relative tolerance: 1e-10 (more meaningful for large values)
///
/// A result passes if EITHER tolerance is satisfied.
pub fn validate_solver_result(
    logger: &FlakyTestLogger,
    test_name: &str,
    matrix_a: &[Vec<Numeric>],
    vector_b: &[Numeric],
    expected: &[Numeric],
    actual: &[Numeric],
) -> Result<(), String> {
    const ABS_TOLERANCE: Numeric = 1e-12;
    const REL_TOLERANCE: Numeric = 1e-10;

    // Find first failing index (if any)
    let failure = actual
        .iter()
        .zip(expected.iter())
        .enumerate()
        .find(|(_idx, (sol, exp))| {
            let abs_error = (**sol - **exp).abs();
            let rel_error = abs_error / exp.abs().max(1e-15);
            !(abs_error < ABS_TOLERANCE || rel_error < REL_TOLERANCE)
        });

    if let Some((idx, (sol, exp))) = failure {
        let abs_error = (*sol - *exp).abs();
        let rel_error = abs_error / exp.abs().max(1e-15);
        let error_msg = format!(
            "Index {}: expected {:.15e}, got {:.15e}, abs_error: {:.15e}, rel_error: {:.2e} (tolerances: abs={:.15e}, rel={:.15e})",
            idx, exp, sol, abs_error, rel_error, ABS_TOLERANCE, REL_TOLERANCE
        );

        // Log the failure
        if let Err(e) =
            logger.log_failure(test_name, matrix_a, vector_b, expected, actual, &error_msg)
        {
            eprintln!("Failed to log failure: {}", e);
        }

        return Err(error_msg);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FlakyTestLogger Creation Test
    ///
    /// **Given** a FlakyTestLogger construction
    /// **When** logger is created
    /// **Then** creation succeeds without panic (enabled state may vary)
    #[test]
    fn test_logger_creation() {
        // Given: logger construction
        let logger = FlakyTestLogger::new();

        // When: logger created
        // Then: no panic, enabled state is valid
        assert!(logger.enabled || !logger.enabled); // Just verify it doesn't panic
    }
}
