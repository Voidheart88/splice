#!/usr/bin/env python3
"""Plot a Monte Carlo benchmark run.

Reads the runs CSV written by the `monte_carlo_bench` test
(`SPLICE_MC_REPORT_DIR=reports/monte-carlo` appends to `runs.csv`) and renders
one panel per circuit class: x = circuit size (log), y = solve time (log),
marker color = density (e/n), marker shape = solver. Every recorded run is one
point, so the whole distribution of the Monte Carlo sampling is visible.

Usage:
    python3 scripts/monte_carlo_plot.py [runs.csv] [-o benchmark.html]
"""
import argparse
import csv
from pathlib import Path

import plotly.graph_objects as go
from plotly.subplots import make_subplots

CLASS_ORDER = ["linear", "nonlinear", "reactive"]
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


def main():
    args = parse_args()
    rows = load(args.csv)
    if not rows:
        raise SystemExit(f"no runs in {args.csv}")
    output = args.output or args.csv.with_name("benchmark.html")

    classes = [c for c in CLASS_ORDER if any(r["class"] == c for r in rows)]
    solvers = [s for s in SOLVER_SYMBOLS if any(r["solver"] == s for r in rows)]

    fig = make_subplots(
        rows=len(classes),
        cols=1,
        shared_xaxes=True,
        shared_yaxes=True,
        subplot_titles=classes,
        vertical_spacing=0.08,
    )

    for row, cls in enumerate(classes, start=1):
        for solver in solvers:
            points = [r for r in rows if r["class"] == cls and r["solver"] == solver]
            if not points:
                continue
            fig.add_trace(
                go.Scatter(
                    x=[p["nodes"] for p in points],
                    y=[p["time_ms"] for p in points],
                    mode="markers",
                    name=solver,
                    legendgroup=solver,
                    showlegend=row == 1,
                    marker={
                        "symbol": SOLVER_SYMBOLS[solver],
                        "size": 8,
                        "opacity": 0.75,
                        "coloraxis": "coloraxis",
                        "color": [p["e_per_n"] for p in points],
                    },
                    hovertemplate=(
                        f"{cls} {solver}<br>n=%{{x}}<br>e/n=%{{marker.color:.2f}}"
                        "<br>time %{y:.3f} ms<extra></extra>"
                    ),
                ),
                row=row,
                col=1,
            )

    fig.update_xaxes(type="log", title_text="n (nodes)", row=len(classes))
    fig.update_yaxes(type="log", title_text="solve time [ms] (log)")
    fig.update_layout(
        title=(
            "Monte Carlo benchmark - every recorded run<br>"
            "<sup>size and density drawn at random per circuit; "
            "color = density e/n, shape = solver</sup>"
        ),
        height=300 * len(classes) + 140,
        coloraxis={"colorscale": "Viridis", "colorbar": {"title": "e/n"}},
        legend={"orientation": "h", "y": 1.03},
    )

    output.parent.mkdir(parents=True, exist_ok=True)
    fig.write_html(output)
    print(f"written: {output}")


if __name__ == "__main__":
    main()
