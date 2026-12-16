# Homogeneous resistor-diode ladder benchmark: ngspice vs Splice.
#
# The ladder is homogeneous (R = 10 ohm, default diode everywhere) and the
# SECTION COUNTS follow the E12 series (10, 12, 15, 18, 22, 27, 33, 39, 47,
# 56, 68, 82 per decade) from 10 up to 1 000 000 sections. Both simulators
# run end-to-end (best of 5 runs per point); the diagram is SVG.
import subprocess, time, os, sys

SPLICE = r"C:\Users\Dominik Stolte\git\splice\target\release\splice.exe"
NGSPICE = r"C:\Program Files\ngspice\bin\ngspice_con.exe"
BASE = r"C:\Users\Dominik Stolte\git\splice\test"
REPORTS = r"C:\Users\Dominik Stolte\git\splice\reports"

E12 = [10, 12, 15, 18, 22, 27, 33, 39, 47, 56, 68, 82]
# E12 steps per decade, capped at one million sections (deduplicated:
# 10 x 100 000 is exactly 1 000 000).
SIZES = sorted({s for decade in (1, 10, 100, 1000, 10000, 100000)
                for v in E12 for s in (v * decade,) if s <= 1000000})

def gen_ladder(sections):
    """Yield (name, spice_line, ngspice_line) triples for one ladder."""
    yield "V1", "V1 0 N0 10", "V1 N0 0 10"
    for i in range(1, sections + 1):
        a, c = f"N{i-1}", f"N{i}"
        yield f"R{i}", f"R{i} {a} {c} 10", f"R{i} {a} {c} 10"
        yield f"D{i}", f"D{i} {c} 0 ", f"D{i} {c} 0 diode"

def write_netlists(sections):
    sp_path = os.path.join(BASE, f"e12-rd-ladder-{sections}.cir")
    ng_path = os.path.join(BASE, f"e12-rd-ladder-{sections}-ng.cir")
    with open(sp_path, "w") as sp, open(ng_path, "w") as ng:
        ng.write("* e12 rd-ladder benchmark\n.model diode D\n.options temp=20.0\n")
        for _, s_line, n_line in gen_ladder(sections):
            sp.write(s_line + "\n")
            ng.write(n_line + "\n")
        sp.write(".op\n")
        ng.write(".op\n.end\n")
    return sp_path, ng_path

def run(cmd, timeout):
    t0 = time.perf_counter()
    r = subprocess.run(cmd, stdin=subprocess.DEVNULL,
                       capture_output=True, text=True, timeout=timeout)
    return time.perf_counter() - t0, r.returncode, r.stdout, r.stderr

def run_best(cmd, reps, timeout):
    """Best (minimum) runtime over `reps` runs (output taken from the last)."""
    times = []
    out = None
    for _ in range(reps):
        dt, rc, out, err = run(cmd, timeout)
        if rc != 0:
            return None, rc, out, err
        times.append(dt)
    return min(times), 0, out, None

def node_voltage_splice(stdout, node):
    lines = [l for l in stdout.splitlines() if l.strip()]
    header, data = lines[0].split(","), lines[1].split(",")
    for name, val in zip(header, data):
        if name == f"V({node})":
            return float(val)
    return None

def node_voltage_ngspice(stdout, node):
    for l in stdout.splitlines():
        parts = l.split()
        if len(parts) == 2 and parts[0] == node:
            try:
                return float(parts[1])
            except ValueError:
                pass
    return None

results = []
REPS = 5
print(f"{'sections':>9} | {'ngspice':>9} | {'splice':>9} | ratio  | V(N2) check   (best of {REPS})")
print("-" * 78)
for n in SIZES:
    sp_path, ng_path = write_netlists(n)

    try:
        t_ng, rc_ng, out_ng, err_ng = run_best([NGSPICE, "-b", ng_path], REPS, timeout=3600)
        if rc_ng != 0:
            print(f"{n:>9} | ngspice FAILED: {err_ng[:120]}")
            continue
        v_ng = node_voltage_ngspice(out_ng, "n2")
    except subprocess.TimeoutExpired:
        print(f"{n:>9} | ngspice TIMEOUT")
        continue

    try:
        t_sp, rc_sp, out_sp, err_sp = run_best([SPLICE, "--solver", "splice", sp_path], REPS, timeout=3600)
        if rc_sp != 0:
            print(f"{n:>9} | splice FAILED: {err_sp[:120]}")
            continue
        v_sp = node_voltage_splice(out_sp, "N2")
    except subprocess.TimeoutExpired:
        print(f"{n:>9} | splice TIMEOUT (ngspice {t_ng:.3f}s)")
        continue

    ok = "?" if (v_ng is None or v_sp is None) else \
        ("match" if abs(v_ng - v_sp) < 1e-4 else f"ng={v_ng:.4f} sp={v_sp:.4f}")
    print(f"{n:>9} | {t_ng:8.3f}s | {t_sp:8.3f}s | {t_ng/t_sp:5.1f}x | {ok}")
    results.append((n, t_ng, t_sp))

    # Free disk: the netlists are regenerable and the E12 size set reaches
    # a million sections (tens of GB if all kept).
    os.remove(sp_path)
    os.remove(ng_path)

# Diagram: log-log runtime comparison + speedup panel.
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

ns = [r[0] for r in results]
t_ngs = [r[1] * 1000 for r in results]
t_sps = [r[2] * 1000 for r in results]
ratios = [r[1] / r[2] for r in results]

fig, (ax1, ax2) = plt.subplots(2, 1, figsize=(9, 8), sharex=True,
                               gridspec_kw={"height_ratios": [3, 1]})
ax1.loglog(ns, t_ngs, "o-", color="#d62728", label="ngspice 45 (SPARSE 1.3)")
ax1.loglog(ns, t_sps, "s-", color="#1f77b4", label="Splice (SpliceSolver, sparse LU)")
for n, t in zip(ns, t_sps):
    ax1.annotate(f"{t:.0f} ms", (n, t), textcoords="offset points",
                 xytext=(0, -14), fontsize=8, color="#1f77b4", ha="center")
for n, t in zip(ns, t_ngs):
    ax1.annotate(f"{t:.0f} ms", (n, t), textcoords="offset points",
                 xytext=(0, 8), fontsize=8, color="#d62728", ha="center")
ax1.set_ylabel("end-to-end runtime [ms]")
ax1.set_title("Homogeneous RD ladder (R = 10 ohm, default diode), sizes at E12 steps\n"
              "10 - 1 000 000 sections, operating point, release builds, best of 5")
ax1.legend()
ax1.grid(True, which="both", alpha=0.3)

ax2.semilogx(ns, ratios, "D-", color="#2ca02c")
ax2.axhline(1.0, color="gray", linestyle="--", linewidth=1)
ax2.fill_between(ns, 0, ratios, where=[r >= 1 for r in ratios],
                 color="#2ca02c", alpha=0.15)
ax2.set_xlabel("ladder sections (R + D per section)")
ax2.set_ylabel("ngspice / splice")
ax2.set_ylim(bottom=0)
ax2.grid(True, which="both", alpha=0.3)
ax2.annotate("splice faster", (ns[1], max(ratios) * 0.92),
             color="#2ca02c", fontsize=9)
ax2.annotate("ngspice faster", (ns[1], 0.85 if min(ratios) < 0.9 else 0.92),
             color="#d62728", fontsize=9)

fig.tight_layout()
# SVG only: vector output stays readable/searchable as text (PNG is not).
out_path = os.path.join(REPORTS, "e12-rd-ladder-benchmark.svg")
fig.savefig(out_path)
print(f"\ndiagram written: {out_path}")
