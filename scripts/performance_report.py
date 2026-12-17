#!/usr/bin/env python3
"""
Generate performance report from benchmark results.

Usage:
    python scripts/performance_report.py [results.json]
"""

import json
import sys
from datetime import datetime
from pathlib import Path


def load_results(filepath):
    """Load benchmark results from JSON file."""
    with open(filepath, 'r') as f:
        return json.load(f)


def generate_markdown_report(data):
    """Generate a Markdown performance report."""
    report = []
    report.append("# Performance Report\n")
    report.append(f"**Date:** {datetime.fromisoformat(data['date']).strftime('%Y-%m-%d %H:%M:%S')}\n")
    report.append(f"**Git Commit:** `{data['git_commit']}`\n")
    report.append(f"**Rust Version:** {data['rust_version']}\n")
    report.append("\n---\n")
    
    # Group results by circuit
    circuits = {}
    for result in data['results']:
        circuit = result['circuit']
        if circuit not in circuits:
            circuits[circuit] = []
        circuits[circuit].append(result)
    
    report.append("## Results by Circuit\n")
    
    for circuit, results in sorted(circuits.items()):
        circuit_name = Path(circuit).name
        nodes = results[0]['nodes']
        
        report.append(f"### {circuit_name} (~{nodes:,} nodes)\n")
        report.append("| Solver | Splice Time | ngspice Time | Ratio |\n")
        report.append("|--------|-------------|--------------|-------|\n")
        
        for r in results:
            splice_str = f"{r['splice_time_ms']:.1f} ms" if r['splice_time_ms'] else "N/A"
            ngspice_str = f"{r['ngspice_time_ms']:.1f} ms" if r['ngspice_time_ms'] else "N/A"
            ratio_str = f"{r['ratio']:.2f}x" if r['ratio'] else "N/A"
            
            report.append(f"| {r['solver']} | {splice_str} | {ngspice_str} | {ratio_str} |\n")
        
        report.append("\n")
    
    # Summary statistics
    report.append("## Summary Statistics\n")
    
    valid_ratios = [r['ratio'] for r in data['results'] if r['ratio'] is not None]
    if valid_ratios:
        avg_ratio = sum(valid_ratios) / len(valid_ratios)
        min_ratio = min(valid_ratios)
        max_ratio = max(valid_ratios)
        
        report.append(f"- **Average Ratio:** {avg_ratio:.2f}x (Splice is {avg_ratio:.1f}x slower than ngspice)\n")
        report.append(f"- **Best Case:** {min_ratio:.2f}x\n")
        report.append(f"- **Worst Case:** {max_ratio:.2f}x\n")
        report.append(f"- **Samples:** {len(valid_ratios)}\n")
    else:
        report.append("- No valid comparisons available\n")
    
    # Solver comparison
    report.append("\n## Solver Comparison\n")
    
    solver_times = {}
    for r in data['results']:
        solver = r['solver']
        if solver not in solver_times:
            solver_times[solver] = []
        if r['splice_time_ms']:
            solver_times[solver].append(r['splice_time_ms'])
    
    report.append("| Solver | Avg Time (ms) | Min Time (ms) | Max Time (ms) | Samples |\n")
    report.append("|--------|---------------|---------------|---------------|---------|\n")
    
    for solver, times in sorted(solver_times.items()):
        if times:
            avg_time = sum(times) / len(times)
            min_time = min(times)
            max_time = max(times)
            report.append(f"| {solver} | {avg_time:.1f} | {min_time:.1f} | {max_time:.1f} | {len(times)} |\n")
    
    report.append("\n")
    
    return "".join(report)


def main():
    # Default to most recent results file
    default_file = "reports/PERFORMANCE_RESULTS.json"
    
    if len(sys.argv) > 1:
        filepath = sys.argv[1]
    else:
        filepath = default_file
    
    if not Path(filepath).exists():
        print(f"Error: Results file not found: {filepath}")
        print(f"Run 'python scripts/benchmark_performance.py' first.")
        sys.exit(1)
    
    # Load results
    data = load_results(filepath)
    
    # Generate report
    report = generate_markdown_report(data)
    
    # Save report
    report_file = Path(filepath).with_suffix('.md')
    with open(report_file, 'w') as f:
        f.write(report)
    
    print(f"Report generated: {report_file}")
    print("\n" + "=" * 80)
    print(report)


if __name__ == "__main__":
    main()
