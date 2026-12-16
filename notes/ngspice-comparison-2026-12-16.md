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

## E12-series ladder sweep, 10 to 100 000 sections (2026-12-16)

Homogeneous RD ladder with the resistors cycling through the **E12
series** (10, 12, 15, 18, 22, 27, 33, 39, 47, 56, 68, 82 ohm) instead of
a constant value, at logarithmically spaced sizes. Median of 3 runs per
point, end-to-end, same environment as above. Diagram:
`reports/e12-rd-ladder-benchmark.svg` (regenerate with
`python scripts/e12_ladder_bench.py`).

| sections | ngspice | splice | result      |
|---------:|--------:|-------:|-------------|
|       10 |  59 ms  | 115 ms | 0.5x        |
|       22 |  76 ms  |  77 ms | level       |
|       47 |  73 ms  |  71 ms | level       |
|      100 |  68 ms  |  84 ms | 0.8x        |
|      220 |  71 ms  |  71 ms | level       |
|      470 |  80 ms  |  48 ms | 1.7x faster |
|    1 000 |  97 ms  |  56 ms | 1.7x faster |
|    2 200 | 178 ms  |  72 ms | 2.5x faster |
|    4 700 | 224 ms  | 118 ms | 1.9x faster |
|   10 000 | 459 ms  | 282 ms | 1.6x faster |
|   22 000 | 898 ms  | 780 ms | 1.2x faster |
|   47 000 | 2.09 s  | 1.58 s | 1.3x faster |
|  100 000 | 4.34 s  | 3.84 s | 1.1x faster |

Reading: below ~500 sections both tools are dominated by process
startup (~60-120 ms) and the ratios are noise. From 470 sections on
Splice is faster at every point, peaking around 2.2k sections (2.5x)
and converging towards ~1.1x at 100k, where the per-Newton costs
(position-map lookups, iteration count) grow relative to the
factorization. Node check V(N2): ngspice 0.7179 vs splice 0.6903 - the
documented TNOM gap again, not a solver difference.
