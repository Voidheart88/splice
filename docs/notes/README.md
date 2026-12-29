# Notes

Thoughts, designs, analyses and records. The durable project documents are
one level up in `docs/`: `changelog.md` (history), `todo.md` (the backlog)
and `status.md` (where we are now); everything else lives here. This folder
is indexed and pruned - stale notes move to [`archive/`](archive/).

## Lifecycle

1. **Every new note gets an index entry** (status `active`) in the table
   below when it is committed.
2. When the work a note describes has landed (in code *and* in
   `../changelog.md`), move the note to `archive/` and shorten its entry to
   a one-line result. Open follow-ups go to `../todo.md` **first**.
3. `../todo.md` is the single backlog: a note may plan, but open work lives
   there.
4. **Before every release**, re-check the active notes: still true? still
   needed? update or archive. The release checklist references this file.
5. Never commit generated artifacts (plots, reports, netlists) here -
   outputs go to `reports/` (gitignored).

## Active notes (last reviewed 2026-12-29)

| Note | Purpose | Status |
|---|---|---|
| `style-guide.md` | Coding standards (all contributors) | active |
| `architecture.md` | Architecture overview and data flow | active |
| `integration.md` | Integration-method comparison guide | active |
| `sparse-lu-design.md` | SpliceSolver design and implementation status | active |
| `splice-klu-design.md` | KLU-style supernodal solver: pipeline, numerics, zero-allocation contract, benchmarks | active |
| `newton-convergence-diagnosis-2026-12-21.md` | Why Newton fails on nonlinear circuits: 25-circuit corpus, 20k-cap classification (0 diverging, 24 slow, 26 stalled pairs; 6 both-stall circuits) | record |
| `gmin-stepping-2026-12-21.md` | pnjlim completion and the OP-only gmin-stepping fallback: engages on 3/14 pairs, exhausts its budget; transient failures are outside its scope | record |
| `residual-plateau-2026-12-21.md` | Stalled Newton iterates: measured fallback coasting, zero corrections and LU error; resolved by honest line search + LM damping + refinement (24 -> 41 converged pairs at 20k, 5 stalled left) | record |
| `model-feature-gap.md` | Model-parameter parity analysis vs ngspice | active |
| `test-suite-goal-plan-2026-12-21.md` | Test-suite quality goal plan: mutation score 67.5% -> >= 80%, tier gates, hygiene, CI ratchet | active |
| `test-suite-audit-2026-12-21.md` | Phase 0 baseline: test/assert/ignore counts, coverage, smell inventory (always-pass, smoke-only, weak asserts) | active |
| `solver-explainer.md` | Markdown explainer of `SpliceSolver` (Gilbert-Peierls) and `splice-klu` (supernodal) - what actually happens | active |
| `ngspice-comparison-2026-12-16.md` | Benchmark record: ngspice vs Splice, 10-1M sections | record |
| `mutants-triage.md` | Mutation-testing campaign triage | record (tiers descoped 2026-12-29; worklist preserved) |
| `missed-mutants.md` | Mutation survivors report | record |
| `mutation-allowlist.txt` | Allowlist consumed by `scripts/mutants_report.py` | active |
| `klu-mos0-mutation-goal-2026-12-25.md` | klu + mos0 mutation coverage restored after the batch-runner `-f` directory bug and closed at their tier gates (98.4% / 93.0%) | record |
| `parser-compliance-2026-12-26.md` | Netlist-frontend compliance audit vs classic SPICE and ngspice: probe results, gap list. Fixed 2026-12-26 (v0.9.4): continuations, include paths, V-source SIN SI suffixes, unknown model params, parenthesized PULSE/SIN/STEP, leading-dot numbers, gnd alias; remaining: instance params, missing elements/directives, `EXP/PWL/SFFM`, `{expr}` | active |
| `aos-soa-goal-plan-2026-12-27.md` | AoS -> SoA device-evaluation goal plan: `Elements` per-family store as the interchange format, 32-bit node refs, staged migration (adapter -> producers -> delete), benchmark set and thresholds | record (DONE - shipped in v0.10.0, 2026-12-29; D7 met at -71.7% on rd-ladder-1k) |
| `store-test-hardening-plan-2026-12-29.md` | Store test hardening after the AoS -> SoA migration: store-direct stamp-value pins, AC value verification, family-level pattern completeness, dead AoS dispatch retirement | record (DONE - shipped in v0.10.1, 2026-12-29) |
| `model-eval-compute-savings-plan-2026-12-29.md` | Model-evaluation compute savings, Phase A: trigger inventory, parameter->level ownership map, corpus deck survey, interleaved measurements, go/no-go table (reactive-free AC slice = GO candidate; BJT level dispatch and MOS level slices = no-go) | active (Phase A complete; implementation gated on the user go decision) |

## Archive

`archive/` keeps superseded documents for history only - they are **not
maintained** and may describe features that have since changed:

- `model-typestate.md` - model capability kinds and assembly routing (landed in v0.7.0; AC 1.56x, TRAN 1.22x)
- `diode-*.md` (5) - diode model implementation summaries (landed)
- `data-transformation-pipeline-refactor.md` - the pipeline refactor (landed)
- `refactor-opportunities-plan.md`, `quick-wins-roadmap.md`,
  `static-dispatch-optimization.md`, `code-quality-analysis.md` - plans and
  analyses whose open items now live in `todo.md`
- `visibility-audit.md` - public-visibility audit (superseded by the API
  surface shrink)
- `*.drawio` (5) - architecture diagrams from 2024
