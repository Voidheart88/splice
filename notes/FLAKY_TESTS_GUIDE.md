# Flaky Solver Tests - Debugging Guide

## Overview

Some solver tests in Splice are flaky due to numerical precision issues with certain matrix configurations. This guide explains how to reproduce, log, and debug these failures.

## Affected Tests

- `solver::tests::nalgebra::nalgebra_solve`
- `solver::tests::faer_sparse::faer_solve` (potentially others)

## Root Cause

The flakiness stems from:
1. **Random matrix generation** - Tests use random matrices without fixed seeds
2. **Numerical precision** - Some matrix configurations are ill-conditioned
3. **Strict tolerance** - Current tolerance is `100.0 * EPSILON` (~2.22e-14)

## Debugging Workflow

### Step 1: Run Tests Until Failure

```bash
# Run tests repeatedly until failure
cargo test --lib solver::tests::nalgebra::nalgebra_solve
```

### Step 2: Check for Failure Log

When a test fails, the failure is automatically logged to:
```
test-failures/nalgebra_solve_<timestamp>.log
```

The log contains:
- Complete matrix A values
- Vector B values
- Expected solution
- Actual solution
- Error analysis

### Step 3: Reproduce the Failure

Use the reproduction script:

```bash
# Generate a deterministic test case from the failure log
python scripts/reproduce_failure.py test-failures/nalgebra_solve_<timestamp>.log
```

This creates:
- `src/solver/tests/reproduced_failures.rs` - Contains the reproduction test

### Step 4: Run the Reproduction Test

```bash
# Run the specific reproduction test
cargo test --lib reproduce_nalgebra_solve_failure
```

The test will fail deterministically with the same error.

### Step 5: Debug with Fixed Values

Now you can:
1. **Analyze the matrix** - Check condition number, eigenvalues
2. **Try different solvers** - Test with Faer, RSparse, etc.
3. **Adjust tolerance** - See if slightly relaxed tolerance passes
4. **Add debugging** - Print intermediate solver states

## Environment Variables

### SPLICE_TEST_SEED

Use a specific random seed for reproducibility:

```bash
# Run test with fixed seed
SPLICE_TEST_SEED=12345 cargo test --lib nalgebra_solve

# Try different seeds to find problematic cases
for i in {1..100}; do
  SPLICE_TEST_SEED=$i cargo test --lib nalgebra_solve
done
```

### SPLICE_LOG_FLAKEY

Enable/disable failure logging:

```bash
# Enable logging (default)
SPLICE_LOG_FLAKEY=true cargo test

# Disable logging
SPLICE_LOG_FLAKEY=false cargo test
```

## Failure Log Format

```
=== FLAKY TEST FAILURE ===
Test: nalgebra_solve
Timestamp: 1732924800000
Error: Index 5: expected 1.234e-05, got 1.235e-05, error: 1.000e-08

Matrix Size: 10x10

=== MATRIX A (10x10) ===
[1.234567890123456e+00, 2.345678901234567e-01, ...], // Row 0
...

=== VECTOR B (size 10) ===
[1.234567890123456e+00, 2.345678901234567e-01, ...]

=== EXPECTED SOLUTION ===
[1.234567890123456e+00, 2.345678901234567e-01, ...]

=== ACTUAL SOLUTION ===
[1.234567890123456e+00, 2.345678901234567e-01, ...]

=== ERROR ANALYSIS ===
Maximum absolute error: 1.000e-08 (at index 5)
Tolerance used: 2.220446049250313e-14
Error exceeds tolerance: true

=== REPRODUCTION ===
To reproduce this failure, use the logged matrix and vector values.
Run with: SPLICE_REPRODUCE_FAILURE=test-failures/nalgebra_solve_1732924800000.log cargo test
```

## Analysis Tools

### Python Analysis Script

```bash
# Analyze a failure log with Python
python scripts/analyze_failure.py test-failures/nalgebra_solve_<timestamp>.log
```

This can:
- Compute matrix condition number
- Plot eigenvalue distribution
- Compare solver performance
- Suggest tolerance adjustments

### Manual Analysis

```rust
// Add to reproduced_failures.rs for analysis
#[test]
fn analyze_failure_matrix() {
    // ... load matrix from failure ...
    
    // Compute condition number
    let cond = compute_condition_number(&a_mat);
    println!("Condition number: {}", cond);
    
    // Check if ill-conditioned (cond > 1e10 is problematic)
    if cond > 1e10 {
        println!("Matrix is ill-conditioned!");
    }
}
```

## Potential Solutions

### 1. Relax Tolerance

Change from `100.0 * EPSILON` to a more realistic value:

```rust
// Current (too strict)
assert!(error < 100.0 * Numeric::EPSILON);

// Proposed (more realistic for numerical solvers)
assert!(error < 1e-10);
// or
assert!(relative_error < 1e-8);
```

### 2. Use Relative Error

Instead of absolute error:

```rust
let relative_error = (solution[idx] - x_vec[idx]).abs() 
    / x_vec[idx].abs().max(1.0);
assert!(relative_error < 1e-8);
```

### 3. Filter Ill-Conditioned Matrices

Skip matrices with high condition numbers:

```rust
let cond = compute_condition_number(&a_mat);
if cond > 1e12 {
    println!("Skipping ill-conditioned matrix (cond={})", cond);
    return; // Skip this test case
}
```

### 4. Use Fixed Test Cases

Replace random generation with known-good test matrices:

```rust
// Use specific well-conditioned matrices
let test_cases = vec![
    // Identity matrix
    vec![vec![1.0, 0.0], vec![0.0, 1.0]],
    // Diagonal matrix
    vec![vec![2.0, 0.0], vec![0.0, 3.0]],
    // Well-conditioned random matrix
    // ...
];
```

## Current Status

- ✅ Automatic failure logging implemented
- ✅ Reproduction script created
- ✅ Seed-based reproducibility added
- ⏳ Analysis of collected failures (pending)
- ⏳ Tolerance adjustment (pending)

## Collecting Failure Data

To gather data on failure patterns:

```bash
# Run tests in a loop to collect failures
for i in {1..1000}; do
  cargo test --lib solver::tests::nalgebra::nalgebra_solve 2>&1 \
    | grep -q "FAILED" && echo "Failure #$i logged"
done

# List all failure logs
ls -lh test-failures/

# Analyze failure patterns
python scripts/analyze_failures.py test-failures/
```

## Files Involved

| File | Purpose |
|------|---------|
| `src/solver/tests/flaky_test_logger.rs` | Failure logging infrastructure |
| `src/solver/tests/reproduced_failures.rs` | Auto-generated reproduction tests |
| `scripts/reproduce_failure.py` | Log parser and test generator |
| `scripts/analyze_failure.py` | (TODO) Failure analysis tools |
| `notes/FLAKY_TESTS_GUIDE.md` | This documentation |

## Next Steps

1. **Collect failure data** - Run tests repeatedly to gather failure logs
2. **Analyze patterns** - Identify common characteristics of failing matrices
3. **Implement fix** - Adjust tolerance, use relative error, or filter matrices
4. **Verify fix** - Run tests extensively to confirm no more flakiness

## Contact

For questions or to report new flaky tests, see the project's issue tracker.

---

**Related:** `CONTRIBUTING.md`, `notes/todo.md` (Test Infrastructure section)
