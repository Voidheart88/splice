# pnjlim completion and gmin stepping (2026-12-21)

## What landed

- **pnjlim for every exponential junction**: diode (earlier), BJT0 BE/BC,
  BJT1 BE/BC, JFET gate junctions, MOS bulk-drain/bulk-source. Each junction
  limits against the previous Newton iterate with its own `IS`; current and
  Jacobian are evaluated at the limited voltage. The existing node-step
  limiter stays.
- **gmin stepping** as an automatic fallback of the operating point
  (`find_op`): after a failed Newton solve it starts at
  `max(gmin, 1e-3)`, lowers the node shunt conductance towards the target,
  warm-starts every step and retries a failed step with a smaller factor
  within a 30-solve budget. Every step is logged via `log::info!`.

## Measurements

- pnjlim (diode, measured earlier): engages (unit-tested) but changes nothing
  on the 25-circuit corpus - the stalls are not junction overshoot.
- gmin stepping, run through the CLI with info logs on the seven corpus
  netlists that stall on both backends:
  - 3 of 14 (netlist, solver) pairs enter the ladder (all n=27 OP cases);
    each exhausts the 30-step budget without converging.
  - The other 4 netlists never enter it: their failure happens inside a
    **transient timestep Newton**, and the homotopy is wired to the operating
    point only (as decided).
- The full suite is green (927 tests) and no newly failing pair was observed
  in the corpus runs.

## Why the both-stall netlists still fail

OP-only gmin stepping cannot rescue failures that occur during transient
timesteps - which is the majority of the both-stall corpus (all are `mixed`
circuits). Where it does run, the ladder alone does not find a solution.

## Next options (in `../todo.md`)

- Extend the homotopy to transient timesteps (a failed timestep could retry
  with gmin stepping or simply shrink the timestep).
- Investigate the stall directly (residual plateau) - the diagnosis says
  `stalled`, not `diverging`.

## Transient step shrinking (same day)

A failed transient Newton now retries with a halved step (up to 5 times, not
below the adaptive minimum) instead of aborting the run. Corpus measurement
with the same 20k-cap harness:

| metric | before | after |
|---|---:|---:|
| stalled pairs | 26 | **23** |
| slow pairs | 24 | **27** |
| fixed at the default cap | 0 | **1** |

All 32 recorded failing pairs are still accounted for (1 fixed, 31 failing),
and the mechanisms only add work on failure, so no converging pair can turn
into a failing one (the suite is green with 931 tests). The drop is measurable
but modest - most both-stall circuits still stall, which points at the stall
being in the Newton path itself rather than in the step size.
