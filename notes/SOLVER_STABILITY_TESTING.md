# Solver Stability Testing

## Overview

Systematic stability analysis for solver backends across different random matrix configurations.

## Test Suite

### `solver_stability_analysis` (Ignored Test)

Runs comprehensive stability analysis across all solvers:
- **Nalgebra** - Dense linear algebra
- **Faer** - Modern Rust dense solver
- **RSparse** - Sparse matrix solver

**Default Configuration:**
- 100 iterations per solver
- 10x10 matrix size
- 50% density (sparsity pattern)
- Tolerance: 100.0 * EPSILON

### Usage

```bash
# Run full analysis (all solvers)
cargo test --lib solver_stability_analysis -- --ignored

# Custom iteration count
SPLICE_STABILITY_ITERATIONS=1000 cargo test --lib solver_stability_analysis -- --ignored

# Test individual solvers
cargo test --lib solver_stability_nalgebra -- --ignored
cargo test --lib solver_stability_faer -- --ignored
cargo test --lib solver_stability_rsparse -- --ignored
```

## Output

### Console Output

```
╔════════════════════════════════════════╗
║  SOLVER STABILITY ANALYSIS             ║
╚════════════════════════════════════════╝

🔬 Analyzing Nalgebra stability...
  Iterations: 100, Matrix Size: 10x10, Density: 0.5
  Progress: 1/100 (1.0%) - Failures: 0
  Progress: 10/100 (10.0%) - Failures: 0
  ...
  ✓ Complete: 98/100 passed (98.0%)

[Repeat for each solver]

╔════════════════════════════════════════╗
║  SUMMARY                               ║
╚════════════════════════════════════════╝

Nalgebra  :  98.0% success (98/100)
Faer      : 100.0% success (100/100)
RSparse   :  97.0% success (97/100)
```

### File Output

Results saved to: `solver_stability_<timestamp>.txt`

Contains:
- Complete statistics for each solver
- Failure seeds for reproduction
- Error distribution analysis
- Cross-solver failure correlation
- Recommendations

## Metrics Collected

### Per-Solver Statistics
- **Success Rate** - Percentage of successful solves
- **Total Tests** - Number of test cases
- **Passed/Failed** - Absolute counts
- **Average Error** - Mean maximum error across tests
- **Maximum Error** - Worst error observed
- **Average Solve Time** - Performance metric
- **Failure Seeds** - Seeds that caused failures (for reproduction)
- **Error Distribution** - Categorized by magnitude:
  - Tiny: <1e-12
  - Small: 1e-12 to 1e-10
  - Medium: 1e-10 to 1e-8
  - Large: 1e-8 to 1e-6
  - Very Large: >1e-6

### Cross-Solver Analysis
- **Common Failures** - Seeds that fail for multiple solvers
- **Solver Ranking** - Ordered by success rate
- **Stability Comparison** - Relative performance

## Reproducing Failures

When failures are detected:

```bash
# Use the failure seed
SPLICE_TEST_SEED=<failure_seed> cargo test --lib nalgebra_solve

# Example: Test seed 42
SPLICE_TEST_SEED=42 cargo test --lib nalgebra_solve
```

## Analysis Workflow

1. **Run Stability Analysis**
   ```bash
   cargo test --lib solver_stability_analysis -- --ignored
   ```

2. **Review Results**
   - Check success rates
   - Identify least stable solver
   - Note failure seeds

3. **Reproduce Failures**
   ```bash
   SPLICE_TEST_SEED=<seed> cargo test --lib nalgebra_solve
   ```

4. **Analyze Failure Cases**
   - Check `test-failures/` for detailed logs
   - Use `scripts/reproduce_failure.py` to generate test cases
   - Analyze matrix properties (condition number, eigenvalues)

5. **Implement Fix**
   - Adjust tolerance
   - Filter ill-conditioned matrices
   - Use relative error instead of absolute

## Configuration

### Environment Variables

| Variable | Purpose | Default |
|----------|---------|---------|
| `SPLICE_STABILITY_ITERATIONS` | Number of test iterations | 100 |

### Code Configuration

In `solver_stability_analysis.rs`:

```rust
struct StabilityConfig {
    iterations: usize,      // Number of test cases
    matrix_size: usize,     // Matrix dimension (n x n)
    density: Numeric,       // Sparsity (0.0 = empty, 1.0 = full)
    tolerance_multiplier: Numeric,  // Tolerance = multiplier * EPSILON
}
```

## Expected Results

### Ideal Scenario
- All solvers: 100% success rate
- Errors: < 1e-12 (near machine precision)
- No common failures across solvers

### Realistic Scenario
- Most solvers: 95-100% success rate
- Some failures due to ill-conditioned matrices
- A few common failure seeds

### Problematic Scenario
- Success rate < 90%
- Systematic failures for certain matrix types
- Many common failures across solvers

## Next Steps

### Short Term
1. Run analysis with 100 iterations
2. Collect failure data
3. Identify problematic seeds
4. Analyze matrix properties

### Medium Term
1. Increase to 1000 iterations
2. Test different matrix sizes (5x5, 10x10, 20x20)
3. Test different densities (0.1, 0.5, 0.9)
4. Characterize failure patterns

### Long Term
1. Implement matrix conditioning checks
2. Add adaptive tolerance based on condition number
3. Create filtered test suite (exclude ill-conditioned)
4. Document solver selection guidelines

## Files

| File | Purpose |
|------|---------|
| `src/solver/tests/solver_stability_analysis.rs` | Test implementation |
| `notes/SOLVER_STABILITY_TESTING.md` | This documentation |
| `solver_stability_*.txt` | Generated results |
| `test-failures/` | Detailed failure logs |

## Related Documentation

- `notes/FLAKY_TESTS_GUIDE.md` - Flaky test debugging
- `notes/todo.md` - Test infrastructure todos

---

**Status:** ✅ Implementation complete, data collection in progress
