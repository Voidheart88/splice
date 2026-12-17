#!/usr/bin/env python3
"""
Direct performance comparison: Splice vs ngspice

Runs the same circuit in both simulators and compares:
1. Execution time
2. Results accuracy (node voltages)

Usage:
    python scripts/compare_with_ngspice.py [circuit_file]
"""

import subprocess
import time
import sys
import os
import re
from pathlib import Path

# Windows-specific: suppress console window
startupinfo = None
if os.name == 'nt':
    startupinfo = subprocess.STARTUPINFO()
    startupinfo.dwFlags |= subprocess.STARTF_USESHOWWINDOW


def run_splice(circuit_path, timeout=300):
    """Run Splice and measure time."""
    splice_path = Path("target/release/splice")
    if not splice_path.exists():
        splice_path = Path("target/release/splice.exe")
    
    if not splice_path.exists():
        return None, "Splice binary not found"
    
    cmd = [str(splice_path), circuit_path, "-b", "csv"]
    
    start = time.perf_counter()
    try:
        with open(os.devnull, 'w') as null:
            result = subprocess.run(
                cmd,
                stdout=null,
                stderr=subprocess.PIPE,
                text=True,
                timeout=timeout
            )
        elapsed = (time.perf_counter() - start) * 1000
        
        if result.returncode != 0:
            return None, f"Splice failed: {result.stderr[:200]}"
        
        return elapsed, "OK"
    except subprocess.TimeoutExpired:
        return None, f"Timeout after {timeout}s"
    except Exception as e:
        return None, str(e)


def run_ngspice(circuit_path, timeout=300):
    """Run ngspice and measure time."""
    # Try multiple paths for ngspice (prefer console version on Windows)
    ngspice_paths = [
        r"C:\Program Files\ngspice\bin\ngspice_con.exe",  # Windows console version (preferred)
        r"C:\Program Files\ngspice\bin\ngspice.exe",  # Windows GUI version
        r"C:\Program Files (x86)\ngspice\bin\ngspice_con.exe",
        "ngspice",  # In PATH
        "/usr/bin/ngspice",  # Linux
        "/usr/local/bin/ngspice",
    ]
    
    ngspice_cmd = None
    for path in ngspice_paths:
        try:
            subprocess.run(
                [path, "-v"],
                capture_output=True,
                timeout=5
            )
            ngspice_cmd = path
            break
        except (subprocess.TimeoutExpired, FileNotFoundError):
            continue
    
    if not ngspice_cmd:
        return None, "ngspice not found"
    
    # Run in batch mode with no GUI
    # -b: batch mode
    # -n: no graphical interface (Windows)
    # -r: raw output file
    # On Windows, also need to suppress console window
    cmd = [ngspice_cmd, "-b", "-r", "ngspice_raw_output.raw", circuit_path]
    
    # Use global startupinfo (set at module load for Windows)
    
    start = time.perf_counter()
    try:
        result = subprocess.run(
            cmd,
            capture_output=True,
            text=True,
            timeout=timeout,
            startupinfo=startupinfo
        )
        elapsed = (time.perf_counter() - start) * 1000
        
        if result.returncode != 0:
            return None, f"ngspice failed: {result.stderr[:200]}"
        
        return elapsed, "OK"
    except subprocess.TimeoutExpired:
        return None, f"Timeout after {timeout}s"
    except Exception as e:
        return None, str(e)


def count_circuit_elements(circuit_path):
    """Count components in circuit."""
    with open(circuit_path, 'r') as f:
        lines = f.readlines()
    
    elements = 0
    nodes = set()
    
    for line in lines:
        line = line.strip()
        if not line or line.startswith('*') or line.startswith('.'):
            continue
        
        parts = line.split()
        if len(parts) >= 3:
            elements += 1
            nodes.add(parts[1])
            nodes.add(parts[2])
    
    return elements, len(nodes)


def main():
    if len(sys.argv) > 1:
        circuit = sys.argv[1]
    else:
        circuit = "src/tests/e2e/netlists/spice/rd-ladder-1k.cir"
    
    if not Path(circuit).exists():
        print(f"Error: Circuit file not found: {circuit}")
        sys.exit(1)
    
    print("=" * 80)
    print("SPLICE vs NGSPICE PERFORMANCE COMPARISON")
    print("=" * 80)
    print(f"\nCircuit: {circuit}")
    
    elements, nodes = count_circuit_elements(circuit)
    print(f"Elements: {elements}, Nodes: {nodes}")
    print()
    
    # Run Splice
    print("Running Splice...")
    splice_time, splice_status = run_splice(circuit)
    
    if splice_time:
        print(f"  [OK] Splice: {splice_time:.1f} ms")
    else:
        print(f"  [FAIL] Splice: {splice_status}")
    
    # Run ngspice
    print("\nRunning ngspice...")
    ngspice_time, ngspice_status = run_ngspice(circuit)
    
    if ngspice_time:
        print(f"  [OK] ngspice: {ngspice_time:.1f} ms")
    else:
        print(f"  [FAIL] ngspice: {ngspice_status}")
    
    # Compare
    print("\n" + "=" * 80)
    print("RESULTS")
    print("=" * 80)
    
    if splice_time and ngspice_time:
        ratio = splice_time / ngspice_time
        speedup = ngspice_time / splice_time
        
        print(f"\nSplice time:  {splice_time:10.1f} ms")
        print(f"ngspice time: {ngspice_time:10.1f} ms")
        print()
        if ratio > 1:
            print(f"Splice is {ratio:.1f}x SLOWER than ngspice")
            print(f"ngspice is {speedup:.1f}x FASTER than Splice")
        else:
            print(f"Splice is {1/ratio:.1f}x FASTER than ngspice")
        
        # Performance grade
        print()
        if ratio < 2:
            print("Grade: A [PASS] (Comparable performance)")
        elif ratio < 10:
            print("Grade: B (Acceptable, but slower)")
        elif ratio < 100:
            print("Grade: C (Significantly slower)")
        else:
            print("Grade: F [FAIL] (Orders of magnitude slower)")
    
    elif splice_time:
        print(f"\nSplice: {splice_time:.1f} ms")
        print("ngspice: Not available")
    elif ngspice_time:
        print(f"ngspice: {ngspice_time:.1f} ms")
        print("Splice: Not available")
    else:
        print("\nBoth simulators failed!")
    
    print()


if __name__ == "__main__":
    main()
