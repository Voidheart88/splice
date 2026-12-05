---
name: testing-and-mutants
description: Standards for Splice unit tests, integration tests, ignored regression tests, and cargo-mutants kill test docstrings.
---

# Splice Testing & Mutation Coverage Standards

## 1. Test Placement & Naming
- **Unit tests:** Place in dedicated `src/<module>/tests.rs` files (or `src/<module>/tests/*.rs`), not inline `#[cfg(test)]` blocks.
- **Integration tests:** Place cross-stage pipeline tests (`CLI -> Frontend -> Simulation -> Solver -> Results -> Backend`) in `tests/integration/`.
- **Benchmarks:** Feature-gated with `#[cfg(feature = "bench-internals")]` using `splice::bench_prelude::*`.
- **Naming:** Descriptive names (`test_kicad_parse_global_labels`, never `test_gl`). Test one behavior per function with clear assertion messages.

## 2. Ignoring Known Bugs
- Never delete failing tests and never use bare `#[ignore]`.
- Always annotate known bugs with an actionable reason:
  `#[ignore = "FIXME: <clear explanation of the bug>"]`
- Include a Given/When/Then docstring above the test.

## 3. Mutation Testing (`cargo-mutants`)
When adding or strengthening tests to kill mutants:
1. Verify the test actually fails against the mutant (`cargo mutants -f <file> --iterate -j 8`).
2. Add a `**Mutation coverage**` section after the Given/When/Then block using the exact function name from `cargo mutants --list` (no line numbers):

```rust
/// [VCCSBundle] Node indices preserve terminal order
///
/// **Given** a VCCS with positive=3, negative=5, ctrl+=7, ctrl-=9
/// **When** `node_indices()` is called
/// **Then** it returns `(Some(3), Some(5), Some(7), Some(9))`
///
/// **Mutation coverage**
/// - `src/models/controlled_sources/vccs.rs` — `VCCSBundle::node_indices`
///   (kills tuple-field substitutions; exact 4-tuple assertion)
#[test]
fn test_vccs_node_indices_preserves_terminal_order() { ... }