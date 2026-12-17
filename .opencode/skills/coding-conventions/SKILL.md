---
name: rust-conventions
description: Enforces Splice Rust coding standards, transformation pipeline patterns, Numeric type usage, Clippy nursery lints, and structural limits from ci.py.
---

# Splice Rust Coding Conventions

## 1. Architecture & Data Flow
- Follow the explicit transformation pipeline:
  `CLI -> Frontend -> Simulation -> Solver -> Results -> Backend -> Output`
- **Functional Core, Imperative Shell:** Keep domain logic pure (`From`/`Into` traits, explicit transformations); isolate I/O and side effects at the edges (`main.rs`, frontends, backends).
- **No Hidden Mutations:** Prefer consuming or pure transformations (`fn into_simulation(self: Box<Self>) -> Result<Simulation>`) over opaque `&mut self` methods.

## 2. Naming & Types
- **Transformations:** `into_X()`, `from_X()`, `build_X()`, `parse_X()`, `X_to_Y()`.
- **Structs/Enums:** `XBuilder`, `XConfig`, `XInput`, `XOutput`, `XError` (PascalCase).
- **Constants:** `UPPER_SNAKE_CASE`, centralized in `src/spot.rs` (solver thresholds, simulation limits) or the respective model module. Never hardcode magic numbers.

## 3. Numeric Discipline
- Always use `Numeric` (defined in `src/spot.rs`) instead of raw `f64`/`f32` in domain, solver, and simulation code.
- Raw `f64` is only permitted at external crate boundaries (e.g., `plotters`) where required by the dependency's API.

## 3a. Memory Allocation Policy
**Allocations happen in setup (`new`/`try_init`), NEVER in a hot loop.**
- Buffers needed by repeatedly-executed paths (Newton iteration, timestep, sweep point) are allocated beforehand with an estimated capacity and reused via `clear()` (keeps capacity) or in-place writes.
- If the size genuinely cannot be known beforehand (adaptive steps, pivot-dependent fill), the vector may grow on first use - but this is a **review/benchmark item**: name the growth point and prove warm loops allocate zero bytes via the counting-allocator tests (`src/sim/tests/allocation.rs`).
- Never allocate a full-system temporary per element inside a loop (`vec![0.0; vars.len()]` per element = O(n²) setup).

## 4. Structural Limits (Checked by `scripts/ci.py` & Style Guide)
- **No `for` loops:** `scripts/ci.py` flags any `for` or `async for` statement. Always use iterator pipelines (`.iter().map(...).collect()`, `.filter()`, `.fold()`, `.for_each()`).
- **Nesting depth <= 4 levels:** `scripts/ci.py` flags lines indented >= 5 tabs or >= 20 spaces. Use guard clauses (`let Some(x) = opt else { return ...; };`), early returns, and helper functions.
- **Function length:** Maximum 50 lines (target < 30 lines).
- **No borrow-checker blocks:** Extract small helper functions instead of artificial `{ ... }` scopes.

## 5. Clippy Nursery & Idioms
Code must pass `cargo clippy --all-targets --all-features -- -D warnings -W clippy::nursery`:
- `clippy::use_self`: Use `Self` inside `impl` blocks.
- `clippy::option_if_let_else` & `clippy::unnecessary_lazy_evaluations`: Use `map_or` / `map_or_else` and `unwrap_or_else`.
- `clippy::suboptimal_flops` & `clippy::imprecise_flops`: Use `a.mul_add(b, c)` and `real.hypot(imag)`.
- `clippy::derive_partial_eq_without_eq`: Derive `Eq` alongside `PartialEq` whenever possible.
- `clippy::missing_const_for_fn`: Mark eligible functions `const`.
- `clippy::too_many_arguments`: Maximum 7 parameters (use config structs or builders; exception: `get_quad` utilities).
- Prefer slices `&[T]` over `&Vec<T>` (`clippy::ptr_arg`) and avoid `.clone()` (`clippy::redundant_clone`).

## 6. Error Handling, Markers & Docs
- Return contextual `Result` errors; never use `.unwrap()` in production code.
- Use `unreachable!("clear logical reason")` for impossible branches; never commit `TODO` or `FIXME` comments in production code (exception: dead code explicitly marked `FIXME:` for removal under `docs/docs/notes/mutants-triage.md`).
- Add `//!` module docs to every module and docstrings (purpose, inputs, outputs, errors, `# Examples`) to all public items.