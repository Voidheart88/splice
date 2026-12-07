# P0/P1 Optimization Status - Newton-Raphson Bottleneck

**Date:** 2026-12-07
**Goal:** Reduce nonlinear simulation time from 83.5s toward (and past) ngspice parity

---

## Result Summary

1k diode ladder (`test/rd-ladder-1k.cir`), wall time including process startup:

| Stage | Time | Newton iterations | Final residual |
|-------|------|-------------------|----------------|
| Baseline | 83,520 ms | 364 | inf (no true solution) |
| After P0 (residual fix) | 371 ms | 363 | 1.9e6 (not a solution) |
| After P1 (limiting + true residual) | **~90-200 ms** | **9** | **0.0** (machine precision) |

All solver backends now in a sane range (was 83s-187s each):

| Backend | Before | After |
|---------|--------|-------|
| FaerSparse | 103,600 ms | 83 ms |
| RSparse | 83,520 ms | 200 ms |
| Nalgebra | 181,000 ms | 1,186 ms |
| Faer (dense) | 187,000 ms | 1,559 ms |

All 817 tests pass. Clippy clean.

---

## P0 - What Profiling Showed (already fixed)

The bottleneck was `compute_residual_norm` (49.9% of total), not matrix
assembly or LU (0.1% each):

1. **O(n x m) residual** - for every row it iterated all elements and
   re-evaluated every device model. Fixed to a single O(m) pass.
2. **Exponential overflow** - `exp(v/UT)` = inf at large trial voltages made
   the residual inf, which made the Armijo threshold inf and silently
   disabled the line search. Fixed with an overflow-safe exponential
   (`limited_exp`, linear extension beyond argument 40) in the diode model.

## P1 - What Was Fixed

1. **RSparse column-permutation bug** (`src/solver/rsparse.rs`): after the
   manual `ipvec/lsolve/usolve` sequence the column permutation `q` was
   applied into `b_vec`, but `x_vec` (unpermuted) was returned - correct
   only when the ordering was trivial. This made voltage-source nodes drift
   away from their enforced values (e.g. N0 wandered from 10 V to 0.67 V).
   Replaced with `rsparse::lusol` in place (same as the complex path).

2. **Stale solver stamps during line search** (`src/sim/newton_armijo.rs`):
   Armijo trial evaluations called `build_matrices` repeatedly without
   clearing, so stamps accumulated across trials and corrupted the next
   iteration's matrix. Now the solver is cleared before every assembly
   (`Solver::clear_values`).

3. **Incomplete merit function**: `compute_residual_norm` only summed the
   nonlinear elements, missing linear stamps, source rows and gmin. It now
   uses `Solver::residual_norm` - the exact `‖A·x − b‖` of the assembled
   system - so it is correct for every analysis type (incl. transient
   companion models). Implemented for all four backends.

4. **Junction-style voltage limiting** (`limit_voltage_changes`): node
   voltage changes are compressed logarithmically
   (`Δ ≤ UT·ln(1+|Δ|/UT)`, cf. SPICE `pnjlim`) using the `Unit::Volt` mask,
   preventing exponential devices from being evaluated far outside their
   valid range.

5. **Residual-based convergence**: a solve is only accepted when the step
   size is small **and** `‖F(x)‖ ≤ abstol`. Previously the step-size test
   alone accepted stalled iterations with residual ~1e6 as "converged".

---

## Remaining Opportunities

- `entry_index` is a dense `Vec<Option<usize>>` of `vars*vars` - fine for
  1k nodes, but 2.5 GB-scale for 50k nodes. Replace with a hash map or
  per-column index for very large circuits.
- The initial guess for voltage sources is sign-inverted relative to the
  MNA convention (`guess_vsource` sets `-value` on node0); harmless after
  the first solve but worth fixing.
- LU per Newton iteration is now the dominant cost (71% of the Newton
  loop); the iteration count is already minimal (9).

## Files Changed

- `src/solver/mod.rs` - `Solver::residual_norm`, `Solver::clear_values`
- `src/solver/rsparse.rs` - Vec storage + cached indices, lusol solve,
  new trait methods, dead code removal
- `src/solver/faer.rs`, `src/solver/faer_sparse.rs`,
  `src/solver/nalgebra.rs` - new trait methods
- `src/sim/newton_armijo.rs` - O(m)... now solver-based residual,
  junction limiting, residual convergence, clear-before-assemble,
  accurate backtrack counting
- `src/sim/mod.rs` - `voltage_var_mask`, `find_op` cleanup
- `src/sim/op.rs` - profiling hookup for the real OP path
- `src/sim/newton_profiling.rs` - profiling report (env-gated)
- `src/models/diode/mod.rs` - overflow-safe exponential
- `src/solver/tests/rsparse.rs` - updated to the new accessors

## How to Reproduce

```powershell
$env:SPLICE_PROFILE_NEWTON="1"
target\release\splice.exe test/rd-ladder-1k.cir -s rsparse
```
