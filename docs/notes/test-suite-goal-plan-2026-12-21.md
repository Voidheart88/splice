# Test Suite Goal Plan (2026-12-21)

**Status:** active
**Baseline:** HEAD `1f3d335`, v0.8.0

## Goal

Every test in the suite must fail when the behavior it covers breaks. The
suite's strength is measured by **mutation score** and **line coverage**,
recorded here, and ratcheted in CI - test count is not a metric.

## Baseline

| Metric | Value | Source |
|---|---|---|
| Tests | 948 unit + 1 integration + 11 doc, 10 ignored | `grep` count, 2026-12-21 |
| Mutation score | **67.5%** (1788 caught / 862 missed / 740 unviable / 2 timeout) | cargo-mutants 27.1.0 run at `af9a758`, 2026-12-07/08 - stale, re-measured per module |
| Survivor triage | 862 mutants bucketed P0-P3 | `mutants-triage.md` |
| Allowlist | 8 lines | `mutation-allowlist.txt` |
| Ignored tests | 10, 9 with a reason (perf/manual), 1 known BJT bug | `grep '#\[ignore'` |
| Known smells | 28 no-assert tests (`src/frontends/tests/pest_parser_tests.rs`), 18 always-pass tests (`src/solver/tests/error_cases.rs`), 30 `is_ok()`-only asserts, 7 files with asserts < tests | static audit, 2026-12-21 |

Line coverage: to be recorded when the first `cargo llvm-cov` run completes.

## Definitions

- **Mutation score** = caught / (caught + missed). Unviable mutants and
  timeouts are not scored.
- **Kill test**: fails on the mutant, passes on the original code, and carries
  the `**Mutation coverage**` docstring (see the testing-and-mutants skill).
- **Equivalent mutant**: no observable behavior change; allowlisted with a
  written reason, never silently excluded.
- **Tier gates**: `sim/` + `solver/` >= 85%, `models/` + `frontends/` +
  `backends/` >= 80%, API/CLI glue >= 70%; no file below 60% without an
  allowlist entry.

## Decisions (2026-12-21)

- Overall mutation-score target: **80%** (up from 67.5%).
- **No upfront full mutation run** (~5h): each module is measured when its
  batch starts, and the number is appended to this note.
- Exclusions follow the triage P0 list (bench helpers, profiling, `main.rs`,
  network) and are written into `.cargo/mutants.toml` with reasons.

## Phases

### Phase 0 - Baseline per module (measurement only)

- For each module batch: `cargo mutants -f <file> -j 8`, record score here.
- `cargo llvm-cov` per-file table once the first run completes.
- No code changes in this phase.

**Done when:** the first module's baseline is recorded with the exact command.

### Phase 1 - Triage and exclusion policy

- Apply the P0 exclusions in `.cargo/mutants.toml`, each with a reason.
- Bucket every survivor: *real gap -> kill test*, *dead code -> delete*,
  *equivalent mutant -> allowlist*.

**Done when:** 0 unclassified survivors; the allowlist holds only documented
equivalent mutants.

### Phase 2 - Kill tests, highest value first

Order: KiCad parser (92) -> AC extraction (65) -> Newton/sim core (69) ->
solver numerics (76) -> device models (mos0 40, coupled inductors 38, diode 35,
capacitor 29, BJT 28) -> sources (59) -> plot backend (71, lowest priority).

**Done when:** the tier gates above are met and each closed batch is verified
with `cargo mutants -f <file> --iterate`.

### Phase 3 - Test hygiene

- `pest_parser_tests.rs`: assert parse-tree structure or fold into the real
  SPICE tests (delete the `println!` "test").
- `error_cases.rs`: assert the documented per-solver behavior instead of
  accepting any outcome.
- Review the 30 `is_ok()` asserts and the 7 files with asserts < tests;
  remove duplicates.

**Done when:** 0 always-pass tests; every no-assert test has a documented
smoke purpose; every `#[ignore]` has a reason; `cargo test` stays under
2 minutes.

### Phase 4 - CI ratchet

- Wire per-module thresholds and the allowlist into the
  `scripts/mutants_report.py` checks.

**Done when:** a change dropping a module below its threshold fails CI, and
growing the allowlist without a documented equivalent mutant fails the docs
check.

## Progress log

- **2026-12-21** - Phase 0/1 foundation: coverage baseline recorded (80.87%
  lines; see `test-suite-audit-2026-12-21.md`), P0 exclusions applied,
  cargo-mutants visibility fixed (318 -> 5841 unique mutants). Phase 3:
  `solver/tests/error_cases.rs` rewritten from 18 always-pass tests to 12
  tests with real assertions (found the RSparse empty-complex-pattern
  limitation, tracked in `todo.md`); `frontends/tests/pest_parser_tests.rs`
  rewritten from 28 no-assert smoke tests to structural rule assertions.
  KiCad mutation batch running.

- **2026-12-21 (KiCad batch, first run 194 mutants: 91 caught / 84 missed /
  19 unviable = 52%)** - the survivors exposed **three real production bugs**
  that the existing end-to-end tests could not see: `extract_pin` looked up
  the rule `net` but the grammar emits `net_pin` (component pin -> net
  mapping never worked); label `shape` was always "passive" because the
  grammar's alternatives were anonymous literals (now a `shape_value` rule);
  `parse_no_connect_pin` looked for `comp_ref`/`pin` rules that
  `no_connect_pin` never produces (no-connect markers were never
  recognized). All three fixed; 27 unit tests added in
  `src/frontends/kicad/tests.rs`; per-file mutation batches re-run to close
  the survivors.

- **2026-12-21 (ratchet)** - `scripts/mutants_report.py check-thresholds`
  added: per-module mutation-score floors from
  `docs/notes/mutation-thresholds.txt` (tier gates 85/80/70 + overall 80),
  failing on both a below-floor score and a scope with no mutants recorded
  (guards against source-walk blindness). Verified with crafted outcomes:
  fail path exit 1 (`src/sim/: 75.0% < 85%`, missing scopes), pass path
  exit 0. It needs `mutants.out/outcomes.json` from a real run; wiring it
  into `just check` requires editing the protected `justfile`, so that step
  is left as a documented follow-up.

- **2026-12-22 (disk)** - the first `src/sim` batch aborted with "No space
  left on device": `/tmp` is a 16G tmpfs and cargo-mutants builds the whole
  project inside a temp copy there. Fix: run batches with
  `TMPDIR=<repo>/target/mutants-tmp` (big disk); the aborted run's partial
  output was discarded and the batch relaunched.

- **2026-12-22 (splice_solver)** - clean run 154 caught / 42 missed / 9
  timeouts (78.6%); rounds brought it to ~82% with pattern-cache, symbolic
  helper, insert-accumulation, clear/reset tests. Still open: `numeric.rs`
  LU hot-loop internals (`factorize_column`, `refactor_column`,
  `reserve_entries`, `reach`, `lsolve`) and `refine_real` - real gaps, not
  allowlisted, deferred until the behavioural modules are done.

- **2026-12-22 (mos0 findings)** - two structural findings from the MOSFET
  kill tests:
  - The `factor <= 0.01` branch in `mos0::nonlinear::junction_capacitance`
    is **unreachable dead code**: `v_limited` is capped at `0.9*pb`, so
    `factor >= 0.1` always. Its mutants can never be killed; delete the
    branch or keep it knowingly.
  - `v * sign` with `sign = ±1` is indistinguishable from `v / sign` - the
    `*` -> `/` mutants on channel-sign products are equivalent by
    construction (confirmed across level1/2/3 and both AC stamp functions).
  - `mos0::pairs_from`: the remaining 12 survivors are equivalent - `× sign`
    products, and guard variants that only differ when `is = 0`, where both
    junctions are disabled and every junction term is exactly zero.

### Per-module mutation scores

Scores come from a **clean** run (`--output` with no history, so nothing is
excluded as previously caught); incremental runs are only for iterating on
survivors - `mutants.out/outcomes.json` keeps just the last run's rows.

| Module | Run | Caught | Missed | Unviable | Score | Gate |
|---|---|---:|---:|---:|---:|---|
| `src/frontends/kicad/*.rs` | 2026-12-21 | 172 | 4 | 19 | **97.7%** | 80% - ✅ closed (4 equivalents allowlisted) |
| `src/sim/ac.rs` | 2026-12-21 | 69 | 0 | 3 | **100%** | 85% - ✅ closed |
| `src/models/bjt/bjt0` targeted functions | 2026-12-22 | 95 | 0 | 3 | **100%** | ✅ closed |
| `src/models/bjt/bjt1/*.rs` | 2026-12-22 | 236 | 9 | 46 | **96.3%** | 80% - ✅ closed (9 `× sign` equivalents) |
| `src/models/jfet/**/*.rs` | 2026-12-22 | 220 | 9 | 53 | **96.1%** | 80% - ✅ closed (9 equivalents: sign products, pnjlim args, continuous boundaries) |
| `src/models/switch/*.rs` | 2026-12-22 | 87 | 0 | 54 | **100%** | 80% - ✅ closed |
| `src/models/coupled_inductors/**/*.rs` | 2026-12-22 | 79 | 2 | 20 | **97.5%** | 80% - ✅ closed (2 equivalents: redundant determinant guard, shadowed frequency boundary) |
| `src/models/controlled_sources/**/*.rs` | 2026-12-22 | 148 | 0 | 210 | **100%** | 80% - ✅ closed |
| `src/models/vsource_pulse/*.rs` | 2026-12-22 | 58 | 0 | 29 | **100%** | 80% - ✅ closed (already covered) |
| `src/solver/` non-KLU (faer, faer_sparse, nalgebra, rsparse, selector, pipeline, system) | 2026-12-21/22 | 223 | 9 | ~10 | **~96%** | 85% - ✅ closed (9 unobservable survivors allowlisted, 1 timeout) |
| `src/solver/splice_solver/*.rs` | 2026-12-22 | 179 | 17 | 12 | **91.3%** | 85% - ✅ closed (LU-internal gaps documented as deferred) |
| `src/solver/splice_klu/*.rs` | 2026-12-22/23 | 505 | 8 | 7 | **98.4%** | 85% - ✅ closed (8 equivalents/masked by refinement) |
| `src/solver/splice_klu/*.rs` (re-run after evidence loss) | 2026-12-25 | 496 | 8 | 7 (+30 timeout) | **98.4%** | 85% - ✅ re-confirmed; the 8 survivors allowlisted with reasons (`mutation-allowlist.txt`) |
| `src/models/diode/*.rs` | 2026-12-22 | 288 | 12 | 66 | **96.0%** | 80% - ✅ closed (1 equivalent allowlisted; the rest are deferred hot-loop internals) |
| `src/models/mosfet/mos0/` (baseline, evidence restored) | 2026-12-26 | 357 | 97 | 24 (+11 timeout) | **78.6%** | 80% - baseline before the kill tests; survivors drove the triage |
| `src/models/mosfet/mos0/` (final, after kill tests + dead-code deletion) | 2026-12-26 | 426 | 32 | 24 (+2 timeout) | **93.0%** | 80% - ✅ closed; the 32 survivors are documented equivalents (`mutation-allowlist.txt`), 2 timeouts documented in `klu-mos0-mutation-goal-2026-12-25.md` |


## Open before merge (2026-12-23)

- **Overall clean score not yet recorded**: every module has been measured, but
  the last families have open survivors - see below.
- **Open survivor clusters**: `mos0` stamp assembly; frontend
  `parse_option_value`, `node_var`, `cj0` model arm, subckt `R` arm;
  `backends/plot.rs` (colors, point accessors, min/max), csv/raw writers,
  `api.rs` option setters, `mcp/session.rs` accessors (partial app-run,
  interrupted on request). Data: `/tmp/opencode/app-run`.
- **Equivalents**: documented per module above and in the allowlist
  (9 entries, each with a reason).
- **Line coverage 80.87%** (gate 90%): serde conversions are now covered; the
  remaining gap is in the frontends and backends.
- **`check-docs` exits 1**: ~1200 functions have mutants but no kill-test
  docstring or allowlist entry.
- **CI ratchet**: `check-thresholds` and the enforced allowlist reasons exist,
  but are not wired into `just check` - the `justfile` is protected and waits
  for approval. CI also needs an `outcomes.json` artifact (baseline file or a
  nightly mutants job).
- **Clippy gate is red at HEAD**: pre-existing visibility and `mul_add` lints
  in production modules, plus `mul_add` hints in new test files. The 1100
  `doc_lazy_continuation` errors from the tag conversion are fixed.
- **`cargo fmt --check`**: 226 pre-existing formatting diffs, not from this
  work.
- **Patch version bump** (0.8.0 -> 0.8.1) before merging to master, per the
  verification gate.

## Verification at the last commit (9c8b613)

- `cargo test`: 1182 passed, 0 failed, 10 ignored (+ integration and doc tests).
- `python3 scripts/ci.py src`: no new findings (6 pre-existing FIXME markers).

## Acceptance criteria (definition of done)

- [ ] Mutation score on HEAD recorded per module, reproducible from this note
- [ ] Overall mutation score >= 80% (excluding documented exclusions)
- [ ] Tier gates met (85 / 80 / 70), no file < 60% without allowlist entry
- [ ] Line coverage >= 90% of `src/` (excluding documented exclusions)
- [ ] Zero always-pass tests; zero no-assert tests without documented purpose
- [ ] Allowlist holds only equivalent/untestable mutants with reasons
- [ ] CI ratchet in place; `just check` and
      `python3 scripts/mutants_report.py check-docs` pass
- [ ] `docs/status.md` metrics and `docs/todo.md` updated

## Non-goals

- 100% mutation score.
- Testing logging, profiling or bench-only code.
- Rewriting tests that already kill mutants.

## Verification

- Per task: `just check` plus `python3 scripts/mutants_report.py check-docs`
  when tests changed (the verification-gate sequence).
- Per batch: `cargo mutants -f <file> --iterate -j 8`.
- Final: full sharded `cargo mutants --shard k/4 --iterate` run compared
  against the baseline.

## Reproduction commands

```bash
# coverage
cargo llvm-cov --summary-only

# one module's mutation baseline
cargo mutants -f src/models/capacitor/mod.rs -j 8

# smell inventory (tests vs assertions per file)
# see the inline python snippet in the 2026-12-21 session record
```
