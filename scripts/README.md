# Scripts

Utility scripts for development, CI checks, and simulator comparisons.

## ngspice correctness suite (golden-reference)

`scripts/ngspice_correctness.py` runs small SPICE circuits through both Splice and
ngspice and compares node voltages.

- Uses **ngspice as the golden reference** for correctness.
- Supports OP and transient cases.
- Exits non-zero on real mismatches (xfails are reported but do not fail the run).

Prereqs:
- `ngspice` on PATH (or set `NGSPICE=/path/to/ngspice`)
- Splice binary built (`cargo build --release`, or existing debug/release binary)

Examples:

```bash
python3 scripts/ngspice_correctness.py --list
python3 scripts/ngspice_correctness.py
python3 scripts/ngspice_correctness.py --case r_divider -v
```

Notes:
- The suite aligns defaults where needed (`.options temp=20 rshunt=1e9` for ngspice).
- Known behavior gaps can be marked `xfail` in `make_cases()` so they are visible but don't block.

## Other scripts

- `ci.py` - local CI/quality gates.
- `compare_with_ngspice.py` - performance comparison (Spice vs ngspice).
- `ngspice_comparison_suite.py` - scaling/perf ladder comparison.
- `compare_circuits.py` / `compare_circuits_extended.py` - circuit generation + perf runs.
- `plot_comparison.py` - runtime/accuracy plots (uses ngspice as reference).
- `mutants_report.py`, `analyze_public_api.py`, etc. - maintenance/analysis helpers.
