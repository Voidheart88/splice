#!/usr/bin/env python3
"""Plot a Monte Carlo benchmark run.

Reads the runs CSV written by the `monte_carlo_bench` test
(`SPLICE_MC_REPORT_DIR=reports/monte-carlo` produces `runs.csv`) and renders
small multiples: one row per circuit class, one column per density (e/n),
x = circuit size, y = solve time (log), one series per solver - every recorded
run as a dot, plus a line through the per-size mean.

Usage:
    python3 scripts/monte_carlo_plot.py [runs.csv] [-o benchmark.html]
"""
import argparse
import csv
from collections import defaultdict
from pathlib import Path

import plotly.graph_objects as go
from plotly.subplots import make_subplots

CLASS_ORDER = ["linear", "nonlinear", "reactive"]
SOLVER_COLORS = {"splice": "#1f77b4", "splice-klu": "#ff7f0e"}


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


def add_panel(fig, points, cls, density, solver, row, col):
    """Add one solver's runs and its mean line to one panel."""
    color = SOLVER_COLORS[solver]
    fig.add_trace(
        go.Scatter(
            x=[p["nodes"] for p in points],
            y=[p["time_ms"] for p in points],
            mode="markers",
            name=solver,
            legendgroup=solver,
            marker={"color": color, "size": 6, "opacity": 0.45},
            hovertemplate=(
                f"{cls} e/n={density:g}<br>n=%{{x}}<br>{solver} %{{y:.3f}} ms<extra></extra>"
            ),
        ),
        row=row,
        col=col,
    )
    by_size = defaultdict(list)
    for point in points:
        by_size[point["nodes"]].append(point["time_ms"])
    sizes = sorted(by_size)
    fig.add_trace(
        go.Scatter(
            x=sizes,
            y=[sum(by_size[n]) / len(by_size[n]) for n in sizes],
            mode="lines+markers",
            name=solver,
            legendgroup=solver,
            showlegend=False,
            line={"color": color},
            marker={"size": 7},
            hoverinfo="skip",
        ),
        row=row,
        col=col,
    )


def main():
    args = parse_args()
    rows = load(args.csv)
    if not rows:
        raise SystemExit(f"no runs in {args.csv}")
    output = args.output or args.csv.with_name("benchmark.html")

    classes = [c for c in CLASS_ORDER if any(r["class"] == c for r in rows)]
    densities = sorted({r["e_per_n"] for r in rows})
    solvers = [s for s in SOLVER_COLORS if any(r["solver"] == s for r in rows)]

    fig = make_subplots(
        rows=len(classes),
        cols=len(densities),
        shared_xaxes=True,
        shared_yaxes=True,
        subplot_titles=[f"{c} - e/n={d:g}" for c in classes for d in densities],
        vertical_spacing=0.06,
        horizontal_spacing=0.04,
    )

    for row, cls in enumerate(classes, start=1):
        for col, density in enumerate(densities, start=1):
            for solver in solvers:
                points = [
                    r
                    for r in rows
                    if r["class"] == cls
                    and r["e_per_n"] == density
                    and r["solver"] == solver
                ]
                if points:
                    add_panel(fig, points, cls, density, solver, row, col)
            if row == 1:
                fig.update_xaxes(title_text=f"e/n = {density:g}", row=row, col=col)

    fig.update_xaxes(title_text="n (nodes)", row=len(classes))
    fig.update_yaxes(type="log", title_text="solve time [ms] (log)", col=1)
    fig.update_layout(
        title=(
            "Monte Carlo benchmark - every recorded solve time<br>"
            "<sup>dots = individual runs, lines = mean per circuit size; "
            "lower is faster</sup>"
        ),
        height=270 * len(classes) + 140,
        legend={"orientation": "h", "y": 1.04},
    )

    output.parent.mkdir(parents=True, exist_ok=True)
    fig.write_html(output)
    print(f"written: {output}")


if __name__ == "__main__":
    main()
