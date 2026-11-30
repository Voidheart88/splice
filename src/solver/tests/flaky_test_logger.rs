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
        for (i, row) in matrix_a.iter().enumerate() {
            write!(file, "[")?;
            for (j, val) in row.iter().enumerate() {
                write!(file, "{:.15e}", val)?;
                if j < row.len() - 1 {
                    write!(file, ", ")?;
                }
            }
            writeln!(file, "], // Row {}", i)?;
        }
        writeln!(file)?;
        
        // Write Vector B
        writeln!(file, "=== VECTOR B (size {}) ===", vector_b.len())?;
        write!(file, "[")?;
        for (i, val) in vector_b.iter().enumerate() {
            write!(file, "{:.15e}", val)?;
            if i < vector_b.len() - 1 {
                write!(file, ", ")?;
            }
        }
        writeln!(file, "]\n")?;
        
        // Write Expected Solution
        writeln!(file, "=== EXPECTED SOLUTION ===")?;
        write!(file, "[")?;
        for (i, val) in expected_solution.iter().enumerate() {
            write!(file, "{:.15e}", val)?;
            if i < expected_solution.len() - 1 {
                write!(file, ", ")?;
            }
        }
        writeln!(file, "]\n")?;
        
        // Write Actual Solution
        writeln!(file, "=== ACTUAL SOLUTION ===")?;
        write!(file, "[")?;
        for (i, val) in actual_solution.iter().enumerate() {
            write!(file, "{:.15e}", val)?;
            if i < actual_solution.len() - 1 {
                write!(file, ", ")?;
            }
        }
        writeln!(file, "]\n")?;
        
        // Write error analysis
        writeln!(file, "=== ERROR ANALYSIS ===")?;
        let mut max_error = 0.0;
        let mut max_error_idx = 0;
        for (i, (expected, actual)) in expected_solution.iter()
            .zip(actual_solution.iter())
            .enumerate()
        {
            let error = (expected - actual).abs();
            if error > max_error {
                max_error = error;
                max_error_idx = i;
            }
        }
        writeln!(file, "Maximum absolute error: {:.15e} (at index {})", max_error, max_error_idx)?;
        writeln!(file, "Tolerance used: {:.15e}", 100.0 * Numeric::EPSILON)?;
        writeln!(file, "Error exceeds tolerance: {}", max_error > 100.0 * Numeric::EPSILON)?;
        writeln!(file)?;
        
        // Write reproduction instructions
        writeln!(file, "=== REPRODUCTION ===")?;
        writeln!(file, "To reproduce this failure, use the logged matrix and vector values.")?;
        writeln!(file, "Run with: SPLICE_REPRODUCE_FAILURE=test-failures/{} cargo test", filename)?;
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
pub fn validate_solver_result(
    logger: &FlakyTestLogger,
    test_name: &str,
    matrix_a: &[Vec<Numeric>],
    vector_b: &[Numeric],
    expected: &[Numeric],
    actual: &[Numeric],
) -> Result<(), String> {
    for (idx, (sol, exp)) in actual.iter().zip(expected.iter()).enumerate() {
        let error = (sol - exp).abs();
        let tolerance = 100.0 * Numeric::EPSILON;
        
        if error >= tolerance {
            let error_msg = format!(
                "Index {}: expected {:.15e}, got {:.15e}, error: {:.15e} (tolerance: {:.15e})",
                idx, exp, sol, error, tolerance
            );
            
            // Log the failure
            if let Err(e) = logger.log_failure(
                test_name,
                matrix_a,
                vector_b,
                expected,
                actual,
                &error_msg,
            ) {
                eprintln!("Failed to log failure: {}", e);
            }
            
            return Err(error_msg);
        }
    }
    
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_logger_creation() {
        let logger = FlakyTestLogger::new();
        assert!(logger.enabled || !logger.enabled); // Just verify it doesn't panic
    }
}
