# Notes

Working documents: designs, analyses, roadmaps and records. This folder is
not a dump - every note is indexed here with a status, and stale notes move
to [`archive/`](archive/).

## Lifecycle

1. **Every new note gets an index entry** (status `active`) in the table
   below when it is committed.
2. When the work a note describes has landed (in code *and* in
   `changelog.md`), move the note to `archive/` and shorten its entry to a
   one-line result. Open follow-ups go to `todo.md` **first**.
3. `todo.md` is the single backlog: a note may plan, but open work lives
   there.
4. **Before every release**, re-check the active notes: still true? still
   needed? update or archive. The release checklist references this file.
5. Never commit generated artifacts (plots, reports, netlists) here -
   outputs go to `reports/` (gitignored).

## Active notes (last reviewed 2026-12-16)

| Note | Purpose | Status |
|---|---|---|
| `todo.md` | The backlog: open work plus completed history | active |
| `style-guide.md` | Coding standards (all contributors) | active |
| `sparse-lu-design.md` | SpliceSolver design and implementation status | active |
| `model-feature-gap.md` | Model-parameter parity analysis vs ngspice | active |
| `ngspice-comparison-2026-12-16.md` | Benchmark record: ngspice vs Splice, 10-1M sections | record |
| `mutants-triage.md` | Mutation-testing campaign triage | active |
| `missed-mutants.md` | Mutation survivors report | record |
| `mutation-allowlist.txt` | Allowlist consumed by `scripts/mutants_report.py` | active |

## Archive

`archive/` keeps superseded documents for history only - they are **not
maintained** and may describe features that have since changed:

- `diode-*.md` (5) - diode model implementation summaries (landed)
- `data-transformation-pipeline-refactor.md` - the pipeline refactor (landed)
- `refactor-opportunities-plan.md`, `quick-wins-roadmap.md`,
  `static-dispatch-optimization.md`, `code-quality-analysis.md` - plans and
  analyses whose open items now live in `todo.md`
- `*.drawio` (5) - architecture diagrams from 2024

## Current state in one line

Where the project stands right now is in `doc/en/PROJECT_STATUS.md`; what
changed when is in `changelog.md`; what is next is at the top of `todo.md`.
