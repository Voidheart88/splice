#!/usr/bin/env python3
"""
Reproduce Flaky Solver Test Failures

This script reads a logged failure from test-failures/ directory
and generates a Rust test case to reproduce the issue.

Usage:
    python scripts/reproduce_failure.py test-failures/nalgebra_solve_1234567890.log
"""

import sys
import re
from pathlib import Path


def parse_log_file(log_path: str) -> dict:
    """Parse a failure log file and extract test data."""
    
    with open(log_path, 'r') as f:
        content = f.read()
    
    data = {
        'test_name': '',
        'timestamp': '',
        'error': '',
        'size': 0,
        'matrix_a': [],
        'vector_b': [],
        'expected_solution': [],
        'actual_solution': [],
        'max_error': 0,
        'tolerance': 0,
    }
    
    # Extract test name
    match = re.search(r'Test: (\w+)', content)
    if match:
        data['test_name'] = match.group(1)
    
    # Extract timestamp
    match = re.search(r'Timestamp: (\d+)', content)
    if match:
        data['timestamp'] = match.group(1)
    
    # Extract error message
    match = re.search(r'Error: (.+?)(?=\n\n|\n===)', content, re.DOTALL)
    if match:
        data['error'] = match.group(1).strip()
    
    # Extract matrix size
    match = re.search(r'Matrix Size: (\d+)x(\d+)', content)
    if match:
        data['size'] = int(match.group(1))
    
    # Extract Matrix A
    matrix_match = re.search(
        r'=== MATRIX A \(\d+x\d+\) ===\n([\s\S]+?)(?=\n\n|\n===)',
        content
    )
    if matrix_match:
        matrix_lines = matrix_match.group(1).strip().split('\n')
        for line in matrix_lines:
            # Extract values from lines like: [1.234e-05, 2.345e-06], // Row 0
            values_match = re.search(r'\[([\d\.\-e+]+(?:,\s*[\d\.\-e+]+)*)\]', line)
            if values_match:
                values = [float(v.strip()) for v in values_match.group(1).split(',')]
                data['matrix_a'].append(values)
    
    # Extract Vector B
    vector_b_match = re.search(
        r'=== VECTOR B \(size \d+\) ===\n\[([\d\.\-e+]+(?:,\s*[\d\.\-e+]+)*)\]',
        content
    )
    if vector_b_match:
        values = vector_b_match.group(1).split(',')
        data['vector_b'] = [float(v.strip()) for v in values]
    
    # Extract Expected Solution
    expected_match = re.search(
        r'=== EXPECTED SOLUTION ===\n\[([\d\.\-e+]+(?:,\s*[\d\.\-e+]+)*)\]',
        content
    )
    if expected_match:
        values = expected_match.group(1).split(',')
        data['expected_solution'] = [float(v.strip()) for v in values]
    
    # Extract Actual Solution
    actual_match = re.search(
        r'=== ACTUAL SOLUTION ===\n\[([\d\.\-e+]+(?:,\s*[\d\.\-e+]+)*)\]',
        content
    )
    if actual_match:
        values = actual_match.group(1).split(',')
        data['actual_solution'] = [float(v.strip()) for v in values]
    
    # Extract error analysis
    match = re.search(r'Maximum absolute error: ([\d\.\-e+]+)', content)
    if match:
        data['max_error'] = float(match.group(1))
    
    match = re.search(r'Tolerance used: ([\d\.\-e+]+)', content)
    if match:
        data['tolerance'] = float(match.group(1))
    
    return data


def generate_reproduction_test(data: dict) -> str:
    """Generate a Rust test case to reproduce the failure."""
    
    size = data['size']
    matrix_str = ""
    for i, row in enumerate(data['matrix_a']):
        values = ", ".join(f"{v:.15e}" for v in row)
        matrix_str += f"        [{values}], // Row {i}\n"
    
    b_vec_str = ", ".join(f"{v:.15e}" for v in data['vector_b'])
    expected_str = ", ".join(f"{v:.15e}" for v in data['expected_solution'])
    actual_str = ", ".join(f"{v:.15e}" for v in data['actual_solution'])
    
    test_code = f'''/// Reproduced test case from failure log
/// Original error: {data['error']}
/// Maximum error: {data['max_error']:.15e} (tolerance: {data['tolerance']:.15e})
#[test]
fn reproduce_{data['test_name']}_failure() {{
    use crate::solver::{{NalgebraSolver, Solver}};
    use crate::spot::Numeric;
    
    const SIZE: usize = {size};
    
    // Matrix A from failure log
    let a_mat: Vec<Vec<Numeric>> = vec![
{matrix_str}    ];
    
    // Vector B from failure log
    let b_vec: Vec<Numeric> = vec![{b_vec_str}];
    
    // Expected solution from failure log
    let expected: Vec<Numeric> = vec![{expected_str}];
    
    // Create and populate solver
    let mut solver = NalgebraSolver::new(SIZE).unwrap();
    
    for (idx, row) in a_mat.iter().enumerate() {{
        for (idy, val) in row.iter().enumerate() {{
            solver.insert_a(&(idx, idy, *val));
        }}
    }}
    
    for (idx, entry) in b_vec.iter().enumerate() {{
        solver.insert_b(&(idx, *entry));
    }}
    
    // Solve
    let solution = solver.solve().unwrap();
    
    // Verify against expected solution
    for (idx, (sol, exp)) in solution.iter().zip(expected.iter()).enumerate() {{
        let error = (sol - exp).abs();
        let tolerance = 100.0 * Numeric::EPSILON;
        
        assert!(
            error < tolerance,
            "Index {{}}: expected {{:.15e}}, got {{:.15e}}, error: {{:.15e}} (tolerance: {{:.15e}})",
            idx, exp, sol, error, tolerance
        );
    }}
}}
'''
    
    return test_code


def main():
    if len(sys.argv) < 2:
        print("Usage: python reproduce_failure.py <log_file>")
        print("Example: python reproduce_failure.py test-failures/nalgebra_solve_1234567890.log")
        sys.exit(1)
    
    log_path = sys.argv[1]
    
    if not Path(log_path).exists():
        print(f"Error: File not found: {log_path}")
        sys.exit(1)
    
    print(f"Parsing failure log: {log_path}")
    data = parse_log_file(log_path)
    
    if not data['test_name']:
        print("Error: Could not parse log file")
        sys.exit(1)
    
    print(f"\n=== Failure Summary ===")
    print(f"Test: {data['test_name']}")
    print(f"Timestamp: {data['timestamp']}")
    print(f"Matrix Size: {data['size']}x{data['size']}")
    print(f"Error: {data['error']}")
    print(f"Max Error: {data['max_error']:.15e}")
    print(f"Tolerance: {data['tolerance']:.15e}")
    print(f"Error exceeds tolerance: {data['max_error'] > data['tolerance']}")
    
    # Generate reproduction test
    test_code = generate_reproduction_test(data)
    
    # Save reproduction test
    output_path = Path("src/solver/tests/reproduced_failures.rs")
    with open(output_path, 'w') as f:
        f.write("// Auto-generated reproduction tests for flaky solver failures\n")
        f.write("// Generated from: " + log_path + "\n\n")
        f.write(test_code)
    
    print(f"\n✓ Reproduction test saved to: {output_path}")
    print(f"\nTo run the reproduction test:")
    print(f"  cargo test --lib reproduce_{data['test_name']}_failure")
    
    # Also print the seed command if available
    print(f"\nTip: You can also try running the original test with different seeds:")
    print(f"  SPLICE_TEST_SEED=12345 cargo test --lib {data['test_name']}")


if __name__ == "__main__":
    main()
