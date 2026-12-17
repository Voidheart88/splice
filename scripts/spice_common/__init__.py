"""Shared helpers for the SPICE/ngspice comparison scripts.

Binary discovery, timed subprocess runs and output parsing live here once
instead of in every comparison script:

    from spice_common import find_ngspice, find_splice_binary, run_timed
    from spice_common import ngspice_node_voltage, splice_node_voltage

Stdlib only. Paths are resolved relative to the repository root, so the
scripts can be started from anywhere.
"""

import os
import shutil
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BIN_SUFFIX = ".exe" if os.name == "nt" else ""


def find_splice_binary():
    """Splice binary: $SPLICE_BIN, else release, else debug; None if absent."""
    override = os.environ.get("SPLICE_BIN")
    if override:
        return Path(override)
    for profile in ("release", "debug"):
        candidate = ROOT / "target" / profile / f"splice{BIN_SUFFIX}"
        if candidate.is_file():
            return candidate
    return None


def find_ngspice():
    """ngspice binary: $NGSPICE_BIN/$NGSPICE, PATH, Windows default; else None."""
    for variable in ("NGSPICE_BIN", "NGSPICE"):
        value = os.environ.get(variable)
        if value:
            return value
    for name in ("ngspice_con", "ngspice"):
        found = shutil.which(name)
        if found:
            return found
    if os.name == "nt":
        for candidate in (
            r"C:\Program Files\ngspice\bin\ngspice_con.exe",
            r"C:\Program Files\ngspice\bin\ngspice.exe",
            r"C:\Program Files (x86)\ngspice\bin\ngspice_con.exe",
        ):
            if Path(candidate).is_file():
                return candidate
    return None


def no_window_startupinfo():
    """STARTUPINFO suppressing the console window on Windows (None elsewhere)."""
    if os.name != "nt":
        return None
    info = subprocess.STARTUPINFO()
    info.dwFlags |= subprocess.STARTF_USESHOWWINDOW
    return info


def run_timed(cmd, timeout=300):
    """Run `cmd` (stdin closed) and measure wall time.

    Returns (seconds, CompletedProcess) with captured text output.
    """
    start = time.perf_counter()
    result = subprocess.run(
        cmd,
        stdin=subprocess.DEVNULL,
        capture_output=True,
        text=True,
        timeout=timeout,
        startupinfo=no_window_startupinfo(),
    )
    return time.perf_counter() - start, result


def parse_splice_csv(stdout):
    """Parse Splice's CSV output: returns (header, numeric rows)."""
    lines = [line for line in stdout.splitlines() if line.strip()]
    if not lines:
        return [], []
    header = lines[0].split(",")
    rows = []
    for line in lines[1:]:
        try:
            rows.append([float(value) for value in line.split(",")])
        except ValueError:
            continue
    return header, rows


def splice_node_voltage(stdout, node):
    """Voltage of `node` in a Splice CSV OP output; None when absent."""
    header, rows = parse_splice_csv(stdout)
    if not rows:
        return None
    wanted = f"V({node})"
    for name, value in zip(header, rows[-1]):
        if name == wanted:
            return value
    return None


def ngspice_node_voltage(stdout, node):
    """Voltage of `node` in the ngspice OP table; None when absent."""
    for line in stdout.splitlines():
        parts = line.split()
        if len(parts) == 2 and parts[0] == node:
            try:
                return float(parts[1])
            except ValueError:
                return None
    return None
