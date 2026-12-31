---
name: patch-release
description: Step-by-step checklist and verification gates for preparing a Splice patch release before committing or merging to master.
---

# Splice Patch Release Checklist

Execute these steps in order before finalizing a patch release on `master`:

## 1. Pre-Release Quality & CI Gates
1. Documentation review (see "Keeping Documentation Actual" in
   `docs/notes/README.md`, or run the `tidy-up` skill):
   - `docs/notes/README.md`: is every active note still true? Archive landed work.
   - `docs/status.md`: version and feature status current?
   - `scripts/README.md`: any script that no longer runs?
   - **Stale-item check:** scan `docs/todo.md` (and related status/notes) for
     items already landed, wrong defaults/limits, outdated "missing/unapplied"
     claims, and stale version/status text; update or close them with evidence.
2. Ensure the working tree contains only intended changes and protected files (`scripts/ci.py`, `justfile`) are untouched:
   `git status` and `git diff -- scripts/ci.py justfile`
3. Run formatting, strict nursery Clippy lints, and the full test suite:
   `just check` (runs `cargo fmt`, `cargo clippy --all-targets --all-features -- -D warnings -D clippy::nursery`, `cargo test`)
4. Run the custom static quality gate:
   `python3 scripts/ci.py src`
5. Verify Rust API documentation builds cleanly:
   `cargo doc --no-deps`
6. If mutation kill tests were added or changed, verify docstrings:
   `python3 scripts/mutants_report.py check-docs`

## 2. Bump Patch Version
1. Inspect the current package version in `Cargo.toml` (e.g., `0.6.0` -> `0.6.1`).
2. Increment the **patch** segment (`X.Y.Z` -> `X.Y.(Z+1)`).
3. Run `cargo check` so `Cargo.lock` updates cleanly to the new version.

## 3. Final Review & Commit
1. Review `git diff` to confirm:
   - No `TODO` or `FIXME` comments remain in production code.
   - No bare `#[ignore]` attributes exist without `FIXME: <reason>`.
   - `Cargo.toml` and `Cargo.lock` reflect the bumped patch version.
   - Any version references in `README.md`, `status.md` or `docs/notes/` are up to date.
2. Stage and commit using the repository's conventional commit format (only after explicit user approval if `git commit` requires confirmation):
   ```text
   chore(release): bump version to vX.Y.Z

   - Summary of included fixes and changes
