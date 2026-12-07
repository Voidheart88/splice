#!/usr/bin/env python3
"""
Splice Circuit Comparison Script with ngspice support

Generates various circuit netlists matching the exact format used by
Splice's SPICE frontend, runs Splice simulations, and outputs
comparison data in YAML format. Includes .model statements for ngspice.

Circuit types supported:
- R - Ladders (series resistors)
- RC - Ladders (resistor-capacitor ladders)
- RLC - Ladders (resistor-capacitor-inductor ladders)
- RD - Ladders (resistor-diode ladders) - now with ngspice support
- Checkerboard - 2D grid alternating resistors and diodes (non-linear)
- Chessboard - 2D grid alternating resistors and capacitors (transient)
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

# Diode model parameters matching Splice's default DiodeOptions
# is = 1e-14 A (saturation current), n = 1 (ideality factor), rs = 0
# Format: .model D1 D(is=1e-14 n=1 rs=0) - space-separated per ngspice test
DIODE_MODEL_LINE = ".model D1 D(is=1e-14 n=1 rs=0)"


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


def generate_netlist_base(generator_func, n_sections):
    """Generate base netlist without .model statement (for Splice)."""
    # Direct call to generator, no model addition
    import __main__
    # We'll use the generator functions directly without add_model_statement
    # The generators now just produce the raw netlist
    pass


def generate_r_ladder(n_sections):
    """Generate R-ladder netlist with N sections (for Splice, no .model)."""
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
    """Generate RC-ladder netlist with N sections (for Splice, no .model)."""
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
    """Generate RLC-ladder netlist with N sections (for Splice, no .model)."""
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


def generate_rd_ladder_raw(n_sections):
    """Generate raw RD-ladder netlist with diodes (no .model statement).
    
    This version is for Splice - diodes without .model statement work 
    because Splice has its own diode model.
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


def generate_r_ladder_ngspice(n_sections):
    """Generate R-ladder netlist for ngspice (title line required)."""
    return "R-ladder test\n" + generate_r_ladder(n_sections)


def generate_rc_ladder_ngspice(n_sections):
    """Generate RC-ladder netlist for ngspice (title line required)."""
    return "RC-ladder test\n" + generate_rc_ladder(n_sections)


def generate_rlc_ladder_ngspice(n_sections):
    """Generate RLC-ladder netlist for ngspice (title line required)."""
    return "RLC-ladder test\n" + generate_rlc_ladder(n_sections)


def generate_rd_ladder_ngspice(n_sections):
    """Generate RD-ladder netlist WITH .model statement (for ngspice)."""
    lines = []
    # ngspice treats the first line as the circuit title, so it must not be
    # the .model statement.
    lines.append("RD-ladder test")
    lines.append(DIODE_MODEL_LINE)
    lines.append(f"V1 1 0 5")  # 5V source
    r_val = 100  # Ohm
    
    # First resistor
    lines.append(f"R1 1 2 {r_val}")
    
    # First diode to ground (referencing model D1)
    lines.append(f"D1 2 0 D1")
    
    # Middle sections: resistor then diode to ground
    for i in range(2, n_sections + 1):
        lines.append(f"R{i} {i} {i + 1} {r_val}")
        lines.append(f"D{i} {i + 1} 0 D1")
    
    # Last resistor
    lines.append(f"R{n_sections + 1} {n_sections + 1} 0 {r_val}")
    
    # Last diode
    lines.append(f"D{n_sections + 1} {n_sections + 1} 0 D1")
    
    # Operating point
    lines.append(f".op")
    
    return "\n".join(lines)


# Grid circuits (Chessboard / Checkerboard)
#
# An n x n lattice of nodes is built (row-major numbering starting at 1, ground
# is node 0). Every horizontal and vertical edge is a series resistor; nodes of
# odd parity additionally get a shunt element to ground, alternating like the
# squares of a checkerboard. This is the 2D extension of the ladder circuits.
R_VAL = 100   # Ohm
C_VAL = 1e-6  # Farad


def grid_edges(n_sections):
    """Return (node_a, node_b) for every edge of an n x n node grid."""
    n = n_sections

    def node(row, col):
        return row * n + col + 1

    edges = []
    for row in range(n):
        for col in range(n):
            if col + 1 < n:
                edges.append((node(row, col), node(row, col + 1)))
            if row + 1 < n:
                edges.append((node(row, col), node(row + 1, col)))
    return edges


def grid_shunt_nodes(n_sections):
    """Return the odd-parity nodes that get the alternating shunt element."""
    n = n_sections
    return [
        row * n + col + 1
        for row in range(n)
        for col in range(n)
        if (row + col) % 2 == 1
    ]


def _grid_netlist(n_sections, alt_element, alt_value, model_name=None):
    """Build the shared body of a checkerboard-style grid netlist."""
    lines = [f"V1 1 0 5"]  # 5V source at the corner node
    r_idx = 0
    alt_idx = 0
    # Series resistor mesh
    for node_a, node_b in grid_edges(n_sections):
        r_idx += 1
        lines.append(f"R{r_idx} {node_a} {node_b} {R_VAL}")
    # Alternating shunt elements to ground
    for node in grid_shunt_nodes(n_sections):
        alt_idx += 1
        suffix = f" {model_name}" if model_name else ""
        lines.append(f"{alt_element}{alt_idx} {node} 0 {alt_value}{suffix}")
    return lines


def generate_checkerboard_raw(n_sections):
    """Generate checkerboard R/D grid (resistors and diodes, no .model)."""
    lines = _grid_netlist(n_sections, "D", "")
    lines.append(".op")
    return "\n".join(lines)


def generate_checkerboard_ngspice(n_sections):
    """Generate checkerboard R/D grid WITH .model statement (for ngspice)."""
    lines = ["Checkerboard RD grid"]
    lines.append(DIODE_MODEL_LINE)
    lines.extend(_grid_netlist(n_sections, "D", "", model_name="D1"))
    lines.append(".op")
    return "\n".join(lines)


def generate_chessboard_raw(n_sections):
    """Generate chessboard R/C grid (resistors and capacitors)."""
    lines = _grid_netlist(n_sections, "C", C_VAL)
    lines.append(".op")
    lines.append(".tran 1m 10m")
    return "\n".join(lines)


def generate_chessboard_ngspice(n_sections):
    """Generate chessboard R/C grid for ngspice (title line required)."""
    # ngspice treats the first line as the circuit title.
    return "Chessboard RC grid\n" + generate_chessboard_raw(n_sections)


def main():
    import argparse
    
    parser = argparse.ArgumentParser(
        description="Splice Circuit Comparison Script with ngspice support"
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
        default=5,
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
        help="Run ngspice comparison"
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
    
    # Circuit generators
    # - raw versions for Splice (no .model statement)
    # - ngspice versions (with .model statement)
    generators_raw = {
        "r_ladder": generate_r_ladder,
        "rc_ladder": generate_rc_ladder,
        "rlc_ladder": generate_rlc_ladder,
        "rd_ladder": generate_rd_ladder_raw,
        "checkerboard": generate_checkerboard_raw,
        "chessboard": generate_chessboard_raw,
    }
    
    generators_ngspice = {
        "r_ladder": generate_r_ladder_ngspice,
        "rc_ladder": generate_rc_ladder_ngspice,
        "rlc_ladder": generate_rlc_ladder_ngspice,
        "rd_ladder": generate_rd_ladder_ngspice,
        "checkerboard": generate_checkerboard_ngspice,
        "chessboard": generate_chessboard_ngspice,
    }
    
    # Circuit type names user-facing
    circuit_names = {
        "r_ladder": "R-Ladder",
        "rc_ladder": "RC-Ladder",
        "rlc_ladder": "RLC-Ladder",
        "rd_ladder": "RD-Ladder",
        "checkerboard": "Checkerboard-RD",
        "chessboard": "Chessboard-RC",
    }
    
    results = []
    
    print(f"{'='*60}")
    print("SPLICE CIRCUIT COMPARISON WITH NGSPICE")
    print(f"{'='*60}")
    print(f"Base elements: {base_elements}, Steps: {count}")
    print(f"Element counts: {element_counts}")
    print()
    
    for nelem in element_counts:
        print(f"--- Running with ~{nelem} elements ---")
        
        for circuit_key in generators_raw.keys():
            try:
                # Determine n_sections
                if circuit_key == "rd_ladder":
                    n_sections = max(1, nelem // 2)
                elif circuit_key in ("checkerboard", "chessboard"):
                    # Grid has ~2*n^2 series resistors plus ~n^2/2 shunts,
                    # so n ~= sqrt(nelem * 2 / 5)
                    n_sections = max(2, math.isqrt(max(1, nelem * 2 // 5)))
                else:
                    n_sections = max(1, nelem)
                
                # Generate base netlist (for Splice) 
                raw_netlist = generators_raw[circuit_key](n_sections)
                
                # Write base netlist to temp file for Splice
                test_file_splice = f"temp_{circuit_key}_{nelem}_splice.cir"
                
                with open(test_file_splice, 'w') as f:
                    f.write(raw_netlist)
                    f.write("\n")
                
                # Run Splice on base netlist
                splice_time, splice_status, splice_results = run_splice(test_file_splice)
                
                # Prepare entry
                entry = {
                    "circuit_type": circuit_names.get(circuit_key, circuit_key),
                    "circuit_kind": circuit_key,
                    "element_count": nelem,  # Will be updated after counting
                    "splice_time_ms": splice_time,
                    "splice_status": splice_status,
                }
                
                # If ngspice requested, generate ngspice version with .model
                if use_ngspice:
                    ngspice_netlist = generators_ngspice[circuit_key](n_sections)
                    
                    # Write ngspice netlist to temp file
                    test_file_ngspice = f"temp_{circuit_key}_{nelem}_ngspice.cir"
                    
                    with open(test_file_ngspice, 'w') as f:
                        f.write(ngspice_netlist)
                        f.write("\n")
                    
                    # Run ngspice
                    ngspice_time, ngspice_status, ngspice_results = run_ngspice(test_file_ngspice)
                    
                    entry["ngspice_time_ms"] = ngspice_time
                    entry["ngspice_status"] = ngspice_status
                    
                    if splice_time and ngspice_time:
                        ratio = splice_time / ngspice_time
                        entry["speedup_ratio"] = ratio
                        if ratio > 1:
                            entry["splice_vs_ngspice"] = f"Splice {ratio:.1f}x slower"
                        else:
                            entry["splice_vs_ngspice"] = f"Splice {1/ratio:.1f}x faster"
                    
                    # Cleanup ngspice temp file
                    try:
                        os.remove(test_file_ngspice)
                    except:
                        pass
                
                # Count actual elements from Splice netlist
                actual_elements, num_nodes, comp_types = count_circuit_elements(test_file_splice)
                entry["element_count"] = actual_elements
                entry["node_count"] = num_nodes
                
                # Cleanup splice temp file
                try:
                    os.remove(test_file_splice)
                except:
                    pass
                
                results.append(entry)
                
                if args.verbose:
                    print(f"  {circuit_names.get(circuit_key, circuit_key)}: {actual_elements} elements, "
                          f"Splice: {splice_time} ms ({splice_status})", end="")
                    if use_ngspice and 'ngspice_time_ms' in entry and entry.get('ngspice_status') == 'OK':
                        print(f"  ngspice: {entry['ngspice_time_ms']} ms", end="")
                    print()
                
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
            ng = r.get('ngspice_time_ms', 'N/A')
            ng_str = f"{ng:6.1f}" if isinstance(ng, (int, float)) else ng
            print(f"  {ct:20s} elem={elem:3d}  Splice={t:6.1f}ms  ngspice={ng_str}ms OK")
        else:
            ct = r.get('circuit_type', '?')
            print(f"  {ct:20s} elem=---  Splice={status[:25]}...")
    
    return 0


if __name__ == "__main__":
    sys.exit(main())