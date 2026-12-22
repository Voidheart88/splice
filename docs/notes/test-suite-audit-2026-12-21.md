# Test Suite Audit (2026-12-21)

**Status:** active - Phase 0 of `test-suite-goal-plan-2026-12-21.md`
**Baseline:** HEAD `1f3d335`, v0.8.0, cargo-mutants 27.1.0, cargo-llvm-cov 0.9.3

## Numbers

| Metric | Value | How |
|---|---|---|
| Test functions | 948 unit + 1 integration (`tests/mcp_server.rs`) + 11 doc | `grep -rE '^\s*#\[(tokio::)?test\]' src tests --include='*.rs' \| wc -l` |
| Assertions | 2139 `assert*` calls | same grep with `^\s*assert` |
| Ignored tests | 10: 4 perf, 3 manual bench/batch, 1 ngspice-needed, 1 known-bug batch, 1 BJT limit cycle | `grep -rhE '#\[ignore' src tests --include='*.rs'` |
| Mutation score | **67.5%** (1788 caught / 862 missed / 740 unviable / 2 timeout) | cargo-mutants run 2026-12-07/08 at `af9a758` - stale, re-measured per module |
| Line coverage | **80.87%** (16452 lines, 3148 missed) | `cargo llvm-cov` run 2026-12-21 on HEAD, all 947 tests passing |
| Function coverage | 81.89% (2385 functions, 432 missed) | same run |
| Region coverage | 77.94% (18238 regions, 4023 missed) | same run |

## Smell inventory

### 1. Always-pass tests (can never fail)

`src/solver/tests/error_cases.rs` - 18 tests, 2 assertions. The shared helpers
accept *every* outcome: a singular matrix may return `Ok` (even a finite
solution), `MatrixNonInvertible`, or non-finite values, and all count as
success. `test_singular_matrix::<SolverT>().expect("values")` therefore only
fails if the helper panics. This is the clearest "tests for tests sake"
cluster.

### 2. Parser smoke tests without structural assertions

`src/frontends/tests/pest_parser_tests.rs` - 28 tests, 0 assertions. Each test
only proves the pest grammar accepts the input (`.expect("unsuccessful parse")`)
and never inspects the parse tree; `process_gain` merely `println!`s it. They
can catch grammar regressions but verify nothing about parse correctness.

### 3. Weak assertions

- 30 `assert!(... .is_ok())` occurrences at line level, but per-test analysis
  narrows this: **18 tests have `is_ok()` as their only assertion** (8 in
  `src/tests/frontends_coverage.rs`, 3 in `src/tests/lib_coverage.rs`, plus
  `api_coverage`, `cli_coverage`, `backend_trait`, `plot/tests`,
  `sim/tests/assembly` x2, `sim/tests/op`). Most flagged lines elsewhere are
  followed by real assertions (e.g. `backend_trait` tests check the written
  file's existence and content).
- 7 files with fewer assertions than tests. Besides the two above, all five
  remaining are single-test files that are `#[ignore]`d manual/perf tests
  (`monte_carlo_bench.rs`, `monte_carlo_generate.rs`,
  `solver_stability_analysis.rs`, `splice_klu_bench.rs`, `ngspice_compare.rs`).

### 4. Not smells

- No bare `#[ignore]`: 9 of 10 carry an actionable reason; the tenth is a
  known-bug batch documented in its module.
- No `prop_assert` usage even though `proptest` is a dev-dependency - a
  possible opportunity, not a defect.

## Reproduction

```bash
# test / assertion / ignore counts and per-file table
python3 - <<'EOF'
import re, pathlib
for p in sorted(pathlib.Path('src').rglob('*.rs')):
    t = p.read_text(errors='ignore')
    ntest = len(re.findall(r'#\[(?:tokio::)?test\]', t))
    if not ntest:
        continue
    nassert = len(re.findall(r'\b(?:assert|assert_eq|assert_ne|assert_approx|assert_float|assert_relative|debug_assert)', t))
    nisok = len(re.findall(r'assert!\([^)]*\.is_ok\(\)', t))
    print(f"{ntest:4} tests {nassert:5} asserts {nisok:3} is_ok  {p}")
EOF

# coverage
cargo llvm-cov --no-report --ignore-run-fail && cargo llvm-cov report --summary-only

# mutation baseline for one module (stale full-run data: mutants-triage.md)
cargo mutants -f src/frontends/kicad.rs -j 8
```

## Tagging sweep (2026-12-22)

Every `#[test]` now carries `// Tags: [<Category>,<DomainOrScope>,<RiskOrSignal>]`
plus a `**Characterization**` bullet in its doc block: 1057 tag lines across
106 files (contract 833, invariant 101, regression 44, tautology 39,
resource 18, mirror 15, integration 4).

Clusters worth acting on:

- `sim/tests/options.rs`: 11 of 25 tests are tautologies - the ideal voltage
  source pins the node, so GMin/RShunt/integration options are never observed.
- `models/tests/dispatch_coverage.rs`: ~35 tests only check `Some`/non-empty
  from dispatch, not values - a deleted arm is caught, a wrong stamp is not.
- `sim/tests/initial_guess.rs`: all 7 tests mirror the heuristic constants
  (and some doc claims contradict the assertions).
- `tests/cli_coverage.rs` + `tests/api_coverage.rs`: ~20 tautologies that
  accept Ok or Err, or assert nothing.
- `solver/tests/{nalgebra,rsparse}.rs`: `solve_no_solution`-style tests use an
  inverted oracle (`should_panic` with a panic only on Err).
- Kill tests written for the mutation campaign are mirror-style where they
  recompute expectations with production helpers
  (`mos0/nonlinear/tests.rs`, `sim/ac/tests.rs`).

## Findings that feed the plan

- The suite is large but its mutation score (67.5%) says about one third of
  injected bugs survive; the triage in `mutants-triage.md` already classifies
  all 862 survivors by priority.
- The two worst clusters (`error_cases.rs`, `pest_parser_tests.rs`) are exactly
  the kind of tests that inflate the count without adding kill power.
- Exclusions for bench/profiling/CLI/network code are now applied in
  `.cargo/mutants.toml` with reasons (Phase 1).

## Coverage gaps (from the 2026-12-21 llvm-cov run, worst files)

- 0%: every `models/*/serde.rs`, several `models/*/spice.rs`
  (`isource_pulse`, `isource_sine`, `isource_step`, `summer`, `integrator`),
  `network/mod.rs`.
- < 70%: `sim/autotune.rs` (46%), `models/model_kind.rs` (38%),
  `models/vsource_sine/constant.rs` (40%), `models/vsource_step/constant.rs`
  (50%), `models/switch/mod.rs` (62%), `models/jfet/mod.rs` (66%),
  `models/mosfet/mos0/reactive.rs` (67%), `solver/nalgebra.rs` (70%),
  `models/isource_sine/constant.rs` (57%).
- The serde/spice clusters are cheap wins: they are pure conversion code with
  no test at all.

## Tooling findings

- **cargo-mutants is blind to the core modules.** `cargo mutants --list`
  enumerated only **318** mutants (backends, mcp, api), and
  `cargo mutants -f src/models/diode/mod.rs` listed **0**: the modules
  `frontends`, `models`, `sim`, `solver`, `spot` were declared inside the
  `bench_visible_module!` macro (`src/lib.rs`), which cargo-mutants' source
  walker cannot see. Introduced by `7e09ef2` (2026-12-16, "shrink the public
  surface"), i.e. after the Dec-8 baseline - so any new mutation run silently
  measured only the periphery. **Fixed 2026-12-21**: the modules are declared
  once as `pub(crate) mod`, and the benchmark binaries reach them through
  `bench_prelude` re-exports (gated by `bench-internals`). Verified:
  `cargo mutants --list` now yields **5841 unique mutants** (0 duplicates),
  and `-f src/models/diode/mod.rs` yields 294.
- **The mutation ratchet was not enforced.** `scripts/mutants_report.py` had
  `DEFAULT_ALLOWLIST = notes/mutation-allowlist.txt` (does not exist; the file
  is `docs/notes/mutation-allowlist.txt`) and `load_allowlist` silently
  returned an empty set for a missing file, so `check-docs` ignored the
  allowlist. Fixed 2026-12-21 (path corrected, missing file is now an error).
  Stale references in the same script were cleaned (`docs/docs/notes/...`,
  `combined_inductors` -> `coupled_inductors`).
- `check-docs` reads `mutants.out/outcomes.json` by default - a generated,
  gitignored artifact. After cleanup there is none; regenerate with
  `cargo mutants --list --json > /tmp/opencode/mutants-list.json` and pass
  `--list-json`.
