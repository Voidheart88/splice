#!/usr/bin/env python3
"""Plot a Monte Carlo benchmark run.

Reads the runs CSV written by the `monte_carlo_bench` test
(`SPLICE_MC_REPORT_DIR=reports/monte-carlo` appends to `runs.csv`) and renders
the runs in the (n, e/n, time) space: a 3D scatter (X = size, Y = density,
Z = time) and its 2D projection (X = size, Y = density, color = time).

Usage:
    python3 scripts/monte_carlo_plot.py [runs.csv] [-o benchmark.html]
"""
import argparse
import csv
import math
from pathlib import Path

import plotly.graph_objects as go
from plotly.subplots import make_subplots

CLASS_ORDER = ["linear", "nonlinear", "reactive"]
CLASS_COLORS = {"linear": "#1f77b4", "nonlinear": "#d62728", "reactive": "#2ca02c"}
SOLVER_SYMBOLS = {"splice": "circle", "splice-klu": "square"}


def parse_args():
    parser = argparse.ArgumentParser(description="Plot a Monte Carlo benchmark run")
    parser.add_argument(
        "csv", nargs="?", default="reports/monte-carlo/runs.csv", type=Path
    )
    parser.add_argument(
        "-o", "--output", type=Path, help="output HTML (default: next to the CSV)"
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
                ),
                row=1,
                col=1,
            )


def add_map(fig, rows, solvers):
    """The same runs projected: X = n, Y = e/n, color = log10(time)."""
    for solver in solvers:
        points = [r for r in rows if r["solver"] == solver]
        if not points:
            continue
        fig.add_trace(
            go.Scatter(
                x=[p["nodes"] for p in points],
                y=[p["e_per_n"] for p in points],
                mode="markers",
                name=solver,
                showlegend=False,
                marker={
                    "symbol": SOLVER_SYMBOLS[solver],
                    "size": 9,
                    "opacity": 0.85,
                    "coloraxis": "coloraxis",
                    "color": [math.log10(p["time_ms"]) for p in points],
                },
                customdata=[p["time_ms"] for p in points],
                hovertemplate=(
                    f"{solver}<br>n=%{{x}}<br>e/n=%{{y:.2f}}"
                    "<br>time %{customdata:.3f} ms<extra></extra>"
                ),
            ),
            row=2,
            col=1,
        )


def main():
    args = parse_args()
    rows = load(args.csv)
    if not rows:
        raise SystemExit(f"no runs in {args.csv}")
    output = args.output or args.csv.with_name("benchmark.html")

    classes = [c for c in CLASS_ORDER if any(r["class"] == c for r in rows)]
    solvers = [s for s in SOLVER_SYMBOLS if any(r["solver"] == s for r in rows)]

    fig = make_subplots(
        rows=2,
        cols=1,
        specs=[[{"type": "scene"}], [{"type": "xy"}]],
        subplot_titles=(
            "every run: X = n, Y = e/n, Z = time",
            "the same runs from above: X = n, Y = e/n, color = time",
        ),
        row_heights=[0.62, 0.38],
        vertical_spacing=0.05,
    )
    add_3d(fig, rows, classes, solvers)
    add_map(fig, rows, solvers)

    fig.update_scenes(
        xaxis_title="n (nodes)",
        yaxis_title="e/n",
        zaxis_title="time [ms] (log)",
        zaxis_type="log",
        camera={"eye": {"x": 1.5, "y": 1.5, "z": 0.9}},
    )
    fig.update_xaxes(type="log", title_text="n (nodes)", row=2, col=1)
    fig.update_yaxes(title_text="e/n", row=2, col=1)
    fig.update_layout(
        title=(
            "Monte Carlo benchmark - splice vs splice-klu<br>"
            "<sup>size and density drawn at random per circuit; "
            "circle = splice, square = splice-klu</sup>"
        ),
        height=1150,
        coloraxis={
            "colorscale": "Viridis",
            "colorbar": {
                "title": "time [ms]",
                "tickvals": [-1, 0, 1, 2, 3],
                "ticktext": ["0.1", "1", "10", "100", "1000"],
            },
        },
    )

    output.parent.mkdir(parents=True, exist_ok=True)
    fig.write_html(output)
    print(f"written: {output}")


if __name__ == "__main__":
    main()
