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

## Resolution (2026-12-21)

### Step 0 trace (committed 121e7b5)

The failing backend's final Newton solve, traced per netlist:

- `mixed-n22-e68` (splice): argmax frozen at node `16` (V), `|dx| = 1.78e-8`
  constant. The `alpha_min` fallback starts at iteration 25, right after
  iteration 24 accepted only `alpha = 0.01008` after 9 backtracks; the
  residual creeps up from `3.631664e-1` while `lin_res` stays at `2.9e-4` of
  `‖F‖` - an accurate solve with a non-descent direction.
- `nonlinear-n21-e98` (splice-klu): argmax node `6` (V). `|dx|` collapses to
  `1.3e-10` at iteration 230 with `lin_res = ‖F‖`, then is exactly 0 from
  iteration 231 on: the Jacobian is numerically singular.
- `nonlinear-n21-e124` (splice): converges at 1581. In the last window the
  argmax is `V1#branch` (A) in 97 of 100 iterations, and the fallback steps
  carry `lin_res` up to `1e6 x ‖F‖`.

### Step 1 only (honest fallback + zero guard)

Corpus at the 20k cap: pair buckets `slow 42 / stalled 0 / diverging 8`,
converged (ok) pairs 21 (old note table: 24). Six previously converging
pairs aborted early, `nonlinear-n21-e124` splice among them; 3 pairs newly
converged; no run reached the cap any more, so the fail-fast works. Conclusion:
refusing non-improving steps alone regresses - direction repair is required.

### Step 2 (LM damping retry, full-diagonal pattern, refinement)

- **Levenberg-Marquardt damping retry**: a failed direction is retried on
  `(A + lambda*max_diag*I) d = -F` with `b` shifted by `lambda*max_diag*x`,
  `lambda = 1e-3 .. 1` (`1e-3, 1e-2, 1e-1, 1`). Large `lambda` tends to the
  descent direction `-F` and regularizes ill-conditioned solves.
- **Full-diagonal real pattern**: every diagonal is structurally present, so
  the shift also lands on branch-current rows.
- **`SpliceSolver` one-step iterative refinement**: recovers the digits the
  plain LU loses. `nonlinear-n21-e124` splice aborted with a plain-step
  `lin_res` of ~`4e2 x ‖F‖` while `splice-klu` converged.

### Final corpus

20k cap, 50 pairs, from the `/tmp/opencode/corpus_step2.csv` measurement:
pair buckets `slow 45 / stalled 5 / diverging 0`; converged pairs 41
(splice 23, splice-klu 18); netlist rollup `slow 21 / stalled 3 /
unsolvable 1`.

| netlist                                      |          splice |       splice-klu | rollup |
|----------------------------------------------|-----------------|------------------|--------|
| mixed-n21-e107-s2955841934051304511.cir      |           ok(1) |            ok(1) | slow |
| nonlinear-n21-e124-s14972116422734286433.cir |         ok(205) |          ok(244) | slow |
| nonlinear-n21-e98-s14972116422734330977.cir  |         ok(231) |          ok(293) | slow |
| mixed-n22-e68-s2955841934051365951.cir       |           ok(1) |     err(slow,42) | slow |
| mixed-n22-e106-s2955841934051350079.cir      |           ok(1) |            ok(1) | slow |
| nonlinear-n22-e120-s14972116422734216545.cir |         ok(175) |          ok(222) | slow |
| nonlinear-n22-e127-s14972116422734335329.cir |         ok(224) |          ok(274) | slow |
| nonlinear-n22-e26-s14972116422734129505.cir  |         ok(112) |          ok(112) | slow |
| nonlinear-n22-e35-s14972116422734141793.cir  |         ok(103) | err(stalled,707) | stalled |
| nonlinear-n22-e37-s14972116422734377825.cir  |         ok(111) |   err(slow,1723) | slow |
| nonlinear-n22-e41-s14972116422734258529.cir  |         ok(190) | err(stalled,20000) | stalled |
| nonlinear-n22-e42-s14972116422734306145.cir  |         ok(197) |          ok(197) | slow |
| mixed-n23-e35-s2955841934051294271.cir       |          ok(78) |           ok(78) | slow |
| mixed-n23-e70-s2955841934051408703.cir       |           ok(1) |            ok(1) | slow |
| mixed-n23-e99-s2955841934051330367.cir       |           ok(1) |            ok(1) | slow |
| mixed-n24-e30-s2955841934051351871.cir       |          ok(83) | err(stalled,20000) | stalled |
| nonlinear-n24-e102-s14972116422734236769.cir |         ok(217) |          ok(269) | slow |
| mixed-n25-e101-s2955841934051426111.cir      |           ok(1) |            ok(1) | slow |
| mixed-n25-e132-s2955841934051342143.cir      |    err(slow,35) |            ok(1) | slow |
| nonlinear-n26-e36-s14972116422734154849.cir  |         ok(182) |    err(slow,279) | slow |
| mixed-n27-e103-s2955841934051271231.cir      |           ok(1) |            ok(1) | slow |
| mixed-n27-e39-s2955841934051281471.cir       |           ok(2) |            ok(2) | slow |
| mixed-n28-e50-s2955841934051418687.cir       |          ok(83) |           ok(83) | slow |
| mixed-n29-e34-s2955841934051356735.cir       | err(stalled,20000) | err(stalled,20000) | unsolvable |
| mixed-n29-e38-s2955841934051362879.cir       |          ok(83) |           ok(83) | slow |

`ok(iters)` = converged in `iters` iterations; `err(bucket,iters)` = aborted
or capped with that bucket. Both target netlists converge on both backends:
`nonlinear-n21-e124` splice 205 / splice-klu 244; `nonlinear-n21-e98`
splice 231 / splice-klu 293.

### Deltas

- vs the old note table: 24 -> 41 converged pairs.
- vs Step 1: 22 pairs improved, and exactly one genuinely previously
  converging pair regressed - `mixed-n24-e30` splice-klu `ok(83) ->
  stalled(20000)`.
- Four more pairs that were already failing in Step 1 now abort later or
  stall: `mixed-n29-e34` (both backends), `nonlinear-n22-e35` klu and
  `nonlinear-n22-e41` klu.
- `nonlinear-n22-e37` klu runs much longer before aborting (50 -> 1723
  iterations, still bucket `slow`, not converged).

### Known trade-off (measured)

The full-diagonal chain changes splice-klu's pivot order even at
`lambda = 0`. Without the chain the corpus converges 38 pairs instead of 41:
`mixed-n24-e30` klu, `nonlinear-n22-e35` klu and `nonlinear-n26-e36` klu are
fixed, but six klu pairs break (`mixed-n23-e35`, `mixed-n27-e103`,
`mixed-n27-e39`, `nonlinear-n21-e98`, `nonlinear-n22-e127`,
`nonlinear-n22-e26`). Keeping the chain is the better aggregate (41 vs 38
converged pairs).

Two follow-up experiments on the `mixed-n24-e30` klu regression were tried and
falsified:

- **Bounded iterative refinement in `splice-klu`** (up to 4 residual-guarded
  steps): the first correction doubles the residual (`1.079e8 -> 2.158e8`), so
  the LU is not a contraction for this matrix; it also regressed
  `mixed-n23-e35` klu from slow convergence to failure. Reverted.
- **Stricter pivot thresholds** (tau `1e-2` and `1e-1`): the `mixed-n24-e30`
  trace is byte-identical at all thresholds (first solve `lin_res` still
  `2.158e8`); the only measurable cost is more Newton iterations on
  `nonlinear-n21-e98` klu (293 -> 436 -> 525). Threshold restored to `1e-3`.

The regression is accepted as a documented trade-off (41 converged pairs with
the chain vs 38 without it), signed off by the user; a deeper splice-klu
BTF/matching rework that ignores synthetic diagonals remains the open
follow-up.

## Conclusion

The stall is a compound failure - coasting `alpha_min` fallback, zero or
singular linear corrections, and a linear-solve error above the residual norm.
It is addressed by the honest line search, the LM damping retries and the
iterative refinement. Five `stalled` pairs remain in the corpus.
