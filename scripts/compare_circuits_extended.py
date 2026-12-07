#!/usr/bin/env python3
"""
Splice Circuit Comparison Script - Extended with BJT circuit type

Adds BJT-based (non-linear) circuits to the comparison suite.
The RD-Ladder already uses diodes (non-linear).
Now adding BJT-based circuits for broader non-linear coverage.

Circuit types supported:
- R - Ladders (series resistors) [linear]
- RC - Ladders (resistor-capacitor ladders) [linear]
- RLC - Ladders (resistor-capacitor-inductor ladders) [linear]
- RD - Ladders (resistor-diode ladders) [non-linear - diodes]
- RB - Ladders (resistor-bjt ladders) [non-linear - BJTs]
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
            result = subprocess.run(cmd, stdout=null, stderr=subprocess.PIPE, text=True, timeout=timeout)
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
            subprocess.run([path, "-v"], capture_output=True, timeout=5)
            ngspice_cmd = path
            break
        except (subprocess.TimeoutExpired, FileNotFoundError):
            continue
    if not ngspice_cmd:
        return None, "ngspice not found", None
    cmd = [ngspice_cmd, "-b", "-r", "ngspice_raw_output.raw", circuit_path]
    start = time.perf_counter()
    try:
        result = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, startupinfo=startupinfo)
        elapsed = (time.perf_counter() - start) * 1000
        if result.returncode != 0:
            return None, f"ngspice failed: {result.stderr[:200]}", None
        return elapsed, "OK", None
    except subprocess.TimeoutExpired:
        return None, f"Timeout after {timeout}s", None
    except Exception as e:
        return None, str(e), None

def count_circuit_elements(circuit_path):
    """Count components in circuit."""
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
            if el_type in ('.OP', '.END'):
                continue
            elements += 1
            nodes.add(parts[1])
            nodes.add(parts[2])
            component_types[el_type] = component_types.get(el_type, 0) + 1
    return elements, len(nodes), component_types

def generate_r_ladder(n_sections):
    """Generate R-ladder netlist with N sections."""
    lines = [f"V1 1 0 5", "R1 1 2 100"]
    for i in range(2, n_sections + 1):
        lines.append(f"R{i} {i} {i + 1} 100")
    lines.append(f"R{n_sections + 1} {n_sections + 1} 0 100")
    lines.append(".op")
    return "\n".join(lines)

def generate_rc_ladder(n_sections):
    """Generate RC-ladder netlist with N sections."""
    lines = ["V1 1 0 5", "R1 1 2 100", "C1 2 0 1e-6"]
    for i in range(2, n_sections + 1):
        lines.append(f"R{i} {i} {i + 1} 100")
        lines.append(f"C{i} {i + 1} 0 1e-6")
    lines.append(".op")
    lines.append(".tran 1m 10m")
    return "\n".join(lines)

def generate_rlc_ladder(n_sections):
    """Generate RLC-ladder netlist with N sections."""
    lines = ["V1 1 0 5", "R1 1 2 100", "L1 2 0 1e-6", "C1 2 0 1e-6"]
    for i in range(2, n_sections + 1):
        lines.append(f"R{i} {i} {i + 1} 100")
        lines.append(f"L{i} {i + 1} 0 1e-6")
        lines.append(f"C{i} {i + 1} 0 1e-6")
    lines.append(".op")
    lines.append(".tran 1m 10m")
    return "\n".join(lines)

def generate_rd_ladder_raw(n_sections):
    """Generate RD-ladder netlist with diodes (no .model)."""
    lines = ["V1 1 0 5", "R1 1 2 100", "D1 2 0"]
    for i in range(2, n_sections + 1):
        lines.append(f"R{i} {i} {i + 1} 100")
        lines.append(f"D{i} {i + 1} 0")
    lines.append(f"R{n_sections + 1} {n_sections + 1} 0 100")
    lines.append(f"D{n_sections + 1} {n_sections + 1} 0")
    lines.append(".op")
    return "\n".join(lines)

def generate_rd_ladder_ngspice(n_sections):
    """Generate RD-ladder netlist with .model for ngspice."""
    lines = [".model D1 D(is=1e-14 n=1 rs=0)", "V1 1 0 5", "R1 1 2 100", "D1 2 0"]
    for i in range(2, n_sections + 1):
        lines.append(f"R{i} {i} {i + 1} 100")
        lines.append(f"D{i} {i + 1} 0")
    lines.append(f"R{n_sections + 1} {n_sections + 1} 0 100")
    lines.append(f"D{n_sections + 1} {n_sections + 1} 0")
    lines.append(".op")
    return "\n".join(lines)

def generate_rb_ladder(n_sections):
    """Generate RB-ladder netlist with BJT (resistor-bjt)."""
    lines = ["V1 1 0 5", "R1 1 2 100"]
    lines.append(f"Q1 2 0 3 NPN_IS=1e-14 N=1")
    lines.append(f"R2 3 0 100")
    for i in range(2, n_sections + 1):
        lines.append(f"R{i} {i} {i + 1} 100")
        lines.append(f"Q{i} {i + 1} 0 {i + 2} NPN_IS=1e-14 N=1")
        lines.append(f"R{i + 1} {i + 2} 0 100")
    lines.append(".op")
    return "\n".join(lines)

def generate_rb_ladder_ngspice(n_sections):
    """Generate RB-ladder netlist with .model for ngspice BJT."""
    lines = [".model Q1 NPN(IS=1e-14 N=1)", "V1 1 0 5", "R1 1 2 100", "Q1 2 0 3 NPN_IS=1e-14 N=1", "R2 3 0 100"]
    for i in range(2, n_sections + 1):
        lines.append(f"R{i} {i} {i + 1} 100")
        lines.append(f"Q{i} {i + 1} 0 {i + 2} NPN(IS=1e-14 N=1)")
        lines.append(f"R{i + 1} {i + 2} 0 100")
    lines.append(".op")
    return "\n".join(lines)

def main():
    import argparse
    parser = argparse.ArgumentParser(description="Splice Circuit Comparison Script - Extended")
    parser.add_argument("--elements", type=int, default=5)
    parser.add_argument("--count", type=int, default=4)
    parser.add_argument("--output", type=str, default="comparison_results.yaml")
    parser.add_argument("--ngspice", action="store_true")
    parser.add_argument("--verbose", action="store_true")
    args = parser.parse_args()
    
    base_elements = args.elements
    count = args.count
    output_file = args.output
    use_ngspice = args.ngspice
    
    element_counts = [base_elements * (2 ** i) for i in range(count)]
    
    generators = {
        "r_ladder": (generate_r_ladder, generate_r_ladder),
        "rc_ladder": (generate_rc_ladder, generate_rc_ladder),
        "rlc_ladder": (generate_rlc_ladder, generate_rlc_ladder),
        "rd_ladder": (generate_rd_ladder_raw, generate_rd_ladder_ngspice),
        "rb_ladder": (generate_rb_ladder, generate_rb_ladder_ngspice),
    }
    
    circuit_names = {
        "r_ladder": "R-Ladder",
        "rc_ladder": "RC-Ladder",
        "rlc_ladder": "RLC-Ladder",
        "rd_ladder": "RD-Ladder",
        "rb_ladder": "RB-Ladder",
    }
    
    results = []
    
    print(f"{'='*60}")
    print("SPLICE CIRCUIT COMPARISON - EXTENDED WITH BJT")
    print(f"{'='*60}")
    print(f"Base elements: {base_elements}, Steps: {count}")
    print(f"Element counts: {element_counts}")
    print()
    
    for nelem in element_counts:
        print(f"--- Running with ~{nelem} elements ---")
        
        for circuit_key, (gen_raw, gen_ngspice) in generators.items():
            try:
                if circuit_key == "rb_ladder":
                    n_sections = max(1, nelem // 2)
                else:
                    n_sections = max(1, nelem // 2)
                
                raw_netlist = gen_raw(n_sections)
                test_file_splice = f"temp_{circuit_key}_{nelem}_splice.cir"
                with open(test_file_splice, 'w') as f:
                    f.write(raw_netlist)
                    f.write("\n")
                
                splice_time, splice_status, _ = run_splice(test_file_splice)
                entry = {
                    "circuit_type": circuit_names[circuit_key],
                    "circuit_kind": circuit_key,
                    "element_count": nelem,
                    "splice_time_ms": splice_time,
                    "splice_status": splice_status,
                }
                
                if use_ngspice:
                    ngspice_netlist = gen_ngspice(n_sections)
                    test_file_ngspice = f"temp_{circuit_key}_{nelem}_ngspice.cir"
                    with open(test_file_ngspice, 'w') as f:
                        f.write(ngspice_netlist)
                        f.write("\n")
                    
                    ngspice_time, ngspice_status, _ = run_ngspice(test_file_ngspice)
                    entry["ngspice_time_ms"] = ngspice_time
                    entry["ngspice_status"] = ngspice_status
                    
                    if splice_time and ngspice_time:
                        ratio = splice_time / ngspice_time
                        entry["speedup_ratio"] = ratio
                    
                    try:
                        os.remove(test_file_ngspice)
                    except:
                        pass
                
                actual_elements, num_nodes, comp_types = count_circuit_elements(test_file_splice)
                entry["element_count"] = actual_elements
                entry["node_count"] = num_nodes
                try:
                    os.remove(test_file_splice)
                except:
                    pass
                
                results.append(entry)
                
                if args.verbose:
                    ng_info = ""
                    if use_ngspice and 'ngspice_time_ms' in entry and entry.get('ngspice_status') == 'OK':
                        ng_info = f" ngspice={entry['ngspice_time_ms']:6.1f}ms"
                    print(f"  {circuit_names[circuit_key]:20s} elem={actual_elements:3d}  Splice={entry['splice_time_ms']:6.1f}ms{ng_info}")
            
            except Exception as e:
                if args.verbose:
                    print(f"  {circuit_names.get(circuit_key, circuit_key)}: ERROR - {e}")
                results.append({
                    "circuit_type": circuit_names.get(circuit_key, circuit_key),
                    "circuit_kind": circuit_key,
                    "element_count": nelem,
                    "splice_time_ms": None,
                    "splice_status": f"ERROR: {e}",
                })
    
    output_data = {
        "generated_at": datetime.now().isoformat(),
        "base_element_count": base_elements,
        "step_count": count,
        "element_counts": element_counts,
        "circuits_tested": len(results),
        "results": results
    }
    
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
    return 0

if __name__ == "__main__":
    import sys
    sys.exit(main())
