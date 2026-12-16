#!/usr/bin/env python3
"""Generate runtime and accuracy plots comparing Splice against ngspice.

Runtime is measured for all circuit types. Accuracy is the maximum absolute
node-voltage deviation from ngspice and is only meaningful for operating-point
analyses (R, RD, Checkerboard); diode circuits are compared at matching
temperature (both simulators default to 27 degC).

Outputs:
- reports/runtime_comparison.svg
- reports/accuracy_comparison.svg
"""

import math
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt

sys.path.insert(0, str(Path(__file__).resolve().parent))
import compare_circuits as cc  # noqa: E402

REPO_ROOT = Path(__file__).resolve().parent.parent
SPLICE = REPO_ROOT / "target" / "release" / "splice"
SIZES = [1000, 2000, 4000, 8000]

CIRCUITS = {
    "r_ladder": cc.generate_r_ladder,
    "rc_ladder": cc.generate_rc_ladder,
    "rlc_ladder": cc.generate_rlc_ladder,
    "rd_ladder": cc.generate_rd_ladder_raw,
    "checkerboard": cc.generate_checkerboard_raw,
    "chessboard": cc.generate_chessboard_raw,
}

NGSPICE_CIRCUITS = {
    "r_ladder": cc.generate_r_ladder_ngspice,
    "rc_ladder": cc.generate_rc_ladder_ngspice,
    "rlc_ladder": cc.generate_rlc_ladder_ngspice,
    "rd_ladder": cc.generate_rd_ladder_ngspice,
    "checkerboard": cc.generate_checkerboard_ngspice,
    "chessboard": cc.generate_chessboard_ngspice,
}

# OP circuits whose node voltages can be compared one-to-one
ACCURACY_CIRCUITS = ["r_ladder", "rd_ladder", "checkerboard"]

LABELS = {
    "r_ladder": "R-Ladder",
    "rc_ladder": "RC-Ladder",
    "rlc_ladder": "RLC-Ladder",
    "rd_ladder": "RD-Ladder",
    "checkerboard": "Checkerboard-RD",
    "chessboard": "Chessboard-RC",
}


def n_sections(circuit, nelem):
    """Map a target element count to generator sections."""
    if circuit == "rd_ladder":
        return max(1, nelem // 2)
    if circuit in ("checkerboard", "chessboard"):
        return max(2, math.isqrt(max(1, nelem * 2 // 5)))
    return max(1, nelem)


def element_count(netlist):
    return sum(
        1
        for line in netlist.splitlines()
        if line.strip() and not line.startswith((".", "*"))
    )


TRAN_CIRCUITS = {"rc_ladder", "rlc_ladder", "chessboard"}


def prepare_ngspice(netlist, circuit):
    """Align ngspice settings with Splice's defaults.

    Splice runs at 20 degC (ngspice defaults to 27) and always adds a
    1e9 ohm shunt from every node to ground (ngspice defaults to none).
    Transient analyses need an output request in batch mode.
    """
    lines = netlist.splitlines()
    lines.insert(1, ".options temp=20 rshunt=1e9")
    lines = [
        line.replace("is=1e-14 n=1 rs=0", "is=1e-14 n=1 rs=0 tnom=20")
        for line in lines
    ]
    if circuit in TRAN_CIRCUITS:
        lines.append(".print tran v(1)")
    return "\n".join(lines)


def run_splice(netlist, workdir):
    path = workdir / "case.cir"
    path.write_text(netlist + "\n")
    start = time.perf_counter()
    result = subprocess.run(
        [str(SPLICE), str(path), "-b", "csv"],
        capture_output=True,
        text=True,
        cwd=workdir,
    )
    elapsed = (time.perf_counter() - start) * 1000
    if result.returncode != 0:
        raise RuntimeError(result.stderr.strip()[:200])
    return elapsed, result.stdout


def run_ngspice(netlist, workdir):
    path = workdir / "case_ng.cir"
    path.write_text(netlist + "\n")
    start = time.perf_counter()
    result = subprocess.run(
        ["ngspice", "-b", str(path)],
        capture_output=True,
        text=True,
        cwd=workdir,
    )
    elapsed = (time.perf_counter() - start) * 1000
    if result.returncode != 0:
        raise RuntimeError(result.stderr.strip()[:200])
    return elapsed, result.stdout


def splice_op_voltages(csv_text):
    lines = [line for line in csv_text.strip().splitlines() if line]
    header, values = lines[0].split(","), lines[-1].split(",")
    voltages = {}
    for name, value in zip(header, values):
        match = re.match(r"V\((\d+)\)", name.strip())
        if match:
            voltages[int(match.group(1))] = float(value)
    return voltages


def ngspice_op_voltages(output):
    return {
        int(match.group(1)): float(match.group(2))
        for match in re.finditer(r"V\((\d+)\)\s+([\d.eE+-]+)", output)
    }


def main():
    if not SPLICE.exists():
        sys.exit(f"Splice binary not found: {SPLICE} (run cargo build --release)")

    runtime = {key: {"elements": [], "splice": [], "ngspice": []} for key in CIRCUITS}
    accuracy = {key: {"elements": [], "error": []} for key in ACCURACY_CIRCUITS}

    with tempfile.TemporaryDirectory() as tmp:
        workdir = Path(tmp)
        for nelem in SIZES:
            for circuit, generator in CIRCUITS.items():
                sections = n_sections(circuit, nelem)
                netlist = generator(sections)
                count = element_count(netlist)
                splice_ms, splice_output = run_splice(netlist, workdir)
                ng_netlist = prepare_ngspice(
                    NGSPICE_CIRCUITS[circuit](sections), circuit
                )
                ngspice_ms, ng_output = run_ngspice(ng_netlist, workdir)

                runtime[circuit]["elements"].append(count)
                runtime[circuit]["splice"].append(splice_ms)
                runtime[circuit]["ngspice"].append(ngspice_ms)
                print(
                    f"{LABELS[circuit]:16s} elem={count:5d}  "
                    f"Splice={splice_ms:8.1f}ms  ngspice={ngspice_ms:8.1f}ms"
                )

                if circuit in accuracy:
                    splice_v = splice_op_voltages(splice_output)
                    ngspice_v = ngspice_op_voltages(ng_output)
                    common = set(splice_v) & set(ngspice_v)
                    max_error = max(
                        abs(splice_v[node] - ngspice_v[node]) for node in common
                    )
                    accuracy[circuit]["elements"].append(count)
                    accuracy[circuit]["error"].append(max(max_error, 1e-18))
                    print(f"  -> max |dV| vs ngspice: {max_error:.3e} V")

    # Runtime plot: one panel per circuit type
    figure, axes = plt.subplots(2, 3, figsize=(15, 8))
    for axis, circuit in zip(axes.flat, CIRCUITS):
        data = runtime[circuit]
        axis.plot(data["elements"], data["splice"], "o-", label="Splice")
        axis.plot(data["elements"], data["ngspice"], "s-", label="ngspice")
        axis.set_title(LABELS[circuit])
        axis.set_xlabel("elements")
        axis.set_ylabel("runtime (ms)")
        axis.set_xscale("log")
        axis.set_yscale("log")
        axis.grid(True, which="both", alpha=0.3)
        axis.legend()
    figure.suptitle("Runtime: Splice vs ngspice (single run per point)")
    figure.tight_layout()
    output_dir = REPO_ROOT / "reports"
    output_dir.mkdir(exist_ok=True)
    runtime_path = output_dir / "runtime_comparison.svg"
    figure.savefig(runtime_path)

    # Accuracy plot: max node-voltage deviation from ngspice
    figure, axis = plt.subplots(figsize=(8, 5))
    for circuit, data in accuracy.items():
        axis.plot(data["elements"], data["error"], "o-", label=LABELS[circuit])
    axis.set_title(
        "Accuracy vs ngspice: max |V_splice - V_ngspice| (OP, matched temperature)"
    )
    axis.set_xlabel("elements")
    axis.set_ylabel("max |dV| (V)")
    axis.set_xscale("log")
    axis.set_yscale("log")
    axis.grid(True, which="both", alpha=0.3)
    axis.legend()
    figure.tight_layout()
    accuracy_path = output_dir / "accuracy_comparison.svg"
    figure.savefig(accuracy_path)

    print(f"\nWrote {runtime_path}")
    print(f"Wrote {accuracy_path}")


if __name__ == "__main__":
    main()
