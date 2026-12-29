#!/usr/bin/env python3
"""Correctness comparison suite: Splice vs ngspice (golden reference).

Runs a set of circuits through both simulators, compares node voltages, and
reports pass/fail. Intended for catching numerical/regression errors.

Usage:
    python scripts/ngspice_correctness.py
    python scripts/ngspice_correctness.py --verbose
    python scripts/ngspice_correctness.py --case r_divider
    python scripts/ngspice_correctness.py --list
"""

from __future__ import annotations

import argparse
import math
import os
import re
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
def find_splice() -> Path:
    env = os.environ.get("SPLICE", "")
    candidates = []
    if env:
        p = Path(env)
        candidates.append(p if p.is_absolute() else (Path.cwd() / p))
        candidates.append((REPO_ROOT / p) if not p.is_absolute() else p)
    candidates.extend([
        REPO_ROOT / "target" / "release" / ("splice.exe" if os.name == "nt" else "splice"),
        REPO_ROOT / "target" / "debug" / ("splice.exe" if os.name == "nt" else "splice"),
    ])
    for p in candidates:
        if p.exists() and os.access(p, os.X_OK):
            return p.resolve()
    return candidates[-2]

SPLICE = find_splice()

# Windows: suppress console window for ngspice GUI builds.
STARTUPINFO = None
if os.name == "nt":
    STARTUPINFO = subprocess.STARTUPINFO()
    STARTUPINFO.dwFlags |= subprocess.STARTF_USESHOWWINDOW


@dataclass
class Case:
    name: str
    kind: str  # op | tran
    netlist: str
    ngspice_netlist: str | None = None
    rtol: float = 1e-3
    atol: float = 1e-6
    tran_nodes: tuple[str, ...] = ("2",)  # nodes compared for transient
    xfail: str | None = None  # known mismatch reason


def spice_title(netlist: str, title: str) -> str:
    lines = netlist.strip().splitlines()
    # ngspice treats first line as title; avoid directives/models there.
    if lines and lines[0].startswith("."):
        lines.insert(0, title)
    elif not lines:
        lines = [title]
    else:
        lines[0] = title
    return "\n".join(lines) + "\n"


def aligned_options(text: str) -> str:
    """`.options` line shared by both simulators' decks.

    RSHUNT is ngspice's every-node shunt and splice implements the same
    semantics (2026-12-29), so both sides must see the same options line -
    injecting it into only one deck biases high-impedance nodes and was
    exactly the MOS corpus AC deviation. Decks that state their own
    `.options` keep them (no partial overrides).
    """
    if ".options" in text.lower():
        return text
    lines = text.splitlines()
    lines.insert(1, ".options temp=27 rshunt=1e9")
    return "\n".join(lines) + "\n"


def ngspice_prepare(netlist: str, case: Case) -> str:
    text = spice_title(netlist, f"{case.name}")
    text = aligned_options(text)
    text = text.replace("is=1e-14 n=1 rs=0", "is=1e-14 n=1 rs=0 tnom=27")
    if case.kind == "tran":
        prints = " ".join(f"v({n})" for n in case.tran_nodes)
        # wrdata gives a stable parseable format in batch mode.
        text += f".control\nset filetype=ascii\nset numdgt=12\nrun\nwrdata ng_out.txt {prints}\nquit\n.endc\n"
    else:
        # force high-precision print for OP parsing
        text += ".control\nset numdgt=12\nop\nprint all\nquit\n.endc\n"
    return text


def run_splice(netlist: str, workdir: Path, timeout: float = 60.0) -> tuple[str, str]:
    path = workdir / "case.cir"
    path.write_text(aligned_options(netlist))
    cmd = [str(SPLICE), str(path), "-b", "csv"]
    result = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, cwd=workdir)
    if result.returncode != 0:
        msg = result.stderr.strip() or result.stdout.strip() or f"exit {result.returncode}"
        raise RuntimeError(msg)
    return result.stdout, result.stderr


def find_ngspice() -> str:
    candidates = [
        os.environ.get("NGSPICE", ""),
        "ngspice",
        "/usr/bin/ngspice",
        "/usr/local/bin/ngspice",
        r"C:\Program Files\ngspice\bin\ngspice_con.exe",
        r"C:\Program Files\ngspice\bin\ngspice.exe",
    ]
    for cmd in candidates:
        if not cmd:
            continue
        try:
            proc = subprocess.run([cmd, "-v"], capture_output=True, text=True, timeout=5, startupinfo=STARTUPINFO)
            if proc.returncode == 0:
                return cmd
        except Exception:
            continue
    raise RuntimeError("ngspice not found (set NGSPICE env var or install ngspice)")


def run_ngspice(netlist: str, workdir: Path, ngspice_cmd: str, timeout: float = 60.0) -> str:
    path = workdir / "case_ng.cir"
    path.write_text(netlist)
    cmd = [ngspice_cmd, "-b", str(path.name)]
    result = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout, startupinfo=STARTUPINFO, cwd=workdir)
    if result.returncode != 0:
        msg = (result.stderr or result.stdout).strip() or f"exit {result.returncode}"
        raise RuntimeError(msg)
    out = result.stdout + "\n" + result.stderr
    wrdata = workdir / "ng_out.txt"
    if wrdata.exists():
        out += "\n" + wrdata.read_text()
    return out


def parse_splice_csv(csv_text: str) -> list[dict[str, float]]:
    lines = [line.strip() for line in csv_text.strip().splitlines() if line.strip()]
    if len(lines) < 2:
        raise RuntimeError(f"unexpected Splice CSV output: {csv_text[:200]!r}")
    header = [h.strip() for h in lines[0].split(",")]
    rows = []
    for line in lines[1:]:
        values = [float(v) for v in line.split(",")]
        rows.append(dict(zip(header, values)))
    return rows


def parse_spice_op_voltages(text: str) -> dict[str, float]:
    # matches: V(2)   2.500000e+00
    out = {}
    for m in re.finditer(r"(?i)\bv\(([^)]+)\)\s*=?\s*([+-]?\d+(?:\.\d+)?(?:e[+-]?\d+)?)", text):
        name = m.group(1).strip()
        out[name] = float(m.group(2))
    if not out:
        raise RuntimeError("could not parse ngspice OP voltages")
    return out


def parse_spice_tran_print(text: str) -> list[dict[str, float]]:
    # Supports ngspice `print tran ...` table and `wrdata` two-column output.
    rows = []
    header = None
    for line in text.splitlines():
        line = line.strip()
        if not line:
            continue
        if line.lower().startswith("index"):
            header = line.split()
            continue
        if header and re.match(r"^\d+\s+", line):
            parts = line.split()
            if len(parts) != len(header):
                continue
            row = {}
            for name, value in zip(header, parts):
                lname = name.lower()
                if lname == "index":
                    continue
                row[lname] = float(value)
            rows.append(row)
    if rows:
        return rows

    # wrdata format: <time> <value> [<time2> <value2> ...]
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith('*'):
            continue
        parts = line.split()
        if len(parts) >= 2 and all(re.match(r'^[+-]?\d+(\.\d+)?([eE][+-]?\d+)?$', p) for p in parts[:2]):
            # If multiple pairs exist, take first pair as time/value.
            row = {"time": float(parts[0]), "v(2)": float(parts[1])}
            # also include any extra pairs as time2/v?
            if len(parts) >= 4 and len(parts) % 2 == 0:
                # common: time v(node) time v(node2) ... not expected here; ignore extras
                pass
            rows.append(row)
    if not rows:
        raise RuntimeError("could not parse ngspice transient print output")
    return rows


def normalize_node(name: str) -> str | None:
    m = re.match(r"(?i)^v\(([^)]+)\)$", name.strip())
    if not m:
        return None
    return m.group(1).strip()


def splice_op_voltages(rows: list[dict[str, float]]) -> dict[str, float]:
    last = rows[-1]
    out = {}
    for k, v in last.items():
        node = normalize_node(k)
        if node is not None:
            out[node] = v
    if not out:
        raise RuntimeError("Splice output has no node voltages")
    return out


def compare_voltages(golden: dict[str, float], actual: dict[str, float], rtol: float, atol: float) -> list[str]:
    errors = []
    common = sorted(set(golden) & set(actual), key=lambda x: (len(x), x))
    if not common:
        return ["no common voltage nodes to compare"]
    for node in common:
        g = golden[node]
        a = actual[node]
        tol = atol + rtol * max(abs(g), abs(a), 1e-30)
        diff = abs(a - g)
        if diff > tol:
            errors.append(f"V({node}): splice={a:.9g} ngspice={g:.9g} abs_err={diff:.3g} tol={tol:.3g}")
    return errors


def interp(x0: float, y0: float, x1: float, y1: float, x: float) -> float:
    if x1 == x0:
        return y0
    t = (x - x0) / (x1 - x0)
    return y0 + t * (y1 - y0)


def sample_series(rows: list[dict[str, float]], x_name: str, y_name: str) -> list[tuple[float, float]]:
    series = [(row[x_name], row[y_name]) for row in rows if x_name in row and y_name in row]
    series.sort(key=lambda p: p[0])
    return series


def interp_series(series: list[tuple[float, float]], x: float) -> float:
    if not series:
        raise RuntimeError("empty series")
    if x <= series[0][0]:
        return series[0][1]
    if x >= series[-1][0]:
        return series[-1][1]
    for (x0, y0), (x1, y1) in zip(series, series[1:]):
        if x0 <= x <= x1:
            return interp(x0, y0, x1, y1, x)
    return series[-1][1]


def compare_tran(case: Case, splice_rows: list[dict[str, float]], ng_rows: list[dict[str, float]]) -> list[str]:
    errors = []
    # ngspice uses "time" column name; splice uses "time".
    ng_time_key = "time" if ng_rows and "time" in ng_rows[0] else next(iter(ng_rows[0].keys()))
    if not splice_rows or "time" not in splice_rows[0]:
        return ["Splice transient output missing time column"]

    for node in case.tran_nodes:
        splice_key = f"V({node})"
        ng_key = f"v({node})"
        if splice_key not in splice_rows[-1]:
            # try case-insensitive
            matches = [k for k in splice_rows[-1] if k.lower() == splice_key.lower()]
            if not matches:
                errors.append(f"missing Splice node {splice_key}")
                continue
            splice_key = matches[0]
        if ng_key not in ng_rows[0]:
            matches = [k for k in ng_rows[0] if k.lower() == ng_key.lower()]
            if not matches:
                errors.append(f"missing ngspice node {ng_key}")
                continue
            ng_key = matches[0]

        splice_series = sample_series(splice_rows, "time", splice_key)
        ng_series = sample_series(ng_rows, ng_time_key, ng_key)
        # Compare at ngspice sample times (golden grid), skipping t=0 if absent in splice.
        for t, g in ng_series:
            a = interp_series(splice_series, t)
            tol = case.atol + case.rtol * max(abs(g), abs(a), 1e-30)
            diff = abs(a - g)
            if diff > tol:
                errors.append(
                    f"V({node})@t={t:.6g}: splice={a:.9g} ngspice={g:.9g} abs_err={diff:.3g} tol={tol:.3g}"
                )
                break
    return errors

def make_cases() -> list[Case]:
    cases: list[Case] = []

    # With rshunt=1e9 on both sides this matches to ~1e-6 V (solver/print precision).
    cases.append(Case(
        name="r_divider",
        kind="op",
        rtol=1e-5,
        atol=1e-6,
        netlist="""* resistor divider
V1 1 0 5
R1 1 2 1000
R2 2 0 1000
.op
""",
    ))

    cases.append(Case(
        name="r_ladder_5",
        kind="op",
        rtol=1e-6,
        atol=1e-9,
        netlist="""* r ladder
V1 1 0 5
R1 1 2 100
R2 2 3 100
R3 3 4 100
R4 4 5 100
R5 5 6 100
R6 6 0 100
.op
""",
    ))

    # RC transient with plain DC source: OP is steady state (capacitor charged),
    # so V(2) should remain ~5V. (A step-from-zero case would require UIC semantics.)
    cases.append(Case(
        name="rc_dc_tran_steady",
        kind="tran",
        rtol=2e-3,
        atol=2e-3,
        tran_nodes=("2",),
        netlist="""* rc dc steady
V1 1 0 5
R1 1 2 1000
C1 2 0 1e-6
.tran 1u 1m
""",
        ngspice_netlist="""* rc dc steady
V1 1 0 5
R1 1 2 1000
C1 2 0 1e-6
.tran 1u 1m 0 1u
""",
    ))

    # Diode clamp / nonlinear DC.
    cases.append(Case(
        name="diode_series_dc",
        kind="op",
        rtol=2e-3,
        atol=1e-6,
        xfail="Convergence failure on current build for plain diode netlist (needs investigation)",
        netlist="""* diode dc
V1 1 0 5
R1 1 2 1000
D1 2 0
.op
""",
        ngspice_netlist="""* diode dc
.model DMOD D(is=1e-14 n=1 rs=0 tnom=27)
V1 1 0 5
R1 1 2 1000
D1 2 0 DMOD
.op
""",
    ))

    # RC operating point (capacitor open circuit at DC).
    cases.append(Case(
        name="rc_op_open",
        kind="op",
        rtol=1e-6,
        atol=1e-9,
        netlist="""* rc op
V1 1 0 5
R1 1 2 1000
C1 2 0 1e-6
.op
""",
    ))

    # ==========================================================================
    # JFET Tests (Phase 1)
    # ==========================================================================

    # NJF DC transfer characteristic (Vgs=0, in saturation)
    cases.append(Case(
        name="jfet_njf_id_vgs",
        kind="op",
        rtol=5e-3,
        atol=1e-6,
        netlist="""* NJF transfer characteristic
Vd 2 0 5
Vg 1 0 0
R1 2 0 1e9
J1 2 1 0 NJF1
.model NJF1 NJF (BETA=1e-4 VTO=2.0 LAMBDA=0.01)
.op
""",
        ngspice_netlist="""* NJF transfer characteristic
Vd 2 0 5
Vg 1 0 0
R1 2 0 1e9
J1 2 1 0 NJF1
.model NJF1 NJF (BETA=1e-4 VTO=2.0 LAMBDA=0.01)
.options temp=27
.op
""",
    ))

    # PJF polarity verification (use positive supply, PJF conducts with Vgs < Vto)
    cases.append(Case(
        name="jfet_pjf_polarity",
        kind="op",
        rtol=5e-3,
        atol=1e-6,
        netlist="""* PJF polarity check
Vd 2 0 5
Vg 1 0 3
R1 2 0 1e9
J1 2 1 0 PJF1
.model PJF1 PJF (BETA=1e-4 VTO=2.0)
.op
""",
        ngspice_netlist="""* PJF polarity check
Vd 2 0 5
Vg 1 0 3
R1 2 0 1e9
J1 2 1 0 PJF1
.model PJF1 PJF (BETA=1e-4 VTO=2.0)
.options temp=27
.op
""",
    ))

    # NJF triode region (low Vds, Vgs=0)
    cases.append(Case(
        name="jfet_njf_triode",
        kind="op",
        rtol=3e-3,
        atol=1e-6,
        netlist="""* NJF triode region (low Vds)
Vd 2 0 0.5
Vg 1 0 0
R1 2 0 1e9
J1 2 1 0 NJF1
.model NJF1 NJF (BETA=1e-4 VTO=2.0)
.op
""",
        ngspice_netlist="""* NJF triode region
Vd 2 0 0.5
Vg 1 0 0
R1 2 0 1e9
J1 2 1 0 NJF1
.model NJF1 NJF (BETA=1e-4 VTO=2.0)
.options temp=27
.op
""",
    ))

    # NJF saturation with channel-length modulation
    cases.append(Case(
        name="jfet_njf_saturation_lambda",
        kind="op",
        rtol=5e-3,
        atol=1e-6,
        netlist="""* NJF saturation with lambda
Vd 2 0 10
Vg 1 0 0
R1 2 0 1e9
J1 2 1 0 NJF1
.model NJF1 NJF (BETA=1e-4 VTO=2.0 LAMBDA=0.02)
.op
""",
        ngspice_netlist="""* NJF saturation with lambda
Vd 2 0 10
Vg 1 0 0
R1 2 0 1e9
J1 2 1 0 NJF1
.model NJF1 NJF (BETA=1e-4 VTO=2.0 LAMBDA=0.02)
.options temp=27
.op
""",
    ))

    # JFET gate junction diode
    cases.append(Case(
        name="jfet_gate_diode",
        kind="op",
        rtol=3e-3,
        atol=1e-9,
        netlist="""* JFET gate junction diode
Vg 1 0 0.7
Vs 0 0 0
R1 1 0 1e9
J1 0 1 0 NJF1
.model NJF1 NJF (IS=1e-14 N=1.5)
.op
""",
        ngspice_netlist="""* JFET gate junction diode
Vg 1 0 0.7
Vs 0 0 0
R1 1 0 1e9
J1 0 1 0 NJF1
.model NJF1 NJF (IS=1e-14 N=1.5)
.options temp=27
.op
""",
    ))

    # ==========================================================================
    # Switch Tests (Phase 2)
    # ==========================================================================

    # Voltage-controlled switch ON state
    cases.append(Case(
        name="sw_von_state",
        kind="op",
        rtol=1e-3,
        atol=50e-3,
        xfail="Switch ON state convergence - extreme RON/ROFF ratio causes NR instability",
        netlist="""* Switch ON state
Vctrl 3 0 5
Vin 1 0 5
S1 1 2 3 0 SW1
Rload 2 0 1000
.model SW1 SW (RON=1 ROFF=1e12 VT=0.5 VH=0.5)
.op
""",
        ngspice_netlist="""* Switch ON state
Vctrl 3 0 5
Vin 1 0 5
S1 1 2 3 0 SW1
Rload 2 0 1000
.model SW1 SW (RON=1 ROFF=1e12 VT=0.5 VH=0.5)
.options temp=27
.op
""",
    ))

    # Voltage-controlled switch OFF state
    cases.append(Case(
        name="sw_voff_state",
        kind="op",
        rtol=1e-2,
        atol=1e-6,
        netlist="""* Switch OFF state
Vctrl 3 0 0
Vin 1 0 5
S1 1 2 3 0 SW1
Rload 2 0 1000
.model SW1 SW (RON=1 ROFF=1e12 VT=0.5 VH=0.5)
.op
""",
        ngspice_netlist="""* Switch OFF state
Vctrl 3 0 0
Vin 1 0 5
S1 1 2 3 0 SW1
Rload 2 0 1000
.model SW1 SW (RON=1 ROFF=1e12 VT=0.5 VH=0.5)
.options temp=27
.op
""",
    ))

    # Switch transition region (Vctrl=0.75V is midway in [0.5, 1.0] transition)
    cases.append(Case(
        name="sw_transition_region",
        kind="op",
        rtol=2e-1,
        atol=5e-3,
        netlist="""* Switch transition region
Vctrl 3 0 0.75
Vin 1 0 5
S1 1 2 3 0 SW1
Rload 2 0 1000
.model SW1 SW (RON=1 ROFF=1e12 VT=0.75 VH=0.25)
.op
""",
        ngspice_netlist="""* Switch transition region
Vctrl 3 0 0.75
Vin 1 0 5
S1 1 2 3 0 SW1
Rload 2 0 1000
.model SW1 SW (RON=1 ROFF=1e12 VT=0.75 VH=0.25)
.options temp=27
.op
""",
    ))

    # Current-controlled switch
    cases.append(Case(
        name="csw_current_control",
        kind="op",
        rtol=2e-3,
        atol=1e-9,
        netlist="""* Current-controlled switch ON
Vctrl 3 0 5
Rctrl 3 0 100
Vin 1 0 5
W1 1 2 Vctrl CSW1
Rload 2 0 1000
.model CSW1 CSW (RON=0.5 ROFF=1e10 VT=10m VH=5m)
.op
""",
        ngspice_netlist="""* Current-controlled switch ON
Vctrl 3 0 5
Rctrl 3 0 100
Vin 1 0 5
W1 1 2 Vctrl CSW1
Rload 2 0 1000
.model CSW1 CSW (RON=0.5 ROFF=1e10 VT=10m VH=5m)
.options temp=27
.op
""",
    ))

    # ==========================================================================
    # MOSFET Tests (Phase 3)
    # ==========================================================================

    # NMOS LEVEL=1 saturation
    cases.append(Case(
        name="mos_nmos_level1_sat",
        kind="op",
        rtol=3e-3,
        atol=1e-6,
        netlist="""* NMOS LEVEL=1 saturation
Vdd 3 0 5
Vg 1 0 3
Vs 4 0 0
Rd 3 2 1000
M1 2 1 4 4 NMOS1
.model NMOS1 NMOS (LEVEL=1 VTO=1.0 KP=50u L=1u W=10u LAMBDA=0.05)
.op
""",
        ngspice_netlist="""* NMOS LEVEL=1 saturation
Vdd 3 0 5
Vg 1 0 3
Vs 4 0 0
Rd 3 2 1000
M1 2 1 4 4 NMOS1
.model NMOS1 NMOS (LEVEL=1 VTO=1.0 KP=50u L=1u W=10u LAMBDA=0.05)
.options temp=27
.op
""",
    ))

    # PMOS polarity check (source at positive supply)
    cases.append(Case(
        name="mos_pmos_polarity",
        kind="op",
        rtol=3e-3,
        atol=1e-6,
        netlist="""* PMOS polarity check
Vdd 3 0 5
Vg 1 0 3
Vs 4 0 5
Rd 3 2 1000
M1 2 1 4 4 PMOS1
.model PMOS1 PMOS (LEVEL=1 VTO=-1.0 KP=25u L=1u W=10u)
.op
""",
        ngspice_netlist="""* PMOS polarity check
Vdd 3 0 5
Vg 1 0 3
Vs 4 0 5
Rd 3 2 1000
M1 2 1 4 4 PMOS1
.model PMOS1 PMOS (LEVEL=1 VTO=-1.0 KP=25u L=1u W=10u)
.options temp=27
.op
""",
    ))

    # NMOS LEVEL=2 body effect
    cases.append(Case(
        name="mos_nmos_level2",
        kind="op",
        rtol=5e-3,
        atol=1e-6,
        netlist="""* NMOS LEVEL=2 with body effect
Vdd 3 0 5
Vg 1 0 2
Vs 4 0 0
Vb 5 0 -1
Rd 3 2 1000
M1 2 1 5 4 NMOS2
.model NMOS2 NMOS (LEVEL=2 VTO=0.8 KP=40u GAMMA=0.5 PHI=0.6 L=1u W=10u)
.op
""",
        ngspice_netlist="""* NMOS LEVEL=2 with body effect
Vdd 3 0 5
Vg 1 0 2
Vs 4 0 0
Vb 5 0 -1
Rd 3 2 1000
M1 2 1 5 4 NMOS2
.model NMOS2 NMOS (LEVEL=2 VTO=0.8 KP=40u GAMMA=0.5 PHI=0.6 L=1u W=10u)
.options temp=27
.op
""",
    ))

    # NMOS LEVEL=3 short-channel
    cases.append(Case(
        name="mos_nmos_level3",
        kind="op",
        rtol=8e-3,
        atol=1e-6,
        netlist="""* NMOS LEVEL=3 with mobility degradation
Vdd 3 0 5
Vg 1 0 3
Vs 4 0 0
Rd 3 2 1000
M1 2 1 4 4 NMOS3
.model NMOS3 NMOS (LEVEL=3 VTO=0.7 KP=35u THETA=0.1 L=1u W=10u)
.op
""",
        ngspice_netlist="""* NMOS LEVEL=3 with mobility degradation
Vdd 3 0 5
Vg 1 0 3
Vs 4 0 0
Rd 3 2 1000
M1 2 1 4 4 NMOS3
.model NMOS3 NMOS (LEVEL=3 VTO=0.7 KP=35u THETA=0.1 L=1u W=10u)
.options temp=27
.op
""",
    ))

    # MOSFET capacitance transient
    cases.append(Case(
        name="mos_capacitance_ac",
        kind="tran",
        rtol=5e-3,
        atol=5e-3,
        tran_nodes=("2",),
        netlist="""* MOSFET gate capacitance
Vg 1 0 PULSE(0 5 0 1n 1n 1u 2u)
Vd 3 0 5
R1 3 0 1e9
M1 3 1 0 0 NMOS1
.model NMOS1 NMOS (LEVEL=1 VTO=1.0 KP=50u CGSO=1p CGDO=1p)
.tran 0.1u 3u
""",
        ngspice_netlist="""* MOSFET gate capacitance
Vg 1 0 PULSE(0 5 0 1n 1n 1u 2u)
Vd 3 0 5
R1 3 0 1e9
M1 3 1 0 0 NMOS1
.model NMOS1 NMOS (LEVEL=1 VTO=1.0 KP=50u CGSO=1p CGDO=1p)
.options temp=27
.tran 0.1u 3u
""",
    ))

    # ==========================================================================
    # BJT Tests (Phase 4)
    # ==========================================================================

    # NPN forward active
    cases.append(Case(
        name="bjt_npn_forward_active",
        kind="op",
        rtol=3e-3,
        atol=1e-6,
        netlist="""* NPN forward active
Vcc 3 0 10
Vbb 1 0 0.7
Rb 1 2 10000
Rc 3 4 1000
Q1 4 2 0 NPN1
.model NPN1 NPN (BF=100 IS=1e-15 VAF=100)
.op
""",
        ngspice_netlist="""* NPN forward active
Vcc 3 0 10
Vbb 1 0 0.7
Rb 1 2 10000
Rc 3 4 1000
Q1 4 2 0 NPN1
.model NPN1 NPN (BF=100 IS=1e-15 VAF=100)
.options temp=27
.op
""",
    ))

    # PNP polarity check (emitter at positive supply)
    cases.append(Case(
        name="bjt_pnp_polarity",
        kind="op",
        rtol=3e-3,
        atol=1e-6,
        netlist="""* PNP polarity check
Vee 0 0 10
Vbb 1 0 9.3
Rb 1 2 10000
Rc 4 0 1000
Q1 4 2 0 PNP1
.model PNP1 PNP (BF=80 IS=2e-15)
.op
""",
        ngspice_netlist="""* PNP polarity check
Vee 0 0 10
Vbb 1 0 9.3
Rb 1 2 10000
Rc 4 0 1000
Q1 4 2 0 PNP1
.model PNP1 PNP (BF=80 IS=2e-15)
.options temp=27
.op
""",
    ))

    # BJT saturation
    cases.append(Case(
        name="bjt_saturation",
        kind="op",
        rtol=5e-3,
        atol=50e-3,
        netlist="""* BJT saturation region
Vcc 3 0 5
Vbb 1 0 0.8
Rb 1 2 1000
Rc 3 4 100
Q1 4 2 0 NPN1
.model NPN1 NPN (BF=100 IS=1e-15)
.op
""",
        ngspice_netlist="""* BJT saturation region
Vcc 3 0 5
Vbb 1 0 0.8
Rb 1 2 1000
Rc 3 4 100
Q1 4 2 0 NPN1
.model NPN1 NPN (BF=100 IS=1e-15)
.options temp=27
.op
""",
    ))

    # BJT Early effect
    cases.append(Case(
        name="bjt_early_voltage",
        kind="op",
        rtol=5e-3,
        atol=1e-6,
        netlist="""* BJT Early effect
Vcc 3 0 20
Vbb 1 0 0.7
Rb 1 2 10000
Rc 3 4 1000
Q1 4 2 0 NPN1
.model NPN1 NPN (BF=100 IS=1e-15 VAF=50)
.op
""",
        ngspice_netlist="""* BJT Early effect
Vcc 3 0 20
Vbb 1 0 0.7
Rb 1 2 10000
Rc 3 4 1000
Q1 4 2 0 NPN1
.model NPN1 NPN (BF=100 IS=1e-15 VAF=50)
.options temp=27
.op
""",
    ))

    # BJT reverse beta
    cases.append(Case(
        name="bjt_reverse_beta",
        kind="op",
        rtol=1e-2,
        atol=1e-6,
        netlist="""* BJT reverse beta (inverted mode)
Veb 3 0 0.7
Vcb 1 0 5
Rb 1 2 10000
Rc 3 4 1000
Q1 2 4 3 NPN1
.model NPN1 NPN (BF=100 BR=5 IS=1e-15)
.op
""",
        ngspice_netlist="""* BJT reverse beta (inverted mode)
Veb 3 0 0.7
Vcb 1 0 5
Rb 1 2 10000
Rc 3 4 1000
Q1 2 4 3 NPN1
.model NPN1 NPN (BF=100 BR=5 IS=1e-15)
.options temp=27
.op
""",
    ))

    # ==========================================================================
    # Diode Enhancement Tests (Phase 5)
    # ==========================================================================

    # Diode reverse breakdown
    cases.append(Case(
        name="diode_breakdown",
        kind="op",
        rtol=1e-2,
        atol=1e-6,
        netlist="""* Diode reverse breakdown
V1 1 0 120
R1 1 2 1000
D1 2 0 D1
.model D1 D (BV=100 IBV=1u IS=1e-14)
.op
""",
        ngspice_netlist="""* Diode reverse breakdown
V1 1 0 120
R1 1 2 1000
D1 2 0 D1
.model D1 D (BV=100 IBV=1u IS=1e-14)
.options temp=27
.op
""",
    ))

    # Diode junction capacitance
    cases.append(Case(
        name="diode_junction_cap",
        kind="op",
        rtol=5e-3,
        atol=1e-15,
        netlist="""* Diode junction capacitance (reverse bias)
V1 1 0 -5
R1 1 0 1e9
D1 1 0 D1
.model D1 D (CJO=2p VJ=0.8 M=0.5 IS=1e-14)
.op
""",
        ngspice_netlist="""* Diode junction capacitance (reverse bias)
V1 1 0 -5
R1 1 0 1e9
D1 1 0 D1
.model D1 D (CJO=2p VJ=0.8 M=0.5 IS=1e-14)
.options temp=27
.op
""",
    ))

    # Diode transit time (diffusion capacitance)
    cases.append(Case(
        name="diode_transit_time",
        kind="tran",
        rtol=1e-2,
        atol=5e-3,
        tran_nodes=("2",),
        netlist="""* Diode transit time (switching)
V1 1 0 PULSE 0 5 0 1n 1n 100n 200n
R1 1 2 100
D1 2 0 D1
.model D1 D (TT=10n IS=1e-14)
.tran 1n 300n
""",
        ngspice_netlist="""* Diode transit time (switching)
V1 1 0 PULSE(0 5 0 1n 1n 100n 200n)
R1 1 2 100
D1 2 0 D1
.model D1 D (TT=10n IS=1e-14)
.options temp=27
.tran 1n 300n
""",
    ))

    return cases


def run_case(case: Case, ngspice_cmd: str, verbose: bool = False) -> tuple[str, str]:
    with tempfile.TemporaryDirectory(prefix="splice-ngspice-") as tmp:
        workdir = Path(tmp)
        netlist = case.netlist if case.netlist.endswith("\n") else case.netlist + "\n"
        ng_netlist = ngspice_prepare(case.ngspice_netlist or netlist, case)

        try:
            splice_out, splice_err = run_splice(netlist, workdir)
        except Exception as e:
            status = "XFAIL" if case.xfail else "FAIL"
            return status, f"splice error: {e}" + (f" (xfail: {case.xfail})" if case.xfail else "")

        try:
            ng_out = run_ngspice(ng_netlist, workdir, ngspice_cmd)
        except Exception as e:
            status = "XFAIL" if case.xfail else "FAIL"
            return status, f"ngspice error: {e}" + (f" (xfail: {case.xfail})" if case.xfail else "")

        try:
            splice_rows = parse_splice_csv(splice_out)
            if case.kind == "op":
                s_v = splice_op_voltages(splice_rows)
                g_v = parse_spice_op_voltages(ng_out)
                errs = compare_voltages(g_v, s_v, case.rtol, case.atol)
            elif case.kind == "tran":
                g_rows = parse_spice_tran_print(ng_out)
                errs = compare_tran(case, splice_rows, g_rows)
            else:
                errs = [f"unknown case kind: {case.kind}"]
        except Exception as e:
            status = "XFAIL" if case.xfail else "FAIL"
            msg = f"parse/compare error: {e}"
            if case.xfail:
                msg += f" (xfail: {case.xfail})"
            if verbose:
                msg += f"\n--- splice stdout ---\n{splice_out[:800]}\n--- ngspice ---\n{ng_out[:800]}"
            return status, msg

        if errs:
            detail = "; ".join(errs[:5])
            if len(errs) > 5:
                detail += f" (+{len(errs)-5} more)"
            if case.xfail:
                return "XFAIL", f"{detail} (known: {case.xfail})"
            if verbose:
                detail += f"\n--- splice ---\n{splice_out[:800]}\n--- ngspice ---\n{ng_out[:1200]}"
            return "FAIL", detail
        if case.xfail:
            return "XPASS", f"ok (was xfail: {case.xfail})"
        return "PASS", "ok"


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Splice vs ngspice correctness checks")
    parser.add_argument("--verbose", "-v", action="store_true")
    parser.add_argument("--case", action="append", default=[], help="Run only named case (repeatable)")
    parser.add_argument("--list", action="store_true", help="List cases and exit")
    parser.add_argument("--ngspice", default=os.environ.get("NGSPICE", ""), help="Path to ngspice binary")
    args = parser.parse_args(argv)

    cases = make_cases()
    if args.list:
        for c in cases:
            print(f"{c.name}\t{c.kind}")
        return 0

    selected = cases
    if args.case:
        wanted = set(args.case)
        selected = [c for c in cases if c.name in wanted]
        missing = wanted - {c.name for c in selected}
        if missing:
            print(f"Unknown case(s): {', '.join(sorted(missing))}", file=sys.stderr)
            return 2

    try:
        ngspice_cmd = args.ngspice or find_ngspice()
    except Exception as e:
        print(f"SKIP: {e}", file=sys.stderr)
        return 2

    if not SPLICE.exists():
        print(f"Splice binary not found: {SPLICE}", file=sys.stderr)
        print("Build it with: cargo build --release", file=sys.stderr)
        return 2

    print(f"splice:  {SPLICE}")
    print(f"ngspice: {ngspice_cmd}")
    print(f"cases:   {len(selected)}")

    failures = 0
    xfails = 0
    xpasses = 0
    for case in selected:
        status, msg = run_case(case, ngspice_cmd, verbose=args.verbose)
        print(f"[{status}] {case.name}: {msg}")
        if status == "FAIL":
            failures += 1
        elif status == "XFAIL":
            xfails += 1
        elif status == "XPASS":
            xpasses += 1

    passed = len(selected) - failures - xfails
    print(f"result: {passed}/{len(selected)} passed, {xfails} xfailed, {xpasses} xpassed, {failures} failed")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
