---
name: patch-release
description: Step-by-step checklist and verification gates for preparing a Splice patch release before committing or merging to master.
---

# Splice Patch Release Checklist

Execute these steps in order before finalizing a patch release on `master`:

## 1. Pre-Release Quality & CI Gates
1. Ensure the working tree contains only intended changes and protected files (`scripts/ci.py`, `justfile`) are untouched:
   `git status` and `git diff -- scripts/ci.py justfile`
2. Run formatting, strict nursery Clippy lints, and the full test suite:
   `just check` (runs `cargo fmt`, `cargo clippy --all-targets --all-features -- -D warnings -D clippy::nursery`, `cargo test`)
3. Run the custom static quality gate:
   `python3 scripts/ci.py src`
4. Verify Rust API documentation builds cleanly:
   `cargo doc --no-deps`
5. If mutation kill tests were added or changed, verify docstrings:
   `python3 scripts/mutants_report.py check-docs`

## 2. Bump Patch Version
1. Inspect the current package version in `Cargo.toml` (e.g., `0.6.0` -> `0.6.1`).
2. Increment the **patch** segment (`X.Y.Z` -> `X.Y.(Z+1)`).
3. Run `cargo check` so `Cargo.lock` updates cleanly to the new version.

## 3. Regenerate Documentation (If Public API or Models Changed)
- If circuit models or public element docstrings were modified, regenerate Typst chapter files:
  `cargo run --bin gen_element_docs`
- Verify any version references in `README.md` or `doc/en/` if applicable.

## 4. Final Review & Commit
1. Review `git diff` to confirm:
   - No `TODO` or `FIXME` comments remain in production code.
   - No bare `#[ignore]` attributes exist without `FIXME: <reason>`.
   - `Cargo.toml` and `Cargo.lock` reflect the bumped patch version.
2. Stage and commit using the repository's conventional commit format (only after explicit user approval if `git commit` requires confirmation):
   ```text
   chore(release): bump version to vX.Y.Z

   - Summary of included fixes and changes