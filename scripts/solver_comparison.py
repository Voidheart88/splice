#!/usr/bin/env python3
"""
Compare all 5 solver backends on linear vs nonlinear circuits.

Tests: Splice, Faer, FaerSparse, Nalgebra, RSparse
Circuits: Linear (resistors only) vs Nonlinear (with diodes)
"""

import subprocess
import time
import sys
import os
from pathlib import Path

# Windows: suppress console window
startupinfo = None
if os.name == 'nt':
    startupinfo = subprocess.STARTUPINFO()
    startupinfo.dwFlags |= subprocess.STARTF_USESHOWWINDOW

SOLVERS = ["splice", "nalgebra", "faer", "faer-sparse", "rsparse"]
SOLVER_NAMES = {
    "nalgebra": "Nalgebra",
    "faer": "Faer (dense)",
    "faer-sparse": "FaerSparse",
    "rsparse": "RSparse"
}


def run_splice(circuit_path, solver, timeout=300):
    """Run Splice with specified solver."""
    splice_path = Path("target/release/splice")
    if not splice_path.exists():
        splice_path = Path("target/release/splice.exe")
    
    if not splice_path.exists():
        return None, "Splice not found"
    
    cmd = [str(splice_path), circuit_path, "-b", "csv", "-s", solver]
    
    start = time.perf_counter()
    try:
        with open(os.devnull, 'w') as null:
            result = subprocess.run(
                cmd, stdout=null, stderr=subprocess.PIPE,
                text=True, timeout=timeout, startupinfo=startupinfo
            )
        elapsed = (time.perf_counter() - start) * 1000
        
        if result.returncode != 0:
            return None, f"Failed: {result.stderr[:100]}"
        return elapsed, "OK"
    except Exception as e:
        return None, str(e)


def main():
    print("=" * 80)
    print("SOLVER COMPARISON: Linear vs Nonlinear Circuits")
    print("=" * 80)
    print()
    
    # Test circuits
    test_cases = [
        ("src/tests/e2e/netlists/spice/compare_1k.cir", "Linear (1k resistors)", 1002),
        ("src/tests/e2e/netlists/spice/rd-ladder-1k.cir", "Nonlinear (1k diodes)", 1002),
    ]
    
    for circuit, description, nodes in test_cases:
        if not Path(circuit).exists():
            print(f"Skipping {circuit} (not found)")
            continue
        
        print(f"\n{'=' * 80}")
        print(f"Circuit: {description} ({nodes} nodes)")
        print(f"File: {circuit}")
        print(f"{'=' * 80}")
        print()
        
        results = []
        
        for solver in SOLVERS:
            print(f"Testing {SOLVER_NAMES[solver]:15}...", end=" ", flush=True)
            
            time_ms, status = run_splice(circuit, solver)
            
            if time_ms:
                print(f"{time_ms:8.1f} ms")
                results.append((solver, SOLVER_NAMES[solver], time_ms))
            else:
                print(f"FAILED: {status}")
                results.append((solver, SOLVER_NAMES[solver], None))
        
        # Print summary
        print()
        print("Summary:")
        print(f"{'Solver':15} | {'Time (ms)':>12} | {'Relative':>10}")
        print("-" * 42)
        
        # Sort by time (fastest first)
        valid_results = [(s, n, t) for s, n, t in results if t is not None]
        valid_results.sort(key=lambda x: x[2])
        
        if valid_results:
            fastest = valid_results[0][2]
            for solver, name, time_ms in valid_results:
                relative = time_ms / fastest
                marker = "[FASTEST]" if time_ms == fastest else ""
                print(f"{name:15} | {time_ms:12.1f} | {relative:10.2f}x {marker}")
        else:
            print("No successful runs!")
    
    print("\n" + "=" * 80)
    print("CONCLUSIONS")
    print("=" * 80)
    print()
    print("Key Questions:")
    print("1. Which solver is fastest for LINEAR circuits?")
    print("2. Which solver is fastest for NONLINEAR circuits?")
    print("3. Is the Newton-Raphson loop the bottleneck?")
    print()
    print("Expected:")
    print("- Linear: Sparse solvers (RSparse, FaerSparse) should dominate")
    print("- Nonlinear: All solvers slow due to Newton-Raphson iteration")
    print("- If nonlinear is 100x+ slower → Newton-Raphson is the bottleneck")
    print()


if __name__ == "__main__":
    main()
