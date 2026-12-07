#!/usr/bin/env python3
"""
Generate resistor ladder circuits and compare Splice vs ngspice performance.

Creates circuits with 10, 100, 1000, 5000 nodes and measures both simulators.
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


def generate_ladder(num_sections, filename):
    """Generate a resistor ladder circuit."""
    lines = [f"* Resistor Ladder - {num_sections} sections"]
    lines.append("V1 1 0 5")
    
    for i in range(num_sections):
        node1 = i + 1
        node2 = i + 2
        lines.append(f"R{node1} {node1} {node2} 100")
    
    # Final resistor to ground
    lines.append(f"R{num_sections + 1} {num_sections + 1} 0 100")
    lines.append(".op")
    
    with open(filename, 'w') as f:
        f.write('\n'.join(lines))
    
    return num_sections + 2  # nodes


def run_splice(circuit_path, timeout=300):
    """Run Splice and measure time."""
    splice_path = Path("target/release/splice")
    if not splice_path.exists():
        splice_path = Path("target/release/splice.exe")
    
    if not splice_path.exists():
        return None, "Splice not found"
    
    cmd = [str(splice_path), circuit_path, "-b", "csv"]
    
    start = time.perf_counter()
    try:
        with open(os.devnull, 'w') as null:
            result = subprocess.run(cmd, stdout=null, stderr=subprocess.PIPE, 
                                   text=True, timeout=timeout, startupinfo=startupinfo)
        elapsed = (time.perf_counter() - start) * 1000
        
        if result.returncode != 0:
            return None, f"Failed: {result.stderr[:100]}"
        return elapsed, "OK"
    except Exception as e:
        return None, str(e)


def run_ngspice(circuit_path, timeout=300):
    """Run ngspice and measure time."""
    ngspice_paths = [
        r"C:\Program Files\ngspice\bin\ngspice_con.exe",
        r"C:\Program Files\ngspice\bin\ngspice.exe",
        "ngspice",
    ]
    
    ngspice_cmd = None
    for path in ngspice_paths:
        try:
            subprocess.run([path, "-v"], capture_output=True, timeout=5)
            ngspice_cmd = path
            break
        except:
            continue
    
    if not ngspice_cmd:
        return None, "ngspice not found"
    
    cmd = [ngspice_cmd, "-b", "-r", "ngspice_temp.raw", circuit_path]
    
    start = time.perf_counter()
    try:
        result = subprocess.run(cmd, capture_output=True, text=True, 
                               timeout=timeout, startupinfo=startupinfo)
        elapsed = (time.perf_counter() - start) * 1000
        
        if result.returncode != 0:
            return None, f"Failed: {result.stderr[:100]}"
        return elapsed, "OK"
    except Exception as e:
        return None, str(e)


def main():
    print("=" * 80)
    print("SPLICE vs NGSPICE - SCALING COMPARISON")
    print("=" * 80)
    print()
    
    # Test different sizes
    sizes = [10, 50, 100, 200, 500, 1000]
    
    results = []
    
    for size in sizes:
        filename = f"test/ladder_{size}.cir"
        nodes = generate_ladder(size, filename)
        
        print(f"\nTesting {size} sections ({nodes} nodes)...")
        
        # Run Splice
        splice_time, splice_status = run_splice(filename)
        splice_str = f"{splice_time:.1f} ms" if splice_time else splice_status
        
        if splice_time:
            print(f"  Splice:  {splice_time:8.1f} ms")
        else:
            print(f"  Splice:  {splice_status}")
        
        # Run ngspice
        ngspice_time, ngspice_status = run_ngspice(filename)
        ngspice_str = f"{ngspice_time:.1f} ms" if ngspice_time else ngspice_status
        
        if ngspice_time:
            print(f"  ngspice: {ngspice_time:8.1f} ms")
        else:
            print(f"  ngspice: {ngspice_status}")
        
        # Calculate ratio
        if splice_time and ngspice_time:
            ratio = splice_time / ngspice_time
            print(f"  Ratio:   {ratio:8.2f}x (Splice/ngspice)")
            results.append((size, nodes, splice_time, ngspice_time, ratio))
        else:
            results.append((size, nodes, splice_time, ngspice_time, None))
    
    # Print summary table
    print("\n" + "=" * 80)
    print("SUMMARY")
    print("=" * 80)
    print(f"\n{'Nodes':>8} | {'Splice (ms)':>12} | {'ngspice (ms)':>12} | {'Ratio':>8} | {'Grade':>10}")
    print("-" * 80)
    
    for size, nodes, splice_time, ngspice_time, ratio in results:
        splice_str = f"{splice_time:12.1f}" if splice_time else "N/A"
        ngspice_str = f"{ngspice_time:12.1f}" if ngspice_time else "N/A"
        ratio_str = f"{ratio:8.2f}x" if ratio else "N/A"
        
        if ratio:
            if ratio < 2:
                grade = "A [PASS]"
            elif ratio < 10:
                grade = "B"
            elif ratio < 100:
                grade = "C"
            else:
                grade = "F [FAIL]"
        else:
            grade = "N/A"
        
        print(f"{nodes:8} | {splice_str} | {ngspice_str} | {ratio_str} | {grade:>10}")
    
    print()


if __name__ == "__main__":
    main()
