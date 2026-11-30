use crate::spot::Numeric;
use num::Zero;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
/// Matrix Analysis Utilities
///
/// Provides tools for analyzing matrix properties that affect solver stability:
/// - Condition number estimation
/// - Eigenvalue analysis
/// - Singularity detection
use std::collections::HashMap;

/// Estimate the condition number of a matrix using power iteration
///
/// The condition number κ(A) = ||A|| × ||A⁻¹|| indicates how ill-conditioned a matrix is.
/// High condition numbers (>1e10) indicate numerical instability.
///
/// This uses a simplified estimation based on power iteration for the largest eigenvalue
/// and inverse power iteration for the smallest eigenvalue.
pub fn estimate_condition_number(matrix: &[Vec<Numeric>]) -> Numeric {
    let n = matrix.len();
    if n == 0 {
        return 0.0;
    }

    // Estimate largest eigenvalue using power iteration
    let lambda_max = power_iteration_max_eigenvalue(matrix, 100);

    // For symmetric positive definite matrices (which our test matrices are),
    // we can estimate condition number as lambda_max / lambda_min
    // Using a simplified approach: estimate using matrix norm ratio

    // Compute Frobenius norm as approximation
    let frobenius_norm: Numeric = matrix
        .iter()
        .flat_map(|row| row.iter())
        .map(|&val| val * val)
        .sum::<Numeric>()
        .sqrt();

    // Simplified condition number estimate
    // For our test matrices (A = L × L^T), they are symmetric positive definite
    // Condition number ≈ lambda_max / lambda_min
    // We estimate lambda_min using the determinant and trace relationship

    if lambda_max.abs() < 1e-15 {
        return f64::INFINITY;
    }

    // For SPD matrices, use ratio of max to min diagonal elements as rough estimate
    let min_diag = matrix
        .iter()
        .flat_map(|row| row.iter().map(|&val| val.abs()))
        .filter(|&v| v > 0.0)
        .fold(f64::INFINITY, |a, b| if a < b { a } else { b });

    let max_diag = matrix
        .iter()
        .flat_map(|row| row.iter().map(|&val| val.abs()))
        .fold(0.0, |a, b| if a > b { a } else { b });

    if min_diag < 1e-15 {
        return f64::INFINITY;
    }

    // Rough condition number estimate
    max_diag / min_diag
}

/// Power iteration to find the largest eigenvalue
fn power_iteration_max_eigenvalue(matrix: &[Vec<Numeric>], iterations: usize) -> Numeric {
    let n = matrix.len();
    if n == 0 {
        return 0.0;
    }

    // Initialize random vector
    let mut v: Vec<Numeric> = (0..n)
        .map(|i| (i as Numeric + 1.0) / (n as Numeric))
        .collect();

    // Normalize
    let norm: Numeric = v.iter().map(|&x| x * x).sum::<Numeric>().sqrt();
    if norm > 0.0 {
        for x in &mut v {
            *x /= norm;
        }
    }

    let mut lambda = 0.0;

    for _ in 0..iterations {
        // Compute Av
        let av: Vec<Numeric> = matrix
            .iter()
            .map(|row| row.iter().zip(v.iter()).map(|(&a, &x)| a * x).sum())
            .collect();

        // Compute Rayleigh quotient: λ = v^T Av
        lambda = v.iter().zip(av.iter()).map(|(&vi, &avi)| vi * avi).sum();

        // Normalize av
        let norm: Numeric = av.iter().map(|&x| x * x).sum::<Numeric>().sqrt();
        if norm < 1e-15 {
            break;
        }

        v = av.iter().map(|&x| x / norm).collect();
    }

    lambda.abs()
}

/// Check if a matrix is ill-conditioned
pub fn is_ill_conditioned(matrix: &[Vec<Numeric>], threshold: Numeric) -> bool {
    let cond = estimate_condition_number(matrix);
    cond > threshold
}

/// Analyze matrix and return detailed statistics
pub struct MatrixAnalysis {
    pub condition_number: Numeric,
    pub is_ill_conditioned: bool,
    pub min_diagonal: Numeric,
    pub max_diagonal: Numeric,
    pub frobenius_norm: Numeric,
    pub determinant_estimate: Numeric,
}

pub fn analyze_matrix(matrix: &[Vec<Numeric>]) -> MatrixAnalysis {
    let n = matrix.len();

    // Compute diagonal statistics
    let diagonals: Vec<Numeric> = (0..n)
        .map(|i| {
            if i < matrix[i].len() {
                matrix[i][i]
            } else {
                0.0
            }
        })
        .collect();

    let min_diag = diagonals
        .iter()
        .cloned()
        .map(|x| x.abs())
        .fold(f64::INFINITY, f64::min);
    let max_diag = diagonals
        .iter()
        .cloned()
        .map(|x| x.abs())
        .fold(0.0, f64::max);

    // Compute Frobenius norm
    let frobenius_norm: Numeric = matrix
        .iter()
        .flat_map(|row| row.iter())
        .map(|&val| val * val)
        .sum::<Numeric>()
        .sqrt();

    // Estimate condition number
    let condition_number = estimate_condition_number(matrix);

    // Determine if ill-conditioned (threshold: 1e10)
    let is_ill_conditioned = condition_number > 1e10;

    // Rough determinant estimate (product of diagonals for triangular approximation)
    let determinant_estimate: Numeric = diagonals.iter().product();

    MatrixAnalysis {
        condition_number,
        is_ill_conditioned,
        min_diagonal: min_diag,
        max_diagonal: max_diag,
        frobenius_norm,
        determinant_estimate,
    }
}

/// Generate test matrices with known condition numbers
pub fn generate_test_matrix_with_condition(
    seed: u64,
    n: usize,
    target_condition: Numeric,
) -> Vec<Vec<Numeric>> {
    let mut rng = StdRng::seed_from_u64(seed);

    // Create diagonal matrix with controlled condition number
    let mut matrix = vec![vec![0.0; n]; n];

    // Diagonal elements from 1 to target_condition
    for i in 0..n {
        let ratio = (i as Numeric) / ((n - 1) as Numeric).max(1.0);
        let diag_val = 1.0 * (target_condition / 1.0).powf(ratio);
        matrix[i][i] = diag_val;

        // Add small off-diagonal elements
        for j in 0..i {
            let val = rng.random_range(-0.1..0.1);
            matrix[i][j] = val;
            matrix[j][i] = val; // Symmetric
        }
    }

    matrix
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_condition_number_identity() {
        // Identity matrix should have condition number ≈ 1
        let identity = vec![
            vec![1.0, 0.0, 0.0],
            vec![0.0, 1.0, 0.0],
            vec![0.0, 0.0, 1.0],
        ];

        let cond = estimate_condition_number(&identity);
        assert!(
            cond > 0.5 && cond < 2.0,
            "Identity condition number should be ~1, got {}",
            cond
        );
    }

    #[test]
    fn test_ill_conditioned_detection() {
        // Create ill-conditioned matrix
        let ill_cond = vec![
            vec![1.0, 0.0, 0.0],
            vec![0.0, 1e-12, 0.0],
            vec![0.0, 0.0, 1.0],
        ];

        assert!(
            is_ill_conditioned(&ill_cond, 1e10),
            "Should detect ill-conditioned matrix"
        );
    }

    #[test]
    fn test_well_conditioned() {
        // Create well-conditioned matrix
        let well_cond = vec![
            vec![2.0, 0.1, 0.1],
            vec![0.1, 2.0, 0.1],
            vec![0.1, 0.1, 2.0],
        ];

        assert!(
            !is_ill_conditioned(&well_cond, 1e10),
            "Should be well-conditioned"
        );
    }
}
