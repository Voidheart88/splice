# Residual plateau analysis (2026-12-21)

## Question

After pnjlim, OP gmin stepping and transient step shrinking, the corpus
stalls (26 -> 23 stalled pairs) still plateau instead of diverging. What keeps
the Newton iterate from converging once it is stuck?

## Instrumentation

The `profiling` trace (`src/sim/newton_profiling.rs`) now records, per Newton
iteration, additionally:

- `|dx|`: the norm of the accepted step,
- `alpha`: the line-search factor that was accepted, and whether the
  unconditional `alpha_min` fallback was used,
- `lin_res`: `‖A·x_new - b‖`, the residual of the accepted step against the
  assembled system (linear-solve accuracy), printed relative to `‖F(x)‖`.

No behavior changed; everything is behind the `profiling` feature.

## Measurement

Three corpus netlists at a 3000-iteration cap, stalling backend only, final
Newton solve of each run:

| netlist | solver | fallback steps | `\|dx\|` at plateau | `lin_res / ‖F‖` | residual |
|---|---|---:|---|---|---|
| `mixed-n22-e68` | splice | **99%** | 1.78e-8 (constant) | 2.9e-4 | 0.3632000, creeping **up** 1.1e-8/iter |
| `nonlinear-n21-e98` | splice-klu | **92%** | **exactly 0** | **1.0** | 7.1527827e-4, **bitwise frozen** from iteration 231 |
| `nonlinear-n21-e124` | splice | 63% | varies | up to 1e3-1e4 | ~1.17e-6, converges at iteration 1581 (cap 3000) |

## What it means

Two distinct mechanisms, both centered on the line search:

1. **Fallback coasting (all three).** The Armijo search rejects every trial
   (the smallest tried is `rho^19 ≈ 6e-5`), and the code then accepts
   `alpha_min = 1e-8` unconditionally. That step is 6000x smaller than the
   smallest rejected trial; in `mixed-n22-e68` it moves `x` by a constant
   `1.78e-8` along a Newton direction of norm ≈ 1.78 while the residual slowly
   *increases*. The iterate is not near a solution - it is marching along a
   non-descent direction.
2. **A broken linear solve (`nonlinear-n21-e98`).** The KLU solve returns a
   zero correction (`|dx| = 0`) while the residual is 7.15e-4, so
   `lin_res = ‖F‖`: the matrix (or the solve) is degenerate. The residual is
   bitwise frozen afterwards because `x` never changes.

For `mixed-n22-e68` the linear solve itself is accurate (2.9e-4 of `‖F‖`), so
its non-descent direction points at Jacobian inconsistency with the residual
(or a non-smooth residual), not at the solve.

## Jacobian consistency probe

At fallback iterations, the residual at `x + eps·d` is compared with the
Jacobian's prediction `‖F + eps·A·d‖`:

| netlist | eps | `‖F‖` | predicted | actual |
|---|---:|---|---|---|
| `mixed-n22-e68` | 1e-6 | 3.631664e-1 | 3.631660e-1 | 3.631675e-1 |
| `mixed-n22-e68` | 1e-4 | 3.631664e-1 | 3.631301e-1 | 3.632800e-1 |
| `nonlinear-n21-e98` | 1e-6 / 1e-4 | 7.152783e-4 | 7.152783e-4 | 7.152783e-4 |

- No gross Jacobian inconsistency: at `eps = 1e-6` the prediction is within
  ~4e-5 relative of the actual residual.
- But the descent margin is smaller than that error: the direction predicts a
  decrease of ~4e-6 while the actual residual *increases* by ~1.1e-5. The
  Newton direction is nearly orthogonal to `F`, and second-order terms flip
  the sign already at `eps = 1e-4`.
- The e98 probe is vacuous (`d = 0`): the defect there is the zero linear
  correction recorded above, not Jacobian consistency.

## Next options

- **Line search**: on failure, never accept a non-improving step - keep the
  best trial (smallest residual) or stop instead of coasting at `alpha_min`.
- **Linear solve**: detect `|dx| = 0` with `‖F‖ > 0` and retry with gmin
  augmentation (the OP homotopy idea, applied to a failed solve).
- **Jacobian consistency**: finite-difference the residual along `dx` at the
  stalled `x` and compare with `A·dx` - distinguishes a stamp bug from
  pnjlim's non-chain-rule Jacobian.
