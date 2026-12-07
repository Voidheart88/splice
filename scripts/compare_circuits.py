#!/usr/bin/env python3
"""
Splice Circuit Comparison Script

Generates various circuit netlists matching the exact format used by
Splice's SPICE frontend, runs Splice simulations, and outputs
comparison data in YAML format.

Circuit types supported (all working with Splice):
- R - Ladders (series resistors)
- RC - Ladders (resistor-capacitor ladders)
- RLC - Ladders (resistor-capacitor-inductor ladders)
- RD - Ladders (resistor-diode ladders)

Circuit types requiring further work (grid format):
- R - Square-Grid
- RC - Square-Grid
- RC - Checker-Grid
- RD - Square-Grid
- RD - Checker-Grid
"""

import subprocess
import time
import sys
import os
import math
import yaml
from pathlib import Path
from datetime import datetime

# Windows-specific: suppress console window
startupinfo = None
if os.name == 'nt':
    startupinfo = subprocess.STARTUPINFO()
    startupinfo.dwFlags |= subprocess.STARTF_USESHOWWINDOW


def run_splice(circuit_path, timeout=300):
    """Run Splice and measure time."""
    splice_path = Path("target/release/splice.exe")
    
    if not splice_path.exists():
        splice_path = Path("target/release/splice")
    
    if not splice_path.exists():
        return None, "Splice binary not found", None
    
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
            return None, f"Splice failed: {result.stderr[:200]}", None
        
        return elapsed, "OK", None
    except subprocess.TimeoutExpired:
        return None, f"Timeout after {timeout}s", None
    except Exception as e:
        return None, str(e), None


def run_ngspice(circuit_path, timeout=300):
    """Run ngspice and measure time."""
    ngspice_paths = [
        r"C:\Program Files\ngspice\bin\ngspice_con.exe",
        r"C:\Program Files\ngspice\bin\ngspice.exe",
        r"C:\Program Files (x86)\ngspice\bin\ngspice_con.exe",
        "ngspice",
        "/usr/bin/ngspice",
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
        return None, "ngspice not found", None
    
    cmd = [ngspice_cmd, "-b", "-r", "ngspice_raw_output.raw", circuit_path]
    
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
            return None, f"ngspice failed: {result.stderr[:200]}", None
        
        return elapsed, "OK", None
    except subprocess.TimeoutExpired:
        return None, f"Timeout after {timeout}s", None
    except Exception as e:
        return None, str(e), None


def count_circuit_elements(circuit_path):
    """Count components in circuit (excluding comments, directives)."""
    with open(circuit_path, 'r') as f:
        lines = f.readlines()
    
    elements = 0
    nodes = set()
    component_types = {}
    
    for line in lines:
        line = line.strip()
        if not line or line.startswith('*') or line.startswith('.'):
            continue
        
        parts = line.split()
        if len(parts) >= 3:
            el_type = parts[0].upper()
            # Skip .op and .end directives
            if el_type in ('.OP', '.END'):
                continue
            elements += 1
            nodes.add(parts[1])
            nodes.add(parts[2])
            component_types[el_type] = component_types.get(el_type, 0) + 1
    
    return elements, len(nodes), component_types


def generate_r_ladder(n_sections):
    """Generate R-ladder netlist with N sections.
    
    Format based on working test circuits (test_op.cir):
    V1 <node1> <node2> <voltage>
    R1 <node1> <node2> <R>
    .op
    """
    lines = []
    lines.append(f"V1 1 0 5")  # 5V source
    r_val = 100  # Ohm
    
    # First resistor
    lines.append(f"R1 1 2 {r_val}")
    
    # Middle resistors
    for i in range(2, n_sections + 1):
        lines.append(f"R{i} {i} {i + 1} {r_val}")
    
    # Last resistor to ground
    lines.append(f"R{n_sections + 1} {n_sections + 1} 0 {r_val}")
    
    # Operating point
    lines.append(f".op")
    
    return "\n".join(lines)


def generate_rc_ladder(n_sections):
    """Generate RC-ladder netlist with N sections.
    
    Format: V1 1 0 5, R1 1 2 100, C1 2 0 1e-6, R2 2 3 100, C2 3 0 1e-6, ...
    """
    lines = []
    lines.append(f"V1 1 0 5")  # 5V source
    r_val = 100  # Ohm
    c_val = 1e-6  # Farad
    
    # First resistor
    lines.append(f"R1 1 2 {r_val}")
    
    # First capacitor to ground
    lines.append(f"C1 2 0 {c_val}")
    
    # Middle sections: resistor then capacitor
    for i in range(2, n_sections + 1):
        lines.append(f"R{i} {i} {i + 1} {r_val}")
        lines.append(f"C{i} {i + 1} 0 {c_val}")
    
    # Operating point and transient
    lines.append(f".op")
    lines.append(f".tran 1m 10m")
    
    return "\n".join(lines)


def generate_rlc_ladder(n_sections):
    """Generate RLC-ladder netlist with N sections.
    
    Format: R1, L1, C1, R2, L2, C2, ...
    """
    lines = []
    lines.append(f"V1 1 0 5")  # 5V source
    r_val = 100  # Ohm
    l_val = 1e-6  # Henry
    c_val = 1e-6  # Farad
    
    # First R, L, C
    lines.append(f"R1 1 2 {r_val}")
    lines.append(f"L1 2 0 {l_val}")
    lines.append(f"C1 2 0 {c_val}")
    
    # Middle sections: R, L, C
    for i in range(2, n_sections + 1):
        lines.append(f"R{i} {i} {i + 1} {r_val}")
        lines.append(f"L{i} {i + 1} 0 {l_val}")
        lines.append(f"C{i} {i + 1} 0 {c_val}")
    
    # Operating point and transient
    lines.append(f".op")
    lines.append(f".tran 1m 10m")
    
    return "\n".join(lines)


def generate_rd_ladder(n_sections):
    """Generate RD-ladder netlist with N sections (resistor-diode).
    
    Format: R1 <node> <node_next> <R>, D1 <node_next> 0 (diode to ground)
    Diode format based on working test circuits.
    """
    lines = []
    lines.append(f"V1 1 0 5")  # 5V source
    r_val = 100  # Ohm
    
    # First resistor
    lines.append(f"R1 1 2 {r_val}")
    
    # First diode to ground
    lines.append(f"D1 2 0")
    
    # Middle sections: resistor then diode to ground
    for i in range(2, n_sections + 1):
        lines.append(f"R{i} {i} {i + 1} {r_val}")
        lines.append(f"D{i} {i + 1} 0")
    
    # Last resistor
    lines.append(f"R{n_sections + 1} {n_sections + 1} 0 {r_val}")
    
    # Last diode
    lines.append(f"D{n_sections + 1} {n_sections + 1} 0")
    
    # Operating point
    lines.append(f".op")
    
    return "\n".join(lines)


def main():
    import argparse
    
    parser = argparse.ArgumentParser(
        description="Splice Circuit Comparison Script"
    )
    parser.add_argument(
        "--elements", 
        type=int, 
        default=5,
        help="Base number of sections/elements"
    )
    parser.add_argument(
        "--count", 
        type=int, 
        default=4,
        help="Number of geometric steps to run"
    )
    parser.add_argument(
        "--output", 
        type=str, 
        default="comparison_results.yaml",
        help="Output YAML file path"
    )
    parser.add_argument(
        "--ngspice", 
        action="store_true",
        help="Run ngspice comparison (if available)"
    )
    parser.add_argument(
        "--verbose", 
        action="store_true",
        help="Verbose output"
    )
    
    args = parser.parse_args()
    
    base_elements = args.elements
    count = args.count
    output_file = args.output
    use_ngspice = args.ngspice
    
    # Geometric progression: base, base*2, base*4, base*8, ...
    element_counts = [base_elements * (2 ** i) for i in range(count)]
    
    # Working circuit generators (all verified with Splice)
    generators = {
        "r_ladder": generate_r_ladder,
        "rc_ladder": generate_rc_ladder,
        "rlc_ladder": generate_rlc_ladder,
        "rd_ladder": generate_rd_ladder,
    }
    
    # Circuit type names user-facing
    circuit_names = {
        "r_ladder": "R-Ladder",
        "rc_ladder": "RC-Ladder",
        "rlc_ladder": "RLC-Ladder",
        "rd_ladder": "RD-Ladder",
    }
    
    results = []
    
    print(f"{'='*60}")
    print("SPLICE CIRCUIT COMPARISON")
    print(f"{'='*60}")
    print(f"Base elements: {base_elements}, Steps: {count}")
    print(f"Element counts: {element_counts}")
    print()
    
    for nelem in element_counts:
        print(f"--- Running with ~{nelem} elements ---")
        
        for circuit_key, generator in generators.items():
            try:
                # For ladders, n_sections = nelem // 2 (roughly, since each section has R + C/R + D)
                if "ladder" in circuit_key and circuit_key != "rd_ladder":
                    # RC and RLC: each section has R + C, so nelem ~ 2 * n_sections
                    n_sections = max(1, nelem // 2)
                elif "rd" in circuit_key:
                    # RD: each section has R + D, so nelem ~ 2 * n_sections
                    n_sections = max(1, nelem // 2)
                else:
                    n_sections = max(1, nelem)
                
                netlist = generator(n_sections)
                
                # Determine circuit type
                circuit_type = circuit_key
                circuit_name = circuit_names.get(circuit_key, circuit_key)
                
                # Write netlist to temp file
                test_file = f"temp_{circuit_key}_{nelem}.cir"
                
                with open(test_file, 'w') as f:
                    f.write(netlist)
                    f.write("\n")
                
                # Count actual elements
                actual_elements, num_nodes, comp_types = count_circuit_elements(test_file)
                
                # Run Splice
                splice_time, splice_status, splice_results = run_splice(test_file)
                
                entry = {
                    "circuit_type": circuit_name,
                    "circuit_kind": circuit_type,
                    "element_count": actual_elements,
                    "node_count": num_nodes,
                    "splice_time_ms": splice_time,
                    "splice_status": splice_status,
                }
                
                # Run ngspice if requested and available
                if use_ngspice:
                    ngspice_time, ngspice_status, ngspice_results = run_ngspice(test_file)
                    entry["ngspice_time_ms"] = ngspice_time
                    entry["ngspice_status"] = ngspice_status
                    
                    if splice_time and ngspice_time:
                        ratio = splice_time / ngspice_time
                        entry["speedup_ratio"] = ratio
                        if ratio > 1:
                            entry["splice_vs_ngspice"] = f"Splice {ratio:.1f}x slower"
                        else:
                            entry["splice_vs_ngspice"] = f"Splice {1/ratio:.1f}x faster"
                
                results.append(entry)
                
                if args.verbose:
                    print(f"  {circuit_name}: {actual_elements} elements, "
                          f"Splice: {splice_time} ms ({splice_status})")
                
                # Cleanup temp file
                try:
                    os.remove(test_file)
                except:
                    pass
                
            except Exception as e:
                if args.verbose:
                    print(f"  ERROR: {e}")
                results.append({
                    "circuit_type": circuit_names.get(circuit_key, circuit_key),
                    "circuit_kind": circuit_key,
                    "element_count": nelem,
                    "splice_time_ms": None,
                    "splice_status": f"ERROR: {e}",
                })
    
    # Generate YAML output
    output_data = {
        "generated_at": datetime.now().isoformat(),
        "base_element_count": base_elements,
        "step_count": count,
        "element_counts": element_counts,
        "circuits_tested": len(results),
        "results": results
    }
    
    # Write YAML
    output_path = Path(output_file)
    output_path.parent.mkdir(parents=True, exist_ok=True)
    
    with open(output_path, 'w') as f:
        yaml.dump(output_data, f, default_flow_style=False, sort_keys=False)
    
    print()
    print(f"{'='*60}")
    print(f"Results written to: {output_path}")
    print(f"{'='*60}")
    print(f"Total circuits tested: {len(results)}")
    print(f"Successful Splice runs: {sum(1 for r in results if r['splice_status'] == 'OK')}")
    
    if use_ngspice:
        successful_ngspice = sum(1 for r in results if r.get('ngspice_status') == 'OK')
        print(f"Successful ngspice runs: {successful_ngspice}")
    
    # Print summary
    print()
    print("Summary:")
    for r in results:
        status = r.get('splice_status', 'N/A')
        if status == 'OK':
            ct = r.get('circuit_type', '?')
            elem = r.get('element_count', '?')
            t = r.get('splice_time_ms', '?')
            print(f"  {ct:20s} elem={elem:3d}  Splice={t:6.1f}ms OK")
        else:
            ct = r.get('circuit_type', '?')
            print(f"  {ct:20s} elem=---  Splice={status[:25]}...")
    
    return 0


if __name__ == "__main__":
    sys.exit(main())