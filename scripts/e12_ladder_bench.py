# Homogeneous resistor-diode ladder benchmark: ngspice vs Splice.
#
# The ladder is homogeneous (R = 10 ohm, default diode everywhere) and the
# SECTION COUNTS follow the E12 series (10, 12, 15, 18, 22, 27, 33, 39, 47,
# 56, 68, 82 per decade) from 10 up to 1 000 000 sections. Both simulators
# run end-to-end (best of 5 runs per point); the diagram is SVG.
#
# Binaries are found relative to the repository root and can be overridden:
#   SPLICE_BIN=target/debug/splice NGSPICE_BIN=ngspice E12_MAX_SECTIONS=1000 python3 scripts/e12_ladder_bench.py
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BASE = ROOT / "test"
REPORTS = ROOT / "reports"

_BIN_SUFFIX = ".exe" if os.name == "nt" else ""
SPLICE = os.environ.get("SPLICE_BIN", str(ROOT / "target" / "release" / f"splice{_BIN_SUFFIX}"))
NGSPICE = os.environ.get("NGSPICE_BIN") or shutil.which("ngspice_con") or shutil.which("ngspice")

E12 = [10, 12, 15, 18, 22, 27, 33, 39, 47, 56, 68, 82]
# Lower/upper caps for smoke runs or partial tables; the defaults cover
# the full range.
MIN_SECTIONS = int(os.environ.get("E12_MIN_SECTIONS", "0"))
MAX_SECTIONS = int(os.environ.get("E12_MAX_SECTIONS", "100_000"))
# E12 steps per decade, capped at one million sections (deduplicated:
# 10 x 100 000 is exactly 1 000 000).
SIZES = [
    s
    for s in sorted({v * decade for decade in (1, 10, 100, 1000, 10000, 100000) for v in E12})
    if MIN_SECTIONS <= s <= MAX_SECTIONS
]


def gen_ladder(sections):
    """Yield (name, spice_line, ngspice_line) triples for one ladder."""
    yield "V1", "V1 0 N0 10", "V1 N0 0 10"
    for i in range(1, sections + 1):
        a, c = f"N{i - 1}", f"N{i}"
        yield f"R{i}", f"R{i} {a} {c} 10", f"R{i} {a} {c} 10"
        yield f"D{i}", f"D{i} {c} 0 ", f"D{i} {c} 0 diode"


def write_netlists(sections):
    sp_path = BASE / f"e12-rd-ladder-{sections}.cir"
    ng_path = BASE / f"e12-rd-ladder-{sections}-ng.cir"
    with sp_path.open("w") as sp, ng_path.open("w") as ng:
        ng.write("* e12 rd-ladder benchmark\n.model diode D\n")
        for _, s_line, n_line in gen_ladder(sections):
            sp.write(s_line + "\n")
            ng.write(n_line + "\n")
        sp.write(".op\n")
        ng.write(".op\n.end\n")
    return sp_path, ng_path


def run(cmd, timeout):
    t0 = time.perf_counter()
    r = subprocess.run(
        cmd, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=timeout
    )
    return time.perf_counter() - t0, r.returncode, r.stdout, r.stderr


def run_best(cmd, reps, timeout):
    """Best and worst runtime over `reps` runs (output taken from the last)."""
    times = []
    out = None
    for _ in range(reps):
        dt, rc, out, err = run(cmd, timeout)
        if rc != 0:
            return None, None, rc, out, err
        times.append(dt)
    return min(times), max(times), 0, out, None


def node_voltage_splice(stdout, node):
    lines = [line for line in stdout.splitlines() if line.strip()]
    if len(lines) < 2:
        return None
    header, data = lines[0].split(","), lines[1].split(",")
    for name, val in zip(header, data):
        if name == f"V({node})":
            return float(val)
    return None


def node_voltage_ngspice(stdout, node):
    for line in stdout.splitlines():
        parts = line.split()
        if len(parts) == 2 and parts[0] == node:
            try:
                return float(parts[1])
            except ValueError:
                pass
    return None


def check_binaries():
    if not Path(SPLICE).is_file():
        sys.exit(f"splice binary not found: {SPLICE}\nBuild it with: cargo build --release")
    if NGSPICE is None:
        sys.exit("ngspice not found: install it or set NGSPICE_BIN")


def benchmark():
    results = []
    reps = 5
    print(f"{'sections':>9} | {'ngspice':>9} | {'splice':>9} | ratio  | V(N2) check   (best of {reps})")
    print("-" * 78)

    for n in SIZES:
        sp_path, ng_path = write_netlists(n)
        try:
            try:
                t_ng, t_ng_max, rc_ng, out_ng, err_ng = run_best(
                    [NGSPICE, "-b", str(ng_path)], reps, timeout=3600
                )
            except subprocess.TimeoutExpired:
                print(f"{n:>9} | ngspice TIMEOUT")
                continue
            if rc_ng != 0:
                print(f"{n:>9} | ngspice FAILED: {err_ng[:120]}")
                continue
            v_ng = node_voltage_ngspice(out_ng, "n2")

            try:
                t_sp, t_sp_max, rc_sp, out_sp, err_sp = run_best(
                    [SPLICE, "--solver", "splice", str(sp_path)], reps, timeout=3600
                )
            except subprocess.TimeoutExpired:
                print(f"{n:>9} | splice TIMEOUT (ngspice {t_ng:.3f}s)")
                continue
            if rc_sp != 0:
                print(f"{n:>9} | splice FAILED: {err_sp[:120]}")
                continue
            v_sp = node_voltage_splice(out_sp, "N2")

            ok = (
                "?"
                if (v_ng is None or v_sp is None)
                else ("match" if abs(v_ng - v_sp) < 1e-4 else f"ng={v_ng:.4f} sp={v_sp:.4f}")
            )
            print(f"{n:>9} | {t_ng:8.3f}s | {t_sp:8.3f}s | {t_ng / t_sp:5.1f}x | {ok}")
            results.append((n, t_ng, t_sp, t_ng_max, t_sp_max))
        finally:
            # Free disk: the netlists are regenerable and the E12 size set
            # reaches a million sections (tens of GB if all kept).
            sp_path.unlink(missing_ok=True)
            ng_path.unlink(missing_ok=True)

    return results


def plot(results):
    try:
        import matplotlib
    except ImportError:
        print("matplotlib not installed - skipping the diagram")
        return

    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    REPORTS.mkdir(parents=True, exist_ok=True)
    ns = [r[0] for r in results]
    t_ngs = [r[1] * 1000 for r in results]
    t_sps = [r[2] * 1000 for r in results]
    ng_spread = [(r[3] - r[1]) * 1000 for r in results]
    sp_spread = [(r[4] - r[2]) * 1000 for r in results]
    zero = [0.0] * len(results)
    ratios = [r[1] / r[2] for r in results]

    fig, (ax1, ax2) = plt.subplots(
        2, 1, figsize=(9, 8), sharex=True, gridspec_kw={"height_ratios": [3, 1]}
    )
    # Range bars: the line is the best of the repetitions, the bar reaches
    # the worst one (asymmetric: only upwards from the minimum).
    ax1.errorbar(
        ns,
        t_ngs,
        yerr=[zero, ng_spread],
        fmt="o-",
        color="#d62728",
        label="ngspice 45 (SPARSE 1.3)",
        capsize=2,
        elinewidth=1,
    )
    ax1.errorbar(
        ns,
        t_sps,
        yerr=[zero, sp_spread],
        fmt="s-",
        color="#1f77b4",
        label="Splice (SpliceSolver, sparse LU)",
        capsize=2,
        elinewidth=1,
    )
    for n, t in zip(ns, t_sps):
        ax1.annotate(
            f"{t:.0f} ms",
            (n, t),
            textcoords="offset points",
            xytext=(0, -14),
            fontsize=8,
            color="#1f77b4",
            ha="center",
        )
    for n, t in zip(ns, t_ngs):
        ax1.annotate(
            f"{t:.0f} ms",
            (n, t),
            textcoords="offset points",
            xytext=(0, 8),
            fontsize=8,
            color="#d62728",
            ha="center",
        )
    ax1.set_ylabel("end-to-end runtime [ms]")
    ax1.set_title("Performance Benchmark, splice vs ngspice")
    ax1.legend()
    ax1.grid(True, which="both", alpha=0.3)

    ax2.semilogx(ns, ratios, "D-", color="#2ca02c")
    ax2.axhline(1.0, color="gray", linestyle="--", linewidth=1)
    ax2.fill_between(
        ns, 0, ratios, where=[r >= 1 for r in ratios], color="#2ca02c", alpha=0.15
    )
    ax2.set_xlabel("ladder sections (R + D per section)")
    ax2.set_ylabel("ngspice / splice")
    ax2.set_ylim(bottom=0)
    ax2.grid(True, which="both", alpha=0.3)
    ax2.annotate("splice faster", (ns[1], max(ratios) * 0.92), color="#2ca02c", fontsize=9)
    ax2.annotate(
        "ngspice faster",
        (ns[1], 0.85 if min(ratios) < 0.9 else 0.92),
        color="#d62728",
        fontsize=9,
    )

    fig.tight_layout()
    # SVG only: vector output stays readable/searchable as text (PNG is not).
    out_path = REPORTS / "e12-rd-ladder-benchmark.svg"
    fig.savefig(out_path)
    print(f"\ndiagram written: {out_path}")


def main():
    if not SIZES:
        sys.exit("no benchmark sizes selected")
    check_binaries()
    results = benchmark()
    if len(results) < 2:
        sys.exit("fewer than two benchmark points completed - not enough to plot")
    plot(results)


if __name__ == "__main__":
    main()
