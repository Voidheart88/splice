---
name: verification-gate
description: Exact verification sequence, CI script checks, and commit/versioning rules before marking any Splice task complete.
---

# Splice Verification & Release Gate

Run and verify all checks before reporting `STATUS: PASS` or task completion:

1. **Formatting:** `cargo fmt --check`
2. **Strict Linting:** `cargo clippy --all-targets --all-features -- -D warnings -W clippy::nursery`
3. **Tests:** `cargo test` (or `just check`)
4. **Docs:** `cargo doc --no-deps`
5. **Custom Quality Gate:** `python3 scripts/ci.py src` (verifies 0 `for` loops and 0 lines with >= 5 levels of indentation)
6. **Mutation Docstring Check (if tests were modified):** `python3 scripts/mutants_report.py check-docs`
7. **Protected Files Check:** Confirm `git diff -- scripts/ci.py justfile` is empty.
8. **Commit & Versioning Hygiene:**
   - Conventional commit format: `feat|fix|refactor|polish|docs|test|perf(scope): short description`
   - Remind/check patch version bump before commits targeting `master`.
9. **End-of-cycle tidy-up:** run the `tidy-up` skill (branches, artifacts,
   docs index, scripts index, backlog shape) before reporting completion.