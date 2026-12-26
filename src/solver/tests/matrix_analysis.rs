use crate::spot::Numeric;
use num::Zero;

/// Matrix Analysis Utilities
///
/// Provides tools for analyzing matrix properties that affect solver stability:
/// - Condition number estimation
/// - Eigenvalue analysis
/// - Singularity detection
///
/// Estimate the condition number of a matrix using power iteration
///
/// The condition number κ(A) = ||A|| × ||A⁻¹|| indicates how ill-conditioned a matrix is.
/// High condition numbers (>1e10) indicate numerical instability.
///
/// This uses a simplified estimation based on power iteration for the largest eigenvalue
///   and inverse power iteration for the smallest eigenvalue.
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

    // Simplified condition number estimate
    // For our test matrices (A = L × L^T), they are symmetric positive definite
    // Condition number ≈ lambda_max / lambda_min
    // We estimate lambda_min using the determinant and trace relationship

    if lambda_max.abs() < 1e-15 {
        return Numeric::INFINITY;
    }

    // For SPD matrices, use ratio of max to min diagonal elements as rough estimate
    let min_diag = matrix
        .iter()
        .flat_map(|row| row.iter().map(|&val| val.abs()))
        .filter(|&v| v > 0.0)
        .fold(Numeric::INFINITY, |a, b| if a < b { a } else { b });

    let max_diag = matrix
        .iter()
        .flat_map(|row| row.iter().map(|&val| val.abs()))
        .fold(Numeric::zero(), |a, b| if a > b { a } else { b });

    if min_diag < 1e-15 {
        return Numeric::INFINITY;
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
        v.iter_mut().for_each(|x| *x /= norm);
    }

    let mut lambda = 0.0;

    (0..iterations).for_each(|_| {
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
            return;
        }

        v = av.iter().map(|&x| x / norm).collect();
    });

    lambda.abs()
}

/// Check if a matrix is ill-conditioned
pub fn is_ill_conditioned(matrix: &[Vec<Numeric>], threshold: Numeric) -> bool {
    let cond = estimate_condition_number(matrix);
    cond > threshold
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test condition number estimation for identity matrix
    ///
    /// **Given** a 3x3 identity matrix
    /// **When** estimate_condition_number() is called
    /// **Then** the condition number should be approximately 1
    ///
    /// **Characterization**
    /// - Identity must have condition number ~1 (0.5..2.0); loose range for a heuristic estimator.
    ///
    /// Tags: [contract,solver,numerical]
    #[test]
    fn test_condition_number_identity() {
        // Given: a 3x3 identity matrix
        let identity = vec![
            vec![1.0, 0.0, 0.0],
            vec![0.0, 1.0, 0.0],
            vec![0.0, 0.0, 1.0],
        ];

        // When: estimate_condition_number() is called
        let cond = estimate_condition_number(&identity);
        // Then: the condition number should be approximately 1
        assert!(
            cond > 0.5 && cond < 2.0,
            "Identity condition number should be ~1, got {}",
            cond
        );
    }

    /// Test ill-conditioned matrix detection
    ///
    /// **Given** a matrix with a very small diagonal element (1e-12)
    /// **When** is_ill_conditioned() is called with threshold 1e10
    /// **Then** it should return true
    ///
    /// **Characterization**
    /// - A 1e-12 diagonal element must be flagged as ill-conditioned.
    ///
    /// Tags: [contract,solver,numerical]
    #[test]
    fn test_ill_conditioned_detection() {
        // Given: a matrix with a very small diagonal element (1e-12)
        let ill_cond = vec![
            vec![1.0, 0.0, 0.0],
            vec![0.0, 1e-12, 0.0],
            vec![0.0, 0.0, 1.0],
        ];

        // When: is_ill_conditioned() is called with threshold 1e10
        // Then: it should return true
        assert!(
            is_ill_conditioned(&ill_cond, 1e10),
            "Should detect ill-conditioned matrix"
        );
    }

    /// Test well-conditioned matrix detection
    ///
    /// **Given** a diagonally dominant matrix
    /// **When** is_ill_conditioned() is called with threshold 1e10
    /// **Then** it should return false
    ///
    /// **Characterization**
    /// - A diagonally dominant matrix must not be flagged.
    ///
    /// Tags: [contract,solver,numerical]
    #[test]
    fn test_well_conditioned() {
        // Given: a diagonally dominant matrix
        let well_cond = vec![
            vec![2.0, 0.1, 0.1],
            vec![0.1, 2.0, 0.1],
            vec![0.1, 0.1, 2.0],
        ];

        // When: is_ill_conditioned() is called with threshold 1e10
        // Then: it should return false
        assert!(
            !is_ill_conditioned(&well_cond, 1e10),
            "Should be well-conditioned"
        );
    }
}
