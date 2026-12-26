#!/usr/bin/env python3
"""Vendor model validation: ngspice reference generation + verification.

Loads the vendor model files under
``src/tests/e2e/netlists/vendors/`` in both simulators and compares node
results per analysis with ``|a-b| <= rtol*max(|a|,|b|) + atol``.

Modes:
    (default)  Run ngspice AND Splice on every vendor deck, write one
               ``.ref`` file per deck/analysis into ``vendors/references/``
               and print the live comparison report. Nodes that exceed the
               tolerance are recorded in the file as ``known_deviation``
               bounds - the committed state of today's model gaps, not a fix.
    --verify   No ngspice needed: run Splice only and check it against the
               committed ``.ref`` files. Nodes with a recorded deviation
               must stay within their bound; all other nodes must meet the
               tolerance. Exit 0 clean, 1 mismatch, 2 prerequisites missing.

The ``.ref`` format is CSV with ``#`` comment lines: a header naming the
columns (first column is the axis), one row per sample. OP stores one row
(axis 0). DC/AC store the reference interpolated onto Splice's sweep /
frequency axis. TRAN stores ngspice's native adaptive trace - the
consumer interpolates onto its own time grid.

Usage:
    python scripts/vendor_ngspice_reference.py
    python scripts/vendor_ngspice_reference.py --verify
    python scripts/vendor_ngspice_reference.py --deck mos_2n7000 -v
"""

from __future__ import annotations

import argparse
import math
import shutil
import subprocess
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from mos_ngspice_compare import (  # shared comparison helpers
    DEFAULT_ATOL,
    DEFAULT_RTOL,
    interpolate,
    parse_ngspice_op,
    parse_ngspice_table,
    parse_wrdata,
    prepare_ngspice,
    split_analyses,
)
from ngspice_correctness import (
    SPLICE,
    find_ngspice,
    normalize_node,
    parse_splice_csv,
    run_ngspice,
    run_splice,
)

REPO_ROOT = Path(__file__).resolve().parent.parent
VENDOR_DIR = REPO_ROOT / "src" / "tests" / "e2e" / "netlists" / "vendors"
REFERENCE_DIR = VENDOR_DIR / "references"

RTOL_KEY = "rtol"
ATOL_KEY = "atol"


def dev_bound(worst: float, atol: float) -> float:
    """Recorded bound for a known deviation: the measured worst error with
    a 1% margin so rebuilds do not trip on the last digit."""
    return worst * 1.01 + atol * 1e-6


def copy_libs(workdir: Path) -> None:
    """Both engines resolve ``.include`` against the deck's folder, and the
    run helpers write their deck copies into ``workdir`` - so the vendor
    libraries ride along."""
    for lib in VENDOR_DIR.glob("*.lib"):
        shutil.copy(lib, workdir / lib.name)


def splice_series(
    rows: list[dict[str, float]], analysis: str
) -> tuple[str, list[str], dict[str, list[tuple[float, float]]]]:
    """Axis name, node names and per-node (x, value) series of a Splice CSV
    run (AC magnitudes, like the MOS harness)."""
    x_name = next(iter(rows[0]))
    nodes = [node for key in rows[0] if (node := normalize_node(key)) is not None]
    series: dict[str, list[tuple[float, float]]] = {node: [] for node in nodes}
    for row in rows:
        for node in nodes:
            key = next(k for k in row if normalize_node(k) == node)
            value = row[key]
            if analysis == "ac":
                value = abs(value)
            series[node].append((row[x_name], value))
    return x_name, nodes, series


def ng_series_for(
    analysis: str,
    ng_out: str,
    nodes: list[str],
) -> dict[str, list[tuple[float, float | complex]]]:
    """Per-node ngspice series of one analysis run."""
    if analysis == "op":
        values = parse_ngspice_op(ng_out)
        return {node: [(0.0, values[node])] for node in nodes if node in values}
    if analysis == "tran":
        raw = parse_wrdata(ng_out, len(nodes))
        return {node: sorted(raw[k]) for k, node in enumerate(nodes)}
    rows = parse_ngspice_table(ng_out)
    if not rows:
        raise RuntimeError("no ngspice table parsed")
    ng_x = next(iter(rows[0]))
    # ngspice AC prints one table per vector; a node's column only exists
    # in its own tables, so search every row's keys, not just rows[0].
    all_keys: set[str] = set()
    for row in rows:
        all_keys.update(row)
    out: dict[str, list[tuple[float, float | complex]]] = {}
    for node in nodes:
        key = next((k for k in (f"v({node})", node) if k in all_keys), None)
        if key is None:
            continue
        out[node] = sorted((row[ng_x], row[key]) for row in rows if key in row)
    return out


def golden_at(
    analysis: str,
    ng: list[tuple[float, float | complex]],
    x: float,
) -> float:
    """ngspice reference value at one axis point."""
    if analysis == "ac":
        log_ng = [(math.log10(fx), v) for fx, v in ng if fx > 0]
        real = [(lx, v.real) for lx, v in log_ng]
        imag = [(lx, v.imag) for lx, v in log_ng]
        lx = math.log10(x)
        return abs(complex(interpolate(real, lx), interpolate(imag, lx)))
    return float(interpolate([(fx, float(v)) for fx, v in ng], x))


def build_reference_rows(
    analysis: str,
    splice_axis: list[float],
    ng: dict[str, list[tuple[float, float | complex]]],
    nodes: list[str],
) -> list[list[float]]:
    """Reference table rows: axis column first, then one column per node.

    OP has a single row (axis 0). DC/AC interpolate ngspice onto Splice's
    axis. TRAN keeps ngspice's native trace - every wrdata vector shares
    the same adaptive time grid.
    """
    if analysis == "tran":
        per_node = [ng[node] for node in nodes]
        return [
            [t] + [series[i][1] for series in per_node]
            for i, (t, _) in enumerate(per_node[0])
        ]
    return [[x] + [golden_at(analysis, ng[node], x) for node in nodes] for x in splice_axis]


def compare_to_reference(
    analysis: str,
    splice: dict[str, list[tuple[float, float]]],
    ref_nodes: list[str],
    ref_rows: list[list[float]],
    rtol: float,
    atol: float,
) -> dict[str, tuple[int, float]]:
    """Per-node (failed_points, worst_abs_err) of Splice vs the reference."""
    ref_series = {
        node: [(row[0], row[1 + i]) for row in ref_rows]
        for i, node in enumerate(ref_nodes)
    }
    result: dict[str, tuple[int, float]] = {}
    for node, points in splice.items():
        if node not in ref_series:
            continue
        failures = 0
        worst = 0.0
        for x, actual in points:
            golden = golden_at(analysis, ref_series[node], x)
            diff = abs(actual - golden)
            worst = max(worst, diff)
            if diff > atol + rtol * max(abs(golden), abs(actual)):
                failures += 1
        result[node] = (failures, worst)
    return result


def write_ref(
    path: Path,
    deck: str,
    analysis: str,
    header_cols: list[str],
    rows: list[list[float]],
    deviations: dict[str, float],
    ngspice_version: str,
    rtol: float,
    atol: float,
) -> None:
    lines = [
        f"# ngspice reference for {deck} [{analysis}]",
        f"# generated: {datetime.now(timezone.utc):%Y-%m-%dT%H:%M:%SZ}"
        f" ngspice={ngspice_version} {RTOL_KEY}={rtol:g} {ATOL_KEY}={atol:g}",
    ]
    for node, bound in sorted(deviations.items()):
        lines.append(f"# known_deviation: {node}={bound:.6e}")
    lines.append(",".join(header_cols))
    for row in rows:
        lines.append(",".join(f"{v:.17g}" for v in row))
    path.write_text("\n".join(lines) + "\n")


def parse_ref(path: Path) -> tuple[list[str], dict[str, float], list[list[float]]]:
    """Header columns, known-deviation bounds and numeric rows of a .ref."""
    columns: list[str] = []
    deviations: dict[str, float] = {}
    rows: list[list[float]] = []
    for line in path.read_text().splitlines():
        line = line.strip()
        if not line:
            continue
        if line.startswith("#"):
            if line.startswith("# known_deviation:"):
                _, _, assignment = line.partition(":")
                name, _, bound = assignment.strip().partition("=")
                deviations[name.strip()] = float(bound)
            continue
        if not columns:
            columns = [c.strip() for c in line.split(",")]
            continue
        rows.append([float(v) for v in line.split(",")])
    return columns, deviations, rows


def run_one(
    deck_path: Path,
    ngspice_cmd: str,
    ngspice_version: str,
    rtol: float,
    atol: float,
    verbose: bool,
) -> list[str]:
    """Generate the references of one deck; returns report lines."""
    messages: list[str] = []
    deck = deck_path.read_text()
    for analysis, variant in split_analyses(deck):
        with tempfile.TemporaryDirectory(prefix="vendor-ngspice-") as tmp:
            workdir = Path(tmp)
            copy_libs(workdir)
            try:
                splice_out, _ = run_splice(variant, workdir)
                rows = parse_splice_csv(splice_out)
                x_name, _, series = splice_series(rows, analysis)
                nodes = [node for node in series]
                ng_out = run_ngspice(
                    prepare_ngspice(variant, analysis, nodes), workdir, ngspice_cmd
                )
                ng = ng_series_for(analysis, ng_out, nodes)
            except Exception as error:  # noqa: BLE001 - report any run failure
                messages.append(
                    f"[FAIL] {deck_path.name} [{analysis}]: run error: {error}"
                )
                continue
        ref_nodes = [node for node in nodes if node in ng]
        if not ref_nodes:
            messages.append(f"[FAIL] {deck_path.name} [{analysis}]: no shared nodes")
            continue
        compared = [node for node in ref_nodes if node in series and series[node]]
        splice_axis = [x for x, _ in series[compared[0]]] if compared else []
        ref_rows = build_reference_rows(analysis, splice_axis, ng, ref_nodes)
        compared_result = compare_to_reference(
            analysis, series, ref_nodes, ref_rows, rtol, atol
        )
        deviations = {
            node: dev_bound(worst, atol)
            for node, (failures, worst) in compared_result.items()
            if failures
        }
        name = f"{deck_path.stem}__{analysis}.ref"
        axis_col = x_name if analysis != "op" else "op"
        write_ref(
            REFERENCE_DIR / name,
            deck_path.name,
            analysis,
            [axis_col] + ref_nodes,
            ref_rows,
            deviations,
            ngspice_version,
            rtol,
            atol,
        )
        worst_detail = ", ".join(
            f"{node}={worst:.3g}"
            for node, (_, worst) in sorted(compared_result.items())
        )
        status = "PASS" if not deviations else f"DEVIATION ({len(deviations)} nodes)"
        messages.append(f"[{status}] {deck_path.name} [{analysis}] -> {name}")
        messages.append(f"    worst abs err: {worst_detail}")
        if verbose:
            for node, bound in sorted(deviations.items()):
                messages.append(f"    known_deviation: {node} <= {bound:.6e}")
    return messages


def verify_one(deck_path: Path, rtol: float, atol: float) -> list[str]:
    """Check Splice against the committed references of one deck."""
    messages: list[str] = []
    deck = deck_path.read_text()
    for analysis, variant in split_analyses(deck):
        ref_path = REFERENCE_DIR / f"{deck_path.stem}__{analysis}.ref"
        if not ref_path.exists():
            messages.append(
                f"[FAIL] {deck_path.name} [{analysis}]: {ref_path.name} missing"
            )
            continue
        columns, deviations, ref_rows = parse_ref(ref_path)
        with tempfile.TemporaryDirectory(prefix="vendor-verify-") as tmp:
            workdir = Path(tmp)
            copy_libs(workdir)
            try:
                splice_out, _ = run_splice(variant, workdir)
                rows = parse_splice_csv(splice_out)
            except Exception as error:  # noqa: BLE001 - report any run failure
                messages.append(
                    f"[FAIL] {deck_path.name} [{analysis}]: run error: {error}"
                )
                continue
        _, _, series = splice_series(rows, analysis)
        ref_nodes = columns[1:]
        compared = compare_to_reference(
            analysis, series, ref_nodes, ref_rows, rtol, atol
        )
        failures = []
        for node, (failed, worst) in sorted(compared.items()):
            if node in deviations:
                if worst > deviations[node]:
                    failures.append(
                        f"{node}: {worst:.6g} exceeds recorded bound "
                        f"{deviations[node]:.6g}"
                    )
            elif failed:
                failures.append(f"{node}: {worst:.6g} exceeds tolerance")
        status = "PASS" if not failures else f"FAIL ({len(failures)})"
        messages.append(f"[{status}] {deck_path.name} [{analysis}] vs {ref_path.name}")
        messages.extend(f"    {f}" for f in failures)
    return messages


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Vendor model validation vs ngspice")
    parser.add_argument("--deck", action="append", default=[], help="Deck stem (repeatable)")
    parser.add_argument(
        "--verify", action="store_true", help="Check against committed .ref files"
    )
    parser.add_argument("--ngspice", default="", help="Path to the ngspice binary")
    parser.add_argument("--rtol", type=float, default=DEFAULT_RTOL)
    parser.add_argument("--atol", type=float, default=DEFAULT_ATOL)
    parser.add_argument("--verbose", "-v", action="store_true")
    args = parser.parse_args(argv)

    names = args.deck or [p.stem for p in sorted(VENDOR_DIR.glob("*.cir"))]
    decks = [VENDOR_DIR / f"{n if n.endswith('.cir') else n}.cir" for n in names]
    if not decks:
        print(f"no decks found in {VENDOR_DIR}")
        return 2

    if args.verify:
        if not REFERENCE_DIR.exists() or not any(REFERENCE_DIR.glob("*.ref")):
            print(f"no references in {REFERENCE_DIR} - run without --verify first")
            return 2
        if not SPLICE.exists():
            print(f"splice binary missing at {SPLICE}")
            return 2
        messages: list[str] = []
        ok = True
        for deck in decks:
            lines = verify_one(deck, args.rtol, args.atol)
            ok = ok and not any("[FAIL]" in line for line in lines)
            messages.extend(lines)
        print("\n".join(messages))
        return 0 if ok else 1

    try:
        ngspice_cmd = args.ngspice or find_ngspice()
    except RuntimeError as error:
        print(error)
        return 2
    version = "unknown"
    try:
        probe = subprocess.run(
            [ngspice_cmd, "-v"], capture_output=True, text=True, timeout=10
        )
        first = (probe.stdout + probe.stderr).strip().splitlines()
        version = first[0].strip() if first else "unknown"
    except Exception:  # noqa: BLE001 - version probe is best effort
        pass
    REFERENCE_DIR.mkdir(parents=True, exist_ok=True)
    messages = []
    ok = True
    for deck in decks:
        lines = run_one(deck, ngspice_cmd, version, args.rtol, args.atol, args.verbose)
        ok = ok and not any("[FAIL]" in line for line in lines)
        messages.extend(lines)
    print("\n".join(messages))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
