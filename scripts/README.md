# Scripts

Utility scripts for development, CI checks, benchmarks and simulator
comparisons. Every script is listed here; if a script is not listed or no
longer runs, fix or remove it (see "Keeping Documentation Actual" in
`doc/en/DOCUMENTATION_GUIDE.md`).

Status: `active` = used recently and known to work, `unverified` = not
exercised recently - check before relying on it. Last reviewed 2026-12-16.

| Script | Purpose | Status |
|---|---|---|
| `ci.py` | Local CI/quality gates: no for-loops, deep indentation, underscore-prefixed bindings, TODO/FIXME markers | active |
| `e12_ladder_bench.py` | Homogeneous RD ladder benchmark vs ngspice, E12 section counts 10..1M, best of 5, writes the SVG diagram to `reports/` | active |
| `ngspice_correctness.py` | Correctness suite vs ngspice as golden reference (OP + transient), compares node voltages; aligns ngspice defaults (27 C, rshunt) | active |
| `mutants_report.py` | Reports on cargo-mutants results and checks mutation-coverage docstrings (`check-docs`) | active |
| `plot_comparison.py` | Runtime/accuracy plots vs ngspice, writes SVG to `reports/` | unverified |
| `benchmark_performance.py` | Runs Splice and ngspice on test circuits, compares performance and accuracy | unverified |
| `compare_with_ngspice.py` | Direct performance comparison Splice vs ngspice | unverified |
| `ngspice_comparison_suite.py` | Resistor ladder scaling comparison (10..5000 nodes) | unverified |
| `compare_circuits.py` | Generates netlists in the exact format used by the comparison suite | unverified |
| `compare_circuits_extended.py` | Extended comparison suite including BJT (non-linear) circuits | unverified |
| `solver_comparison.py` | Compares solver backends (Faer, FaerSparse, Nalgebra, RSparse, Splice) on linear vs non-linear circuits | unverified |
| `performance_report.py` | Generates a performance report from benchmark results | unverified |
| `analyze_public_api.py` | Lists all public API items of the crate | unverified |
| `data_flow_analyzer.py` | Tracks the data-transformation flow through the codebase | unverified |
| `generate_callgraph.py` | Generates a call graph from the Rust sources | unverified |
| `reproduce_failure.py` | Replays a flaky-solver failure logged in `test-failures/` | unverified |
| `test_ngspice.ps1` | Smoke test for ngspice batch mode on Windows | unverified |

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
