# KLU & MOS0 Mutation Goal (2026-12-25)

**Status:** closed (2026-12-26) - klu 98.4% (gate 85%), mos0 93.0% (gate 80%)
**Parent plan:** `test-suite-goal-plan-2026-12-21.md` (phases, definitions, tier gates)
**Baseline:** HEAD 2026-12-25, v0.8.0

## Goal

Restore and finish mutation coverage for the two batches whose recorded
results were destroyed by the batch-runner directory-filter bug, and close
the one remaining mos0 survivor cluster. Both batches must meet their tier
gate with reproducible evidence in `mutants.out/`.

## Background: the incident

The 2026-12-24/25 batch re-runs passed **directories** to cargo-mutants'
`-f` flag (files only). Both runs silently matched nothing - `debug.log`
shows `No mutants found under the active filters` after ~1-4 s - and
**overwrote** the recorded outcomes:

| Batch | Destroyed evidence | Historical state |
|---|---|---|
| `klu` | `mutants.out/klu` now empty (0 mutants) | Closed 2026-12-22/23 at **98.4%** (505 caught / 8 missed / 7 unviable), gate 85% |
| `mos0` | `mutants.out/mos0` now empty (0 mutants) | Open: "mos0 stamp assembly" survivor cluster; equivalents documented 2026-12-22 |

Fixed on 2026-12-25: `expand_files()` in `scripts/mutants_batch.py` expands
directory paths into their `.rs` files (verified via `--dry-run`).

## Baseline (2026-12-25)

| Batch | Production files | Production bytes | Mutant potential¹ | Last recorded score |
|---|---|---:|---:|---|
| `klu` | 5 (`amd`, `btf`, `mod`, `numeric`, `symbolic`) | ~55 KB | **541** | 98.4% (2026-12-22/23, now stale - code drifted 520 -> 541) |
| `mos0` | 3 (`mod`, `nonlinear`, `reactive`) | ~50 KB | **489** (336 in `nonlinear.rs` alone) | none clean on record |

¹ `cargo mutants --list` with the repo's `.cargo/mutants.toml` exclusions.

## Definitions

Inherited from the parent plan:

- **Mutation score** = caught / (caught + missed). Unviable and timeout are
  not scored.
- **Kill test** = fails on the mutant, passes on the original, carries the
  `**Mutation coverage**` docstring (testing-and-mutants skill).
- **Equivalent mutant** = no observable behavior change; allowlisted with a
  written reason, never silently excluded.
- **Gates** (from `mutation-thresholds.txt`): `klu` (solver tier) >= **85%**,
  `mos0` (models tier) >= **80%**. Floors only go up.

## Known triage state (do not re-derive)

### mos0 (from the 2026-12-22 findings in the parent plan)

1. `mos0::nonlinear::junction_capacitance`: the `factor <= 0.01` branch is
   **unreachable dead code** (`v_limited` is capped at `0.9*pb`, so
   `factor >= 0.1` always). Its mutants can never be killed. Decision
   required: **delete the branch** (preferred - "prefer deleting dead code
   over excluding a mutant") or keep it knowingly with an allowlist entry.
2. `v * sign` with `sign = ±1` is indistinguishable from `v / sign` - the
   `*` -> `/` mutants on channel-sign products are **equivalent by
   construction** (confirmed across level1/2/3 and both AC stamp
   functions). These become allowlist entries with that reason.
3. `mos0::pairs_from`: the 12 known survivors are **equivalent** (`× sign`
   products, and guard variants that only differ when `is = 0`, where both
   junctions are disabled and every junction term is exactly zero).
   Allowlist entries with that reason.
4. **Open gap:** the "stamp assembly" survivor cluster (the actual
   `triples`/`pairs`/reactive stamp code) - real gaps, need kill tests, not
   allowlist entries.

### klu

The 2026-12-22/23 close-out recorded **8 equivalents "masked by
refinement"**, but none of them are in `mutation-allowlist.txt` today.
They must be re-derived on current HEAD and either get kill-test docstrings
or documented allowlist entries.

## Decisions

- **Re-run both batches from a clean output directory** (score, not
  incremental iterate) so the numbers in the parent plan's per-module table
  are reproducible. The destroyed outcomes make a re-run mandatory even for
  the historically closed klu batch.
- **Resource guardrails** (parent plan + 2026-12-22 disk lesson): one batch
  at a time, `-j 2`, `TMPDIR=<repo>/target/mutants-tmp`, `cargo fmt` first
  (cargo-mutants refuses a dirty tree).
- **Runtime estimate:** 1,030 mutants total at ~30-90 s/mutant with `-j 2`
  -> roughly 9-26 h per-machine; plan as overnight runs, klu first (known
  close state, likely a quick confirmation), mos0 second (real work).

## Phases

### Phase A - Clean re-run, restore evidence

`python3 scripts/mutants_batch.py --batch klu --jobs 2` then
`--batch mos0 --jobs 2`. Record both clean scores in the parent plan's
per-module table with the exact command and date.

**Done when:** `mutants.out/klu` and `mutants.out/mos0` contain non-empty
`outcomes.json`; both scores appended to the parent plan table.

### Phase B - mos0 triage and kill tests

- Bucket every mos0 survivor: *real gap -> kill test* (stamp assembly:
  `triples`, `pairs`, reactive stamps - assert exact stamp values for known
  operating points, e.g. the `g_m = 2*I_D/(V_GS - V_th)` pattern from
  `mutants-triage.md` B8), *dead code -> delete the `factor <= 0.01`
  branch*, *equivalent -> allowlist with reason*.
- Implement the dead-branch decision.

**Done when:** mos0 score >= 80%; 0 unclassified survivors; dead-branch
decision implemented; every allowlist entry carries a reason comment.

### Phase C - klu re-verification

- Diff the new survivor list against the 8 historically documented
  equivalents.
- Kill-test docstring or allowlist entry for each survivor; investigate any
  survivor that is not one of the 8 as a real gap.

**Done when:** klu score >= 85%; 0 undocumented survivors.

### Phase D - Ratchet check

`python3 scripts/mutants_report.py check-thresholds` against the restored
outcomes; the existing floors (solver 85, models 80) already cover both
batches - no threshold changes.

**Done when:** check-thresholds passes with the new `outcomes.json` files.

## Progress log

- **2026-12-25 (klu re-run)** - clean run restored after the evidence loss:
  541 mutants, **496 caught / 8 missed / 7 unviable / 30 timeout = 98.4%**
  (gate 85% - ✅ re-confirmed). The 8 survivors are the historical
  equivalents: 3 in `solve` (masked by the one-step iterative refinement, a
  fixed-point corrector), 1 in `minimum_degree_order` (extra no-op loop
  pass), 1 in `factorize_into` (falls back to an equally valid pivot
  choice), 3 in `analyze` (panel decomposition only). All four functions
  allowlisted with reasons in `mutation-allowlist.txt`; score recorded in
  the parent plan's per-module table; `check-docs` green for the batch
  (also fixed 8 malformed docstrings in `newton_armijo_kill.rs`).

- **2026-12-25 (mos0 baseline)** - clean run on the untouched tree: 489
  mutants, **357 caught / 97 missed / 24 unviable / 11 timeout = 78.6%**.
  The survivors matched the predicted clusters: stamp assembly
  (`triples_from`, `pairs_from`, `evaluate`), `resolve_model`, the
  documented `× sign` equivalents, and the dead `factor <= 0.01` branch.

- **2026-12-26 (mos0 fixes)** - kill tests for the real gaps (evaluate node
  wiring/body effect/rds and LEVEL dispatch, triples_from exact channel and
  junction stamps, transient capacitance admittances and companion history
  incl. the unconnected-bulk single-terminal branch, resolve_model registry
  overrides plus derived KP/GAMMA, AC-mode round-trip, partial-connection
  stamps, accumulated susceptances); deleted the unreachable
  `factor <= 0.01` junction branch (with its stray `0.01_f64` literal) and
  the provably dead inner source stamps in `ac_triples`/`ac_triples_numeric`;
  allowlisted the equivalents (`× sign` products, is=0 guard variants,
  rds=0 boundary, arm-1 fallthrough, unread fallback field,
  width=1.0 overlap). First re-run 91.9% exposed 4 weak assertions; the
  strengthened tests closed them.

- **2026-12-26 (mos0 final)** - clean run at `3401726`: 484 mutants,
  **426 caught / 32 missed / 24 unviable / 2 timeout = 93.0%** (gate 80% -
  ✅ closed). All 32 survivors are documented equivalents; `check-docs`
  green (exit 0). The 2 timeouts are documented here: `overlap_capacitance`
  `*` -> `/` (equivalent at width = 1.0) and `junction_capacitance`
  `/` -> `*` (real behavior change whose test run exceeds the 30 s budget -
  deferred like the splice_solver hot-loop timeouts). Scoped
  `check-thresholds`: `src/models/` 93.0% >= 80% ✅, `src/solver/` 98.4% >=
  85% ✅ (both exit 0).

## Acceptance criteria (definition of done)

- [x] Clean-run scores for both batches recorded in
      `test-suite-goal-plan-2026-12-21.md` (per-module table), reproducible
      from this note
- [x] `klu` >= 85% (**98.4%**), `mos0` >= 80% (**93.0%**) mutation score
- [x] 0 unclassified survivors across both batches (32 + 8 missed, all
      allowlisted with reasons or kill-tested)
- [x] `junction_capacitance` dead branch deleted (with the stray
      `0.01_f64` literal)
- [x] All `× sign` / `pairs_from` equivalents allowlisted with the
      documented reasons
- [x] klu's 8 equivalents re-documented (allowlist) on current HEAD
- [x] `just check` scope: 1225 lib tests pass, ci.py at the 6-marker
      baseline, no clippy lints in touched files (clippy remains red
      repo-wide from pre-existing lints outside this goal's scope)
- [x] `docs/status.md`/`docs/todo.md`: mos0 was not listed as open there;
      the parent plan's "Open before merge" mos0 cluster is closed by this
      note

## Non-goals

- 100% mutation score.
- Any module other than `src/solver/splice_klu/` and `src/models/mosfet/mos0/`.
- Re-running the other six batches (separate follow-up - 3,295 further
  never-targeted mutants outside these two scopes).
- Refactoring mos0 beyond the dead-branch decision.

## Verification

- Per batch: clean `cargo mutants` run (no `--iterate`) with the fixed
  runner; `--iterate` only while iterating on survivors.
- Per test change: the verification-gate sequence (`just check`,
  `python3 scripts/mutants_report.py check-docs`).
- Final: both scores appended to the parent plan; check-thresholds green.

## Reproduction commands

```bash
# mutant potential counts (no test execution)
cargo mutants --list -f src/solver/splice_klu/numeric.rs
cargo mutants --list -f src/models/mosfet/mos0/nonlinear.rs

# clean batch runs (fixed runner expands directories to files)
cargo fmt
TMPDIR=$PWD/target/mutants-tmp python3 scripts/mutants_batch.py --batch klu --jobs 2
TMPDIR=$PWD/target/mutants-tmp python3 scripts/mutants_batch.py --batch mos0 --jobs 2

# ratchet
python3 scripts/mutants_report.py check-thresholds
```
