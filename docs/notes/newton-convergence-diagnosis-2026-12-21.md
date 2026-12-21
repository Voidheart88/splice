# Newton convergence diagnosis (2026-12-21)

## Question

Why do ~7% of nonlinear solves hit the iteration cap - is it slow
convergence, a limit cycle, or divergence? The answer decides whether the
fix is step control, junction limiting or a solver portfolio.

## Method

- **Corpus**: 25 netlists in `src/tests/convergence/netlists/` with
  `corpus.csv` (columns `splice_failed,klu_failed`): the smallest failing
  circuits from the Monte Carlo batches, balanced 9 splice-only / 9
  splice-klu-only / 7 both, n = 21-27.
- **Harness** (throwaway, deleted after this record): for every corpus
  netlist it first asserted that each recorded failure still reproduces
  at the default cap, then reran both backends with
  `SimulationOption::MaxIter(20_000)` and read the per-iteration residual
  history from the `profiling` feature (`residual_history()`).
- **Buckets**: `slow` = converged within the cap (or still decreasing at
  it); `stalled` = residual change below 1% over the last 100 iterations;
  `diverging` = residual grew over that window. A netlist whose backends
  both cap without decrease is reported as `unsolvable` (provisional).

## Results

```
netlist                                              splice       splice-klu       rollup
mixed-n21-e107-s2955841934051304511.cir               slow(1)          slow(1)         slow
nonlinear-n21-e124-s14972116422734286433.cir        slow(1581)        slow(199)         slow
nonlinear-n21-e98-s14972116422734330977.cir           slow(231)   stalled(20000)      stalled
mixed-n22-e68-s2955841934051365951.cir          stalled(20000)   stalled(20000)   unsolvable
mixed-n22-e106-s2955841934051350079.cir               slow(1)          slow(1)         slow
nonlinear-n22-e120-s14972116422734216545.cir        slow(16116)        slow(175)         slow
nonlinear-n22-e127-s14972116422734335329.cir          slow(224)   stalled(20000)      stalled
nonlinear-n22-e26-s14972116422734129505.cir           slow(112)   stalled(20000)      stalled
nonlinear-n22-e35-s14972116422734141793.cir           slow(103)   stalled(20000)      stalled
nonlinear-n22-e37-s14972116422734377825.cir           slow(111)   stalled(20000)      stalled
nonlinear-n22-e41-s14972116422734258529.cir           slow(190)   stalled(20000)      stalled
nonlinear-n22-e42-s14972116422734306145.cir           slow(197)   stalled(20000)      stalled
mixed-n23-e35-s2955841934051294271.cir          stalled(20000)   stalled(20000)   unsolvable
mixed-n23-e70-s2955841934051408703.cir          stalled(20000)          slow(1)      stalled
mixed-n23-e99-s2955841934051330367.cir          stalled(20000)          slow(1)      stalled
mixed-n24-e30-s2955841934051351871.cir                slow(83)         slow(83)         slow
nonlinear-n24-e102-s14972116422734236769.cir          slow(217)   stalled(20000)      stalled
mixed-n25-e101-s2955841934051426111.cir         stalled(20000)          slow(1)      stalled
mixed-n25-e132-s2955841934051342143.cir         stalled(20000)          slow(1)      stalled
nonlinear-n26-e36-s14972116422734154849.cir           slow(184)   stalled(20000)      stalled
mixed-n27-e103-s2955841934051271231.cir               slow(1)   stalled(20000)      stalled
mixed-n27-e39-s2955841934051281471.cir          stalled(20000)   stalled(20000)   unsolvable
mixed-n28-e50-s2955841934051418687.cir          stalled(20000)   stalled(20000)   unsolvable
mixed-n29-e34-s2955841934051356735.cir          stalled(20000)   stalled(20000)   unsolvable
mixed-n29-e38-s2955841934051362879.cir          stalled(20000)   stalled(20000)   unsolvable

pair buckets:   {"slow": 24, "stalled": 26}
netlist rollup: {"slow": 5, "stalled": 14, "unsolvable": 6}
```

## Findings

1. **No divergence anywhere.** Every failure is a stall or plain slowness -
   the residual never ran away.
2. **Half the pairs converge with the larger cap** (24/50). The 1000 cap is
   part of the story: one splice case needed 16 116 iterations.
3. **The stalls are one-sided.** `splice-klu` stalls at 20k iterations on
   many small nonlinear circuits where `splice` converges in 100-200
   iterations (8 of the 25 netlists show exactly that pattern). The reverse
   direction also exists but is rarer.
4. **Six circuits stall for both backends without any decrease** - the
   `unsolvable` candidates; they need a hand check before being called
   ill-posed.
5. Caveat: for TRAN netlists the recorded count belongs to the final
   Newton solve, so only the OP netlists give meaningful per-solve counts.
   A converged run's bucket is an outcome, not a count.

## Representative netlists

- **slow**: `nonlinear-n22-e120-s14972116422734216545.cir` - splice needs
  16 116 iterations at 20k, splice-klu only 175.
- **stalled**: `nonlinear-n22-e26-s14972116422734129505.cir` - splice
  converges in 112 iterations, splice-klu stalls all 20k.
- **unsolvable** (provisional): `mixed-n22-e68-s2955841934051365951.cir` -
  both backends stall without decrease.
- **diverging**: empty - no representative.

## Recommendation

- The majority rollup bucket is **stalled** (14/25) → device-level
  junction limiting (`pnjlim`) and better damping are the primary fix.
- The one-sided stalls justify the previously parked **backend retry /
  portfolio**: aborting a stalled attempt early and retrying on the other
  backend would have rescued most of these circuits.
- The "slow" half suggests revisiting the default iteration cap or the
  convergence tolerances as a cheap follow-up.
- The six both-stall netlists go on the hand-check list.

## Follow-ups

- `docs/todo.md` - "Backend robustness & selection".
- Corpus and manifest stay committed in `src/tests/convergence/`; rerun
  by writing a harness against them (the throwaway one was deleted).
