#!/usr/bin/env python3
"""MOS accuracy comparison: Splice vs ngspice.

Runs every analysis of a deck in both simulators and compares the node
results with ``|a-b| <= rtol*max(|a|,|b|) + atol``:

- OP: node voltages at the operating point.
- DC: node voltages at every sweep point.
- AC: node magnitudes at Splice's frequencies (ngspice interpolated in
  log-frequency; Splice reports magnitudes).
- TRAN: node voltages at Splice's time points (ngspice interpolated - the
  two simulators adapt their steps differently).

Usage:
    python scripts/mos_ngspice_compare.py
    python scripts/mos_ngspice_compare.py --deck src/tests/e2e/netlists/spice/test_dc_mosfet.cir
    python scripts/mos_ngspice_compare.py --verbose

Exit codes: 0 all decks match, 1 mismatches, 2 prerequisites missing
(ngspice or the splice binary).
"""

from __future__ import annotations

import argparse
import math
import re
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from ngspice_correctness import (  # shared helpers
    SPLICE,
    find_ngspice,
    normalize_node,
    parse_splice_csv,
    run_ngspice,
    run_splice,
    spice_title,
)

REPO_ROOT = Path(__file__).resolve().parent.parent
MOS_CORPUS = REPO_ROOT / "src" / "tests" / "e2e" / "netlists" / "spice"

ANALYSIS_RE = re.compile(r"^\s*\.(op|dc|ac|tran)\b", re.IGNORECASE)
DEFAULT_RTOL = 1e-3
DEFAULT_ATOL = 1e-6


def is_mos_deck(path: Path) -> bool:
    """True when the deck instantiates at least one MOSFET."""
    return any(
        re.match(r"^\s*M\w+\s", line) for line in path.read_text().splitlines()
    )


def default_decks() -> list[Path]:
    return sorted(path for path in MOS_CORPUS.glob("*.cir") if is_mos_deck(path))


def split_analyses(deck: str) -> list[tuple[str, str]]:
    """One deck variant per analysis directive (or OP when there is none)."""
    lines = deck.splitlines()
    directives = [(i, m.group(1).lower()) for i, line in enumerate(lines) if (m := ANALYSIS_RE.match(line))]
    if not directives:
        return [("op", deck)]
    variants = []
    for index, kind in directives:
        kept = [line for i, line in enumerate(lines) if i == index or not ANALYSIS_RE.match(line)]
        variants.append((kind, "\n".join(kept) + "\n"))
    return variants


def prepare_ngspice(deck: str, analysis: str, nodes: list[str]) -> str:
    """Deck for ngspice with aligned options and a parseable control block."""
    text = spice_title(deck, f"mos accuracy {analysis}")
    lines = text.splitlines()
    if ".options" not in text.lower():
        lines.insert(1, ".options temp=27 rshunt=1e9")
    text = "\n".join(lines) + "\n"
    if analysis == "tran":
        prints = " ".join(f"v({node})" for node in nodes)
        control = (
            ".control\nset filetype=ascii\nset numdgt=12\nrun\n"
            f"wrdata ng_out.txt {prints}\nquit\n.endc\n"
        )
    elif analysis == "op":
        control = ".control\nset numdgt=12\nop\nprint all\nquit\n.endc\n"
    else:
        control = ".control\nset numdgt=12\nrun\nprint all\nquit\n.endc\n"
    return text + control


def parse_ngspice_value(token: str) -> float | complex:
    if "," in token:
        real, imag = token.split(",", 1)
        return complex(float(real), float(imag))
    return float(token)


def parse_ngspice_op(text: str) -> dict[str, float]:
    """Node voltages of an ngspice OP: `v(2) = ...` or `d = ...` lines.

    Branch currents (`... #branch`) are skipped.
    """
    out: dict[str, float] = {}
    for line in text.splitlines():
        match = re.match(
            r"^\s*([A-Za-z_][\w()#-]*)\s*=\s*([+-]?\d+(?:\.\d+)?(?:e[+-]?\d+)?)\s*$",
            line,
            re.IGNORECASE,
        )
        if not match:
            continue
        name, value = match.group(1), float(match.group(2))
        if name.lower().endswith("#branch"):
            continue
        out[normalize_node(name) or name] = value
    if not out:
        raise RuntimeError("could not parse ngspice OP voltages")
    return out


def parse_ngspice_table(text: str) -> list[dict[str, float | complex]]:
    """Parse a `print all` table (DC/AC): Index plus one column per vector."""
    rows: list[dict[str, float | complex]] = []
    header: list[str] | None = None
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.lower().startswith("index"):
            header = stripped.split()
            continue
        if header and re.match(r"^\d+\s", stripped):
            # Complex columns print as `re, im` - possibly split by
            # whitespace; join them before splitting the row.
            stripped = re.sub(r",\s+", ",", stripped)
            parts = stripped.split()
            if len(parts) != len(header):
                continue
            row: dict[str, float | complex] = {}
            for name, token in zip(header, parts):
                if name.lower() != "index":
                    row[name.lower()] = parse_ngspice_value(token)
            rows.append(row)
    return rows


def parse_wrdata(text: str, node_count: int) -> list[list[tuple[float, float]]]:
    """Parse ngspice `wrdata` output: node_count groups of (scale, value)."""
    series: list[list[tuple[float, float]]] = [[] for _ in range(node_count)]
    for line in text.splitlines():
        parts = line.split()
        if len(parts) != 2 * node_count:
            continue
        try:
            numbers = [float(part) for part in parts]
        except ValueError:
            continue
        for k in range(node_count):
            series[k].append((numbers[2 * k], numbers[2 * k + 1]))
    return series


def interpolate(series: list[tuple[float, float]], x: float) -> float:
    """Linear interpolation of a sorted (x, y) series, clamped at the ends."""
    if not series:
        raise ValueError("empty series")
    if x <= series[0][0]:
        return series[0][1]
    if x >= series[-1][0]:
        return series[-1][1]
    for (x0, y0), (x1, y1) in zip(series, series[1:]):
        if x0 <= x <= x1:
            if x1 == x0:
                return y0
            t = (x - x0) / (x1 - x0)
            return y0 + t * (y1 - y0)
    return series[-1][1]


def compare_ac_series(
    node: str,
    splice_series: list[tuple[float, float]],
    ng_series: list[tuple[float, complex]],
    rtol: float,
    atol: float,
) -> tuple[int, float, str]:
    """Compare AC magnitudes at Splice's points.

    ngspice's complex value is interpolated (real and imaginary parts, in
    log-frequency) and its magnitude compared - Splice reports magnitudes.
    """
    log_ng = [(math.log10(x), v) for x, v in ng_series if x > 0]
    real = [(x, v.real) for x, v in log_ng]
    imag = [(x, v.imag) for x, v in log_ng]

    failures = 0
    worst_rel = 0.0
    worst_detail = ""
    for x, actual in splice_series:
        if x <= 0:
            continue
        lx = math.log10(x)
        golden = abs(complex(interpolate(real, lx), interpolate(imag, lx)))
        tolerance = atol + rtol * max(abs(golden), abs(actual))
        diff = abs(actual - golden)
        rel = diff / max(abs(golden), abs(actual), 1e-30)
        if rel > worst_rel:
            worst_rel = rel
            worst_detail = (
                f"V({node})@f={x:.6g}: splice={actual:.9g} ngspice={golden:.9g} "
                f"abs_err={diff:.3g} tol={tolerance:.3g}"
            )
        if diff > tolerance:
            failures += 1
    return failures, worst_rel, worst_detail


def compare_series(
    node: str,
    splice_series: list[tuple[float, float]],
    ng_series: list[tuple[float, float]],
    rtol: float,
    atol: float,
) -> tuple[int, float, str]:
    """Compare at Splice's x points. Returns (failures, worst_rel, detail)."""
    failures = 0
    worst_rel = 0.0
    worst_detail = ""
    for x, actual in splice_series:
        golden = interpolate(ng_series, x)
        tolerance = atol + rtol * max(abs(golden), abs(actual))
        diff = abs(actual - golden)
        rel = diff / max(abs(golden), abs(actual), 1e-30)
        if rel > worst_rel:
            worst_rel = rel
            worst_detail = (
                f"V({node})@x={x:.6g}: splice={actual:.9g} ngspice={golden:.9g} "
                f"abs_err={diff:.3g} tol={tolerance:.3g}"
            )
        if diff > tolerance:
            failures += 1
    return failures, worst_rel, worst_detail


def first_column(rows: list[dict[str, float]]) -> str:
    return next(iter(rows[0]))


def compare_deck(
    deck_path: Path,
    ngspice_cmd: str,
    rtol: float,
    atol: float,
    verbose: bool,
) -> tuple[bool, list[str]]:
    messages: list[str] = []
    ok = True
    deck = deck_path.read_text()
    for analysis, variant in split_analyses(deck):
        with tempfile.TemporaryDirectory(prefix="mos-ngspice-") as tmp:
            workdir = Path(tmp)
            try:
                splice_out, _ = run_splice(variant, workdir)
                splice_rows = parse_splice_csv(splice_out)
                nodes = [
                    node
                    for key in splice_rows[0]
                    if (node := normalize_node(key)) is not None
                ]
                ng_out = run_ngspice(
                    prepare_ngspice(variant, analysis, nodes), workdir, ngspice_cmd
                )
            except Exception as error:  # noqa: BLE001 - report any run failure
                ok = False
                messages.append(f"[FAIL] {deck_path.name} [{analysis}]: run error: {error}")
                continue

            if analysis == "op":
                ng_values = parse_ngspice_op(ng_out)
                failures = 0
                worst = 0.0
                detail = ""
                for row in splice_rows:
                    for key, actual in row.items():
                        node = normalize_node(key)
                        if node is None or node not in ng_values:
                            continue
                        golden = ng_values[node]
                        tolerance = atol + rtol * max(abs(golden), abs(actual))
                        diff = abs(actual - golden)
                        rel = diff / max(abs(golden), abs(actual), 1e-30)
                        if rel > worst:
                            worst = rel
                            detail = f"V({node}): splice={actual:.9g} ngspice={golden:.9g}"
                        if diff > tolerance:
                            failures += 1
                ok = ok and failures == 0
                status = "PASS" if failures == 0 else f"FAIL ({failures} nodes)"
                messages.append(f"[{status}] {deck_path.name} [op]: worst {detail}")
                continue

            if analysis == "tran":
                series = parse_wrdata(ng_out, len(nodes))
                x_name = "time"
                ng_series = {
                    node: sorted(series[k]) for k, node in enumerate(nodes)
                }
                splice_series = {node: [] for node in nodes}
                for row in splice_rows:
                    for node in nodes:
                        key = next(k for k in row if normalize_node(k) == node)
                        splice_series[node].append((row[x_name], row[key]))
            else:
                ng_rows = parse_ngspice_table(ng_out)
                if not ng_rows:
                    ok = False
                    messages.append(
                        f"[FAIL] {deck_path.name} [{analysis}]: no ngspice table parsed"
                    )
                    continue
                ng_x = next(iter(ng_rows[0]))
                ng_series = {}
                for node in nodes:
                    # ngspice names numbered nodes v(2) and named ones d.
                    key = next(
                        (k for k in (f"v({node})", node) if k in ng_rows[0]), None
                    )
                    if key is None:
                        continue
                    ng_series[node] = sorted(
                        (row[ng_x], row[key]) for row in ng_rows if key in row
                    )
                splice_series = {node: [] for node in nodes}
                x_key = first_column(splice_rows)
                for row in splice_rows:
                    for node in nodes:
                        key = next(k for k in row if normalize_node(k) == node)
                        value = row[key]
                        if analysis == "ac":
                            # Splice reports magnitudes; interp on magnitude
                            # is not valid on a complex series, so compare
                            # magnitudes of the interpolated complex value.
                            value = abs(value)
                        splice_series[node].append((row[x_key], value))
            total = 0
            worst_rel = 0.0
            worst_detail = ""
            for node in nodes:
                if node not in ng_series:
                    continue
                if analysis == "ac":
                    failures, rel, detail = compare_ac_series(
                        node, splice_series[node], ng_series[node], rtol, atol
                    )
                else:
                    failures, rel, detail = compare_series(
                        node, splice_series[node], ng_series[node], rtol, atol
                    )
                total += failures
                if rel > worst_rel:
                    worst_rel = rel
                    worst_detail = detail
            ok = ok and total == 0
            status = "PASS" if total == 0 else f"FAIL ({total} points)"
            messages.append(
                f"[{status}] {deck_path.name} [{analysis}]: worst {worst_detail}"
            )
            if verbose and total:
                messages.extend(
                    f"    {node}: {len(splice_series[node])} points"
                    for node in nodes
                )
    return ok, messages


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="MOS accuracy comparison vs ngspice")
    parser.add_argument("--deck", action="append", default=[], help="Deck to compare (repeatable)")
    parser.add_argument("--ngspice", default="", help="Path to the ngspice binary")
    parser.add_argument("--rtol", type=float, default=DEFAULT_RTOL)
    parser.add_argument("--atol", type=float, default=DEFAULT_ATOL)
    parser.add_argument("--verbose", "-v", action="store_true")
    args = parser.parse_args(argv)

    if not SPLICE.exists():
        print(f"Splice binary not found: {SPLICE}", file=sys.stderr)
        print("Build it with: cargo build", file=sys.stderr)
        return 2
    try:
        ngspice_cmd = args.ngspice or find_ngspice()
    except Exception as error:  # noqa: BLE001 - a missing prerequisite
        print(f"SKIP: {error}", file=sys.stderr)
        return 2

    decks = [Path(deck) for deck in args.deck] or default_decks()
    if not decks:
        print("No MOS decks found", file=sys.stderr)
        return 2

    print(f"splice:  {SPLICE}")
    print(f"ngspice: {ngspice_cmd}")
    print(f"decks:   {len(decks)}")
    print(f"tolerance: |a-b| <= {args.rtol}*max(|a|,|b|) + {args.atol}")

    all_ok = True
    for deck in decks:
        ok, messages = compare_deck(deck, ngspice_cmd, args.rtol, args.atol, args.verbose)
        all_ok = all_ok and ok
        for message in messages:
            print(message)
    return 0 if all_ok else 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
