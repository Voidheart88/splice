# Scripts

Utility scripts for development, CI checks, benchmarks and simulator
comparisons. Every script is listed here; if a script is not listed or no
longer runs, fix or remove it (see the lifecycle rules in
`docs/notes/README.md`).

Status: `active` = used recently and known to work, `unverified` = not
exercised recently - check before relying on it. Last reviewed 2026-12-16.

| Script | Purpose | Status |
|---|---|---|
| `ci.py` | Local CI/quality gates: no for-loops, deep indentation, underscore-prefixed bindings, TODO/FIXME markers, inline `mod tests` outside test files | active |
| `spice_common/` | Shared helpers for the comparison scripts: binary discovery (splice/ngspice), timed subprocess runs, Splice CSV / ngspice table parsing | active |
| `e12_ladder_bench.py` | Homogeneous RD ladder benchmark vs ngspice, E12 section counts 10..1M, best of 5, writes the SVG diagram to `reports/` | active |
| `monte_carlo_plot.py` | Renders the Monte Carlo solver benchmark (`runs.csv` from `SPLICE_MC_REPORT_DIR`): 3D (n, e/n, time) view by default, or `--convergence` for the X/Y map with green/red convergence coding; HTML to `reports/` | active |
| `ngspice_correctness.py` | Correctness suite vs ngspice as golden reference (OP + transient), compares node voltages; aligns ngspice defaults (27 C, rshunt) | active |
| `mos_ngspice_compare.py` | MOS accuracy vs ngspice per corpus deck and analysis (OP/DC/AC/TRAN), tolerance 1e-3 relative + 1e-6 absolute; needs a built binary and ngspice | active |
| `vendor_ngspice_reference.py` | Vendor-model validation: generates committed ngspice `.ref` files per vendor deck/analysis and verifies Splice against them (`--verify`, no ngspice needed); deviations recorded as `known_deviation` bounds | active |
| `mutants_report.py` | Reports on cargo-mutants results; `check-docs` verifies every allowlist entry has a reason, `check-thresholds` enforces per-module score floors against an outcomes file | active |
| `mutants_batch.py` | Runs cargo-mutants in small scoped batches: one module set at a time, capped jobs, per-batch output under `mutants.out/` for stop-and-resume on slow machines | active |
| `plot_comparison.py` | Runtime/accuracy plots vs ngspice, writes SVG to `reports/` | unverified |
| `benchmark_performance.py` | Runs Splice and ngspice on test circuits, compares performance and accuracy | unverified |
| `compare_with_ngspice.py` | Direct performance comparison Splice vs ngspice | unverified |
| `compare_circuits_extended.py` | Extended comparison suite including BJT (non-linear) circuits | unverified |
| `solver_comparison.py` | Compares solver backends (Splice, Faer, FaerSparse, Nalgebra, RSparse) on linear vs non-linear circuits | unverified |
| `performance_report.py` | Generates a performance report from benchmark results | unverified |
| `analyze_public_api.py` | Lists all public API items of the crate | unverified |
| `data_flow_analyzer.py` | Tracks the data-transformation flow through the codebase | unverified |
| `generate_callgraph.py` | Generates a call graph from the Rust sources | unverified |

## ngspice correctness suite (golden-reference)

`scripts/ngspice_correctness.py` runs small SPICE circuits through both Splice and
ngspice and compares node voltages.

- Uses **ngspice as the golden reference** for correctness.
- Supports OP and transient cases.
- Exits non-zero on real mismatches (xfails are reported but do not fail the run).

Prereqs:
- `ngspice` on PATH (or set `NGSPICE=/path/to/ngspice`; on Windows use
  `ngspice_con.exe`, the GUI build hangs under redirection)
- Splice binary built (`cargo build --release`, or existing debug/release binary)

Examples:

```bash
python3 scripts/ngspice_correctness.py --list
python3 scripts/ngspice_correctness.py
python3 scripts/ngspice_correctness.py --case r_divider -v
```

Notes:
- The suite aligns defaults where needed (`.options temp=27 rshunt=1e9` for ngspice).
- Known behavior gaps can be marked `xfail` in `make_cases()` so they are visible but don't block.
