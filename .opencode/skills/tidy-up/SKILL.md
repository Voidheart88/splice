---
name: tidy-up
description: End-of-cycle cleanup for Splice - keeps the repository, documentation, scripts and backlog in sync with reality after finishing work.
---

# Splice Tidy-Up

Run at the end of every development cycle (after the verification gate,
before the final commit or release step). Goal: nothing stale survives a
cycle - the repo, docs and backlog reflect reality.

## 1. Working tree and branches
- `git status`: only intended changes remain; commit or discard the rest.
- Delete merged local branches: list `git branch --merged main`, then
  `git branch -d <name>` for each.
- `git fetch --prune` so remote-tracking state is current.

## 2. Generated artifacts
- `reports/` is gitignored: `git ls-files reports/` must be empty.
- No unindexed netlists in `src/tests/e2e/netlists/` (folders: `spice/`,
  `ngspice/`, `known_failing/`, `size/`) and no session temp files.
- Diagrams are committed as SVG, never PNG.

## 3. Documentation
- `docs/todo.md`: completed items checked off with a one-line result;
  anything newly discovered this cycle added.
- `docs/status.md`: still true? (version, test counts, headline results)
- `docs/notes/README.md`: new notes indexed; landed notes moved to
  `docs/notes/archive/`.
- `scripts/README.md`: every script listed; fix or delete the ones that no
  longer run.
- After moves or renames: reference check with
  `git grep -n -E "<old path>"` - only archives may keep old paths.

## 4. Backlog shape
- The top of `docs/todo.md` reflects what is actually next.
- Deferred work carries a written reason (e.g. "EVALUATED, deferred: ...").

## 5. Final gate
- `just check` (fmt, clippy nursery, tests, doc) and
  `python scripts/ci.py src`.
- Only report a task complete when this passes on a clean tree.
