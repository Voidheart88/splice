#!/usr/bin/env python3
"""Plot a Monte Carlo benchmark run.

Reads the runs CSV written by the `monte_carlo_bench` test
(`SPLICE_MC_REPORT_DIR=reports/monte-carlo` appends to `runs.csv`) and renders
the runs as a 3D scatter: X = circuit size, Y = density (e/n), Z = time.

Usage:
    python3 scripts/monte_carlo_plot.py [runs.csv] [-o benchmark.html]
"""
import argparse
import csv
from pathlib import Path

import plotly.graph_objects as go

CLASS_ORDER = ["linear", "nonlinear", "reactive", "mixed"]
CLASS_COLORS = {
    "linear": "#1f77b4",
    "nonlinear": "#d62728",
    "reactive": "#2ca02c",
    "mixed": "#9467bd",
}
SOLVER_SYMBOLS = {"splice": "circle", "splice-klu": "square"}


def parse_args():
    parser = argparse.ArgumentParser(description="Plot a Monte Carlo benchmark run")
    parser.add_argument(
        "csv", nargs="?", default="reports/monte-carlo/runs.csv", type=Path
    )
    parser.add_argument(
        "-o", "--output", type=Path, help="output HTML (default: next to the CSV)"
    )
    parser.add_argument(
        "--convergence",
        action="store_true",
        help="plot where runs did not converge (X = n, Y = e/n) instead of the 3D time view",
    )
    return parser.parse_args()


def load(path):
    """Read the runs CSV, converting the numeric columns."""
    with path.open(newline="") as handle:
        rows = list(csv.DictReader(handle))
    for row in rows:
        row["nodes"] = int(row["nodes"])
        row["e_per_n"] = float(row["e_per_n"])
        row["time_ms"] = float(row["time_ms"])
    return rows


def add_3d(fig, rows, classes, solvers):
    """One 3D trace per class x solver: X = n, Y = e/n, Z = time."""
    for cls in classes:
        for solver in solvers:
            points = [r for r in rows if r["class"] == cls and r["solver"] == solver]
            if not points:
                continue
            fig.add_trace(
                go.Scatter3d(
                    x=[p["nodes"] for p in points],
                    y=[p["e_per_n"] for p in points],
                    z=[p["time_ms"] for p in points],
                    mode="markers",
                    name=f"{cls}_{solver}",
                    marker={
                        "size": 5,
                        "color": CLASS_COLORS[cls],
                        "symbol": SOLVER_SYMBOLS[solver],
                        "opacity": 0.8,
                    },
                    hovertemplate=(
                        f"{cls} {solver}<br>n=%{{x}}<br>e/n=%{{y:.2f}}"
                        "<br>time %{z:.3f} ms<extra></extra>"
                    ),
                )
            )


def load_failures(path):
    """Read the failures CSV (empty when it does not exist)."""
    if not path.exists():
        return []
    with path.open(newline="") as handle:
        rows = list(csv.DictReader(handle))
    for row in rows:
        row["nodes"] = int(row["nodes"])
        row["e_per_n"] = float(row["e_per_n"])
    return rows


def convergence_figure(rows, failures):
    """X = n, Y = e/n; green circle = converged, red X = did not converge.

    One toggleable series per class x solver, matching the 3D view's names.
    """
    # The same circuit/solver is retried on repeats - show it once.
    seen = set()
    unique = []
    for failure in failures:
        key = (
            failure["class"],
            failure["nodes"],
            failure["edges"],
            failure["seed"],
            failure["solver"],
        )
        if key not in seen:
            seen.add(key)
            unique.append(failure)

    classes = [c for c in CLASS_ORDER if any(r["class"] == c for r in rows + unique)]
    solvers = [s for s in SOLVER_SYMBOLS if any(r["solver"] == s for r in rows + unique)]

    fig = go.Figure()
    for cls in classes:
        for solver in solvers:
            ok = [r for r in rows if r["class"] == cls and r["solver"] == solver]
            bad = [f for f in unique if f["class"] == cls and f["solver"] == solver]
            if not ok and not bad:
                continue
            points = [(p, True) for p in ok] + [(p, False) for p in bad]
            fig.add_trace(
                go.Scatter(
                    x=[p["nodes"] for p, _ in points],
                    y=[p["e_per_n"] for p, _ in points],
                    mode="markers",
                    name=f"{cls}_{solver}",
                    legendgroup=f"{cls}_{solver}",
                    marker={
                        "color": ["#2ca02c" if good else "#d62728" for _, good in points],
                        "symbol": ["circle" if good else "x" for _, good in points],
                        "size": [9 if good else 10 for _, good in points],
                        "opacity": 0.8,
                    },
                    customdata=[
                        f"{p['time_ms']:.3f} ms" if good else p["error"]
                        for p, good in points
                    ],
                    hovertemplate=(
                        f"{cls} {solver}<br>n=%{{x}}<br>e/n=%{{y:.2f}}"
                        "<br>%{customdata}<extra></extra>"
                    ),
                )
            )
    fig.update_layout(
        title=(
            "Monte Carlo benchmark - convergence map<br>"
            "<sup>X = n, Y = e/n; green circle = converged, "
            "red X = did not converge; toggle series in the legend</sup>"
        ),
        height=800,
        xaxis={"title": "n (nodes)", "type": "log"},
        yaxis={"title": "e/n"},
        legend={"orientation": "h", "y": 1.05},
    )
    return fig


def main():
    args = parse_args()
    rows = load(args.csv)
    if not rows:
        raise SystemExit(f"no runs in {args.csv}")

    if args.convergence:
        failures = load_failures(args.csv.with_name("failures.csv"))
        fig = convergence_figure(rows, failures)
        output = args.output or args.csv.with_name("convergence.html")
        output.parent.mkdir(parents=True, exist_ok=True)
        fig.write_html(output)
        print(f"written: {output}")
        return

    output = args.output or args.csv.with_name("benchmark.html")

    classes = [c for c in CLASS_ORDER if any(r["class"] == c for r in rows)]
    solvers = [s for s in SOLVER_SYMBOLS if any(r["solver"] == s for r in rows)]

    fig = go.Figure()
    add_3d(fig, rows, classes, solvers)
    fig.update_layout(
        title=(
            "Monte Carlo benchmark - splice vs splice-klu<br>"
            "<sup>X = n, Y = e/n, Z = time; "
            "circle = splice, square = splice-klu</sup>"
        ),
        height=900,
        scene={
            "xaxis": {"title": "n (nodes)"},
            "yaxis": {"title": "e/n"},
            "zaxis": {"title": "time [ms] (log)", "type": "log"},
            "camera": {"eye": {"x": 1.5, "y": 1.5, "z": 0.9}},
        },
        legend={"orientation": "h", "y": 1.05},
    )

    output.parent.mkdir(parents=True, exist_ok=True)
    fig.write_html(output)
    print(f"written: {output}")


if __name__ == "__main__":
    main()
