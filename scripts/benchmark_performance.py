#!/usr/bin/env python3
"""
Splice Performance Benchmarking Script

Runs Splice and ngspice on test circuits, compares performance and accuracy.
Results are saved to reports/PERFORMANCE_MONITORING.md

Usage:
    python scripts/benchmark_performance.py [--circuit CIRCUIT] [--solver SOLVER]
    
Examples:
    python scripts/benchmark_performance.py
    python scripts/benchmark_performance.py --circuit src/tests/e2e/netlists/spice/rd-ladder-1k.cir
    python scripts/benchmark_performance.py --solver FaerSparse
"""

import subprocess
import time
import sys
import os
import re
import json
from datetime import datetime
from pathlib import Path

# Test circuits to benchmark
TEST_CIRCUITS = [
    "src/tests/e2e/netlists/spice/rc_transient_test.cir",
    "src/tests/e2e/netlists/spice/rd-ladder-1k.cir",
    "src/tests/e2e/netlists/size/rd-ladder-10k.cir",
    "src/tests/e2e/netlists/size/rd-ladder-20k.cir",
    "src/tests/e2e/netlists/size/rd-ladder-50k.cir",
    "src/tests/e2e/netlists/spice/test_rlc_transient.cir",
    "src/tests/e2e/netlists/spice/simple_ac.cir",
]

SOLVERS = ["Faer", "FaerSparse", "Nalgebra", "RSparse"]


def get_git_commit():
    """Get current git commit hash."""
    try:
        result = subprocess.run(
            ["git", "rev-parse", "HEAD"],
            capture_output=True,
            text=True,
            check=True
        )
        return result.stdout.strip()[:8]
    except subprocess.CalledProcessError:
        return "unknown"


def get_rust_version():
    """Get Rust compiler version."""
    try:
        result = subprocess.run(
            ["rustc", "--version"],
            capture_output=True,
            text=True,
            check=True
        )
        return result.stdout.strip()
    except subprocess.CalledProcessError:
        return "unknown"


def build_release():
    """Build Splice in release mode."""
    print("Building Splice in release mode...")
    result = subprocess.run(
        ["cargo", "build", "--release"],
        capture_output=True,
        text=True
    )
    if result.returncode != 0:
        print(f"Build failed:\n{result.stderr}")
        sys.exit(1)
    print("Build successful.\n")


def run_splice(circuit_path, solver="Faer", timeout=300):
    """
    Run Splice on a circuit and measure execution time.
    
    Returns:
        dict: {time_ms, memory_kb, success, output}
    """
    splice_path = Path("target/release/splice")
    if not splice_path.exists():
        # Try Windows path
        splice_path = Path("target/release/splice.exe")
    
    if not splice_path.exists():
        print(f"Error: Splice binary not found. Run 'cargo build --release' first.")
        return None
    
    # Build command
    # Redirect stdout to null device (Splice outputs CSV to stdout by default)
    # Use NUL (Windows) or /dev/null (Linux)
    null_device = "NUL" if os.name == 'nt' else "/dev/null"
    cmd = [str(splice_path), circuit_path, "-b", "csv"]
    
    # Add solver option if not default
    if solver and solver != "Faer":
        # Convert solver name to CLI format
        if solver == "FaerSparse":
            solver_cli = "faer-sparse"
        elif solver == "Nalgebra":
            solver_cli = "nalgebra"
        elif solver == "RSparse":
            solver_cli = "rsparse"
        else:
            solver_cli = solver.lower()
        cmd.extend(["-s", solver_cli])
    
    # Measure time
    start_time = time.perf_counter()
    
    try:
        # Redirect stdout to null device to avoid capturing large CSV output
        with open(os.devnull, 'w') as null_file:
            result = subprocess.run(
                cmd,
                stdout=null_file,
                stderr=subprocess.PIPE,
                text=True,
                timeout=timeout
            )
        elapsed_ms = (time.perf_counter() - start_time) * 1000
        
        # Get memory usage (approximate from process info)
        # On Linux we could use /proc, on Windows use psutil
        # For now, just return timing
        return {
            "time_ms": elapsed_ms,
            "memory_kb": None,  # Would need psutil for cross-platform
            "success": result.returncode == 0,
            "output": "",
            "error": result.stderr[:200] if result.stderr else ""
        }
        
    except subprocess.TimeoutExpired:
        return {
            "time_ms": timeout * 1000,
            "memory_kb": None,
            "success": False,
            "error": f"Timeout after {timeout}s"
        }
    except Exception as e:
        return {
            "time_ms": 0,
            "memory_kb": None,
            "success": False,
            "error": str(e)
        }


def run_ngspice(circuit_path, timeout=300):
    """
    Run ngspice on a circuit and measure execution time.
    
    Returns:
        dict: {time_ms, success, output}
    """
    # Check if ngspice is available
    try:
        subprocess.run(
            ["ngspice", "-v"],
            capture_output=True,
            timeout=5
        )
    except (subprocess.TimeoutExpired, FileNotFoundError):
        return {
            "time_ms": None,
            "success": False,
            "error": "ngspice not found in PATH"
        }
    
    # Run ngspice in batch mode
    cmd = ["ngspice", "-b", circuit_path]
    
    start_time = time.perf_counter()
    
    try:
        result = subprocess.run(
            cmd,
            capture_output=True,
            text=True,
            timeout=timeout
        )
        elapsed_ms = (time.perf_counter() - start_time) * 1000
        
        return {
            "time_ms": elapsed_ms,
            "success": result.returncode == 0,
            "output": result.stdout[:200] if result.stdout else "",
            "error": result.stderr[:200] if result.stderr else ""
        }
        
    except subprocess.TimeoutExpired:
        return {
            "time_ms": timeout * 1000,
            "success": False,
            "error": f"Timeout after {timeout}s"
        }
    except Exception as e:
        return {
            "time_ms": 0,
            "success": False,
            "error": str(e)
        }


def count_nodes(circuit_path):
    """Estimate number of nodes in a circuit."""
    try:
        with open(circuit_path, 'r') as f:
            content = f.read()
        
        # Count unique node numbers (very rough estimate)
        nodes = set()
        for line in content.split('\n'):
            line = line.strip()
            if line and not line.startswith('*') and not line.startswith('.'):
                parts = line.split()
                if len(parts) >= 3:
                    # Assume format: Name Node1 Node2 ...
                    nodes.add(parts[1])
                    nodes.add(parts[2])
        
        return len(nodes)
    except Exception:
        return 0


def format_table_row(circuit, nodes, splice_time, ngspice_time, ratio, solver):
    """Format a table row for the results."""
    splice_str = f"{splice_time:.1f} ms" if splice_time else "N/A"
    ngspice_str = f"{ngspice_time:.1f} ms" if ngspice_time else "N/A"
    ratio_str = f"{ratio:.2f}x" if ratio else "N/A"
    
    return f"| {circuit} | {nodes:,} | {splice_str} | {ngspice_str} | {ratio_str} | {solver} |"


def run_benchmarks(selected_circuit=None, selected_solver=None):
    """Run benchmarks on all test circuits."""
    print("=" * 80)
    print("SPLICE PERFORMANCE BENCHMARK")
    print("=" * 80)
    print(f"Date: {datetime.now().strftime('%Y-%m-%d %H:%M:%S')}")
    print(f"Git Commit: {get_git_commit()}")
    print(f"Rust Version: {get_rust_version()}")
    print()
    
    # Build first
    build_release()
    
    # Filter circuits if specified
    circuits = TEST_CIRCUITS
    if selected_circuit:
        circuits = [c for c in TEST_CIRCUITS if selected_circuit in c]
        if not circuits:
            print(f"Warning: No circuits matching '{selected_circuit}'")
            circuits = TEST_CIRCUITS
    
    # Filter solvers if specified
    solvers = SOLVERS
    if selected_solver:
        solvers = [s for s in SOLVERS if selected_solver.lower() in s.lower()]
        if not solvers:
            print(f"Warning: Solver '{selected_solver}' not found")
            solvers = SOLVERS
    
    results = []
    
    for circuit in circuits:
        if not Path(circuit).exists():
            print(f"Skipping {circuit} (file not found)")
            continue
        
        nodes = count_nodes(circuit)
        print(f"\nBenchmarking {circuit} (~{nodes} nodes)...")
        
        for solver in solvers:
            print(f"  Solver: {solver}")
            
            # Run Splice
            print(f"    Running Splice...", end=" ", flush=True)
            splice_result = run_splice(circuit, solver)
            
            if splice_result and splice_result["success"]:
                print(f"{splice_result['time_ms']:.1f} ms")
            else:
                print(f"FAILED: {splice_result['error'] if splice_result else 'unknown'}")
            
            # Run ngspice (only once per circuit, not per solver)
            if solver == solvers[0]:  # First solver only
                print(f"    Running ngspice...", end=" ", flush=True)
                ngspice_result = run_ngspice(circuit)
                
                if ngspice_result and ngspice_result["success"]:
                    print(f"{ngspice_result['time_ms']:.1f} ms")
                else:
                    print(f"FAILED: {ngspice_result['error'] if ngspice_result else 'unknown'}")
                    ngspice_result = {"time_ms": None}
            else:
                ngspice_result = results[-1] if results else {"time_ms": None}
            
            # Calculate ratio
            ngspice_time = ngspice_result.get("time_ms") if ngspice_result else None
            splice_time = splice_result["time_ms"] if splice_result and splice_result["success"] else None
            
            if splice_time and ngspice_time and ngspice_time > 0:
                ratio = splice_time / ngspice_time
            else:
                ratio = None
            
            results.append({
                "circuit": circuit,
                "nodes": nodes,
                "solver": solver,
                "splice_time_ms": splice_time,
                "ngspice_time_ms": ngspice_time,
                "ratio": ratio
            })
    
    return results


def save_results(results, output_file="reports/PERFORMANCE_RESULTS.json"):
    """Save results to JSON file."""
    data = {
        "date": datetime.now().isoformat(),
        "git_commit": get_git_commit(),
        "rust_version": get_rust_version(),
        "results": results
    }
    
    with open(output_file, 'w') as f:
        json.dump(data, f, indent=2)
    
    print(f"\nResults saved to {output_file}")


def print_summary(results):
    """Print a summary table of results."""
    print("\n" + "=" * 80)
    print("SUMMARY")
    print("=" * 80)
    print()
    print("| Circuit | Nodes | Splice Time | ngspice Time | Ratio | Solver |")
    print("|---------|-------|-------------|--------------|-------|--------|")
    
    for r in results:
        print(format_table_row(
            Path(r["circuit"]).name,
            r["nodes"],
            r["splice_time_ms"],
            r["ngspice_time_ms"],
            r["ratio"],
            r["solver"]
        ))
    
    print()
    
    # Calculate averages
    valid_ratios = [r["ratio"] for r in results if r["ratio"] is not None]
    if valid_ratios:
        avg_ratio = sum(valid_ratios) / len(valid_ratios)
        print(f"Average Splice/ngspice ratio: {avg_ratio:.2f}x")
        print(f"(Lower is better. 1.0x = same speed, 10.0x = 10x slower)")
    else:
        print("No valid comparisons available")


def main():
    import argparse
    
    parser = argparse.ArgumentParser(description="Splice Performance Benchmarking")
    parser.add_argument(
        "--circuit",
        type=str,
        help="Run only on circuits matching this pattern"
    )
    parser.add_argument(
        "--solver",
        type=str,
        help="Run only with this solver (Faer, FaerSparse, Nalgebra, RSparse)"
    )
    parser.add_argument(
        "--output",
        type=str,
        default="reports/PERFORMANCE_RESULTS.json",
        help="Output file for results (JSON)"
    )
    
    args = parser.parse_args()
    
    # Run benchmarks
    results = run_benchmarks(args.circuit, args.solver)
    
    if not results:
        print("\nNo results to report.")
        return 1
    
    # Save results
    save_results(results, args.output)
    
    # Print summary
    print_summary(results)
    
    return 0


if __name__ == "__main__":
    sys.exit(main())
