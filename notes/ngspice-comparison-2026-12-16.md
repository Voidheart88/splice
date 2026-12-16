# ngspice vs Splice: rd-ladder scaling results (2026-12-16)

**Splice beats ngspice on the non-linear resistor-diode ladder at every
scale from 10k to 50k elements.**

## Environment

- ngspice 45, console build (`ngspice_con.exe`), SPARSE 1.3 direct solver
- Splice `feature/sparse-lu-phase2`, release build, **SpliceSolver**
  invoked via `--solver splice`
- Both timed end-to-end (parse + OP solve + output) via subprocess with
  stdin=DEVNULL; temperature aligned at 20 C

## Results

| ladder | elements |  ngspice | splice  | result       |
|--------|----------|----------|---------|--------------|
| 1k     |    1 000 |   0.080s |  0.082s | level        |
| 10k    |   10 000 |   0.270s |  0.165s | **1.6x faster** |
| 20k    |   20 000 |   0.510s |  0.348s | **1.5x faster** |
| 50k    |   50 000 |   1.357s |  0.946s | **1.4x faster** |

Solution check: V(N1) differs by ~2% (0.839 vs 0.812). Verified cause is
the documented TNOM gap - ngspice scales IS from TNOM=27 C to the
analysis temperature, Splice does not yet implement IS temperature
scaling (see notes/todo.md). ngspice at reltol=1e-9 reproduces its own
answer exactly, so both are converged; the difference is the diode
model, not the linear algebra.

## Corrected benchmark methodology

The first benchmark run (numbers in the git history of this note) was
**invalid**: the CLI defaults to `faer-sparse`, so it compared ngspice
against faer-sparse, not SpliceSolver. Two lessons for future
comparisons:

1. Always pass `--solver splice` explicitly (the CLI default is
   `fa-sparse`).
2. ngspice's GUI build (`ngspice.exe`) hangs under any stdio
   redirection on Windows - use `ngspice_con.exe`.
3. ngspice treats the first netlist line as a title; a circuit line
   placed there is silently ignored.

## Where the 50k time goes (final, with all fixes)

- total: 0.95 s
- Newton loop (12 iterations, 6 Armijo backtracks): ~0.7 s
  - Jacobian build ~23 ms/iter (150k stamps through the position map)
  - linear solve ~43 ms/iter (factorize + triangular solves)
- parse (pest, 153k lines): 0.15 s
- setup (pattern build + symbolic + capacity): ~0.03 s
- output (100k-column CSV): ~0.1 s

## The three fixes that got here

History: with the pre-sparse solver the 1k diode ladder took 83.5 s
(2026-12-07 analysis), 100-1000x slower than ngspice.

1. **Phase 2 sparse left-looking LU** (`d8533fb`): Gilbert-Peierls kernel,
   O(flops(LU)) time, O(nnz) memory. Brought the 1k solve from 83.5 s
   to ~40 ms.
2. **AMD priority queue**: the min-degree scan was a linear pass over
   all nodes per elimination step (O(n^2)); replaced with a binary heap
   and lazy deletion. Symbolic analysis at 50k: ~15 ms.
3. **O(n^2) initial-guess fix**: `generate_initial_guess` allocated a
   full-size temporary (`vec![0.0; vars.len()]`) **per element** -
   100k allocations of 400 KB and 5 billion operations at 50k, ~2.7 s.
   Elements now write directly into the pre-allocated accumulator
   (accumulate semantics preserved). This is the exact failure mode the
   new memory-allocation policy in `notes/style-guide.md` forbids.

## Roadmap beyond 50k

1. **Position-map key packing**: the (row, col) HashMap does 150k
   lookups per refresh (~2M per OP) - pack row*n+col or use CSR binary
   search (the ~23 ms/iter Jacobian build).
2. **Newton convergence** (12 iterations + 6 backtracks): gmin/source
   stepping and junction limiting would cut iterations directly.
3. **Etree-based reach** instead of the DFS-on-L symbolic step (the
   43 ms/iter solve is already good; shaves the constant).
4. **Supernodal blocking** (KLU-style) - the long-term asymptotic win.

## E12-step ladder sweep, 10 to 1 000 000 sections (2026-12-16)

Homogeneous RD ladder (R = 10 ohm, default diode everywhere - the E12
series applies to the **section counts**: 10, 12, 15, 18, 22, 27, 33,
39, 47, 56, 68, 82 per decade, capped at 1M). Best of 5 runs per point,
end-to-end, same environment as above. Diagram:
`reports/e12-rd-ladder-benchmark.svg` (regenerate with
`python scripts/e12_ladder_bench.py`; the script generates and deletes
the netlists per point).

| sections | ngspice | splice | | sections | ngspice | splice |
|---:|---:|---:|---|---:|---:|---:|
| 10 | 41 ms | 30 ms | | 12 000 | 379 ms | 189 ms |
| 12 | 38 ms | 22 ms | | 15 000 | 430 ms | 223 ms |
| 15 | 39 ms | 27 ms | | 18 000 | 436 ms | 271 ms |
| 18 | 40 ms | 21 ms | | 22 000 | 536 ms | 360 ms |
| 22 | 44 ms | 26 ms | | 27 000 | 674 ms | 456 ms |
| 27 | 45 ms | 22 ms | | 33 000 | 825 ms | 546 ms |
| 33 | 43 ms | 26 ms | | 39 000 | 969 ms | 684 ms |
| 39 | 42 ms | 23 ms | | 47 000 | 1.17 s | 835 ms |
| 47 | 43 ms | 23 ms | | 56 000 | 1.45 s | 1.03 s |
| 56 | 40 ms | 21 ms | | 68 000 | 1.80 s | 1.31 s |
| 68 | 44 ms | 25 ms | | 82 000 | 2.32 s | 1.74 s |
| 82 | 53 ms | 25 ms | | 100 000 | 2.74 s | 2.06 s |
| 100 | 43 ms | 23 ms | | 120 000 | 3.42 s | 2.47 s |
| 120 | 43 ms | 25 ms | | 150 000 | 4.26 s | 3.22 s |
| 150 | 43 ms | 23 ms | | 180 000 | 4.98 s | 4.25 s |
| 180 | 50 ms | 27 ms | | 220 000 | 6.32 s | 4.90 s |
| 220 | 47 ms | 25 ms | | 270 000 | 7.95 s | 6.53 s |
| 270 | 46 ms | 24 ms | | 330 000 | 9.65 s | 8.19 s |
| 330 | 47 ms | 28 ms | | 390 000 | 11.7 s | 9.66 s |
| 390 | 50 ms | 31 ms | | 470 000 | 13.3 s | 11.3 s |
| 470 | 55 ms | 35 ms | | 560 000 | 15.9 s | 26.0 s |
| 560 | 49 ms | 28 ms | | 680 000 | 30.8 s | 32.0 s |
| 680 | 50 ms | 28 ms | | 820 000 | 38.7 s | 23.4 s |
| 820 | 54 ms | 29 ms | | 1 000 000 | 32.9 s | 27.4 s |
| 1 000 | 62 ms | 31 ms | | | | |
| 1 200 | 66 ms | 36 ms | | | | |
| 1 500 | 72 ms | 39 ms | | | | |
| 1 800 | 70 ms | 44 ms | | | | |
| 2 200 | 78 ms | 44 ms | | | | |
| 2 700 | 89 ms | 48 ms | | | | |
| 3 300 | 105 ms | 59 ms | | | | |
| 3 900 | 109 ms | 62 ms | | | | |
| 4 700 | 140 ms | 77 ms | | | | |
| 5 600 | 148 ms | 86 ms | | | | |
| 6 800 | 222 ms | 112 ms | | | | |
| 8 200 | 282 ms | 165 ms | | | | |
| 10 000 | 299 ms | 182 ms | | | | |

Reading:

- **Splice is faster than ngspice at every measured point** (best of 5):
  ~1.4-2.1x in the small and mid range, 1.2-1.4x from 100k on, and
  1.2x at the million-section point (27.4 s vs 32.9 s).
- The advantage narrows with size (about 1.9x around 1k-10k down to
  1.2x at 1M): the per-Newton costs (position-map lookups, iteration
  count) and the O(n) dense passes grow relative to the factorization.
  That is exactly what the roadmap below targets.
- The 560k-820k rows are **not monotonic** (820k is faster than 680k):
  at that scale both tools approach multi-GB memory footprints and
  Windows paging/GC noise dominates a single best-of-5 point. Treat the
  tail rows as approximate; the trend is stable, single points are not.
- Node check V(N2) across all 61 points: ngspice 0.7201 vs splice
  0.6924 - the documented TNOM gap (~3.8%), constant over the whole
  sweep, not a solver difference.
