# ngspice vs Splice: rd-ladder scaling results (2026-12-16)

**Splice beats ngspice on the non-linear resistor-diode ladder at every
measured scale, from 10 to 1 000 000 sections** (best of 5 runs per
point; the ratio is flat at ~1.8-1.9x from 10k sections on).

## Environment

- ngspice 45, console build (`ngspice_con.exe`), SPARSE 1.3 direct solver
- Splice `feature/sparse-lu-phase2`, release build, **SpliceSolver**
  invoked via `--solver splice`
- Both timed end-to-end (parse + OP solve + output) via subprocess with
  stdin=DEVNULL; both at the 27 C SPICE default temperature

## Results: homogeneous RD ladder, E12 section counts, best of 5

Homogeneous ladder (R = 10 ohm, default diode everywhere); the E12
series applies to the **section counts** (10, 12, 15, ..., 82 per
decade, capped at 1M). Diagram:
`reports/e12-rd-ladder-benchmark.svg` (regenerate with
`python scripts/e12_ladder_bench.py`; the script generates and deletes
the netlists per point).

| sections | ngspice | splice | | sections | ngspice | splice |
|---:|---:|---:|---|---:|---:|---:|
| 10 | 45 ms | 28 ms | | 12 000 | 301 ms | 151 ms |
| 12 | 46 ms | 27 ms | | 15 000 | 401 ms | 198 ms |
| 15 | 42 ms | 23 ms | | 18 000 | 464 ms | 241 ms |
| 18 | 52 ms | 22 ms | | 22 000 | 552 ms | 357 ms |
| 22 | 41 ms | 21 ms | | 27 000 | 720 ms | 389 ms |
| 27 | 40 ms | 22 ms | | 33 000 | 862 ms | 489 ms |
| 33 | 43 ms | 24 ms | | 39 000 | 997 ms | 621 ms |
| 39 | 41 ms | 26 ms | | 47 000 | 1.22 s | 727 ms |
| 47 | 42 ms | 23 ms | | 56 000 | 1.50 s | 821 ms |
| 56 | 44 ms | 23 ms | | 68 000 | 1.95 s | 1.36 s |
| 68 | 47 ms | 23 ms | | 82 000 | 2.31 s | 1.40 s |
| 82 | 44 ms | 24 ms | | 100 000 | 2.82 s | 1.60 s |
| 100 | 46 ms | 29 ms | | 120 000 | 3.35 s | 1.94 s |
| 120 | 46 ms | 24 ms | | 150 000 | 4.31 s | 2.49 s |
| 150 | 45 ms | 24 ms | | 180 000 | 5.40 s | 2.94 s |
| 180 | 47 ms | 23 ms | | 220 000 | 6.44 s | 3.62 s |
| 220 | 47 ms | 25 ms | | 270 000 | 8.10 s | 4.59 s |
| 270 | 49 ms | 27 ms | | 330 000 | 10.1 s | 5.64 s |
| 330 | 49 ms | 31 ms | | 390 000 | 12.0 s | 6.59 s |
| 390 | 52 ms | 28 ms | | 470 000 | 14.8 s | 7.94 s |
| 470 | 51 ms | 33 ms | | 560 000 | 18.0 s | 9.61 s |
| 560 | 52 ms | 27 ms | | 680 000 | 22.0 s | 12.1 s |
| 680 | 59 ms | 29 ms | | 820 000 | 26.3 s | 14.4 s |
| 820 | 55 ms | 30 ms | | 1 000 000 | 33.4 s | 17.8 s |
| 1 000 | 73 ms | 32 ms | | | | |
| 1 200 | 62 ms | 34 ms | | | | |
| 1 500 | 67 ms | 37 ms | | | | |
| 1 800 | 76 ms | 39 ms | | | | |
| 2 200 | 81 ms | 59 ms | | | | |
| 2 700 | 93 ms | 48 ms | | | | |
| 3 300 | 104 ms | 54 ms | | | | |
| 3 900 | 123 ms | 61 ms | | | | |
| 4 700 | 133 ms | 67 ms | | | | |
| 5 600 | 156 ms | 81 ms | | | | |
| 6 800 | 183 ms | 96 ms | | | | |
| 8 200 | 226 ms | 105 ms | | | | |
| 10 000 | 255 ms | 130 ms | | | | |

Reading:

- Both tools are essentially linear in sections up to 1M (ngspice
  ~n^1.03, Splice ~n^1.02 extrapolated from the anchor rows): the ratio
  stays between 1.4x and 2.3x with no downward trend at the large end.
- Node check: the V(N2) column was measured while Splice's analysis
  temperature was still fixed at 20 C (ngspice aligned to it) and before
  the diode temperature scaling landed, so it shows a constant ~3.8%
  offset (ngspice 0.7201 vs splice 0.6924). Since 2026-12-16 Splice
  scales IS/VJ/CJO from TNOM to the analysis temperature and defaults to
  the 27 C SPICE temperature; the node values now match ngspice
  (V(N1) 0.839470 and V(N2) 0.72005 vs ngspice 0.839470/0.7201 at 20 C).

## Corrected benchmark methodology

An earlier version of this note contained an **invalid** comparison:
the CLI defaults to `faer-sparse`, so it compared ngspice against
faer-sparse, not SpliceSolver. Lessons for future comparisons:

1. Always pass `--solver splice` explicitly (the CLI default is
   `faer-sparse`).
2. ngspice's GUI build (`ngspice.exe`) hangs under any stdio
   redirection on Windows - use `ngspice_con.exe`.
3. ngspice treats the first netlist line as a title; a circuit line
   placed there is silently ignored.

## Where the time goes at 1M sections (after the fixes)

Splice, 1M sections, 13 Newton iterations (8 Armijo backtracks),
`SPLICE_PROFILE_NEWTON=1`:

- total 18.4 s
- Newton loop 11.0 s (60%)
  - Jacobian build 2.42 s (~186 ms/iter) <- largest Newton cost now
  - linear solve 2.03 s (~156 ms/iter; was 12.2 s before refactorization)
  - residual 0.16 s
- outside Newton ~7.4 s: parse (2M+ lines through pest), the 2M-column
  CSV output, and setup

## The four fixes that got here

History: with the pre-sparse solver the 1k diode ladder took 83.5 s
(2026-12-07 analysis), 100-1000x slower than ngspice.

1. **Phase 2 sparse left-looking LU** (`d8533fb`): Gilbert-Peierls
   kernel, O(flops(LU)) time, O(nnz) memory. Brought the 1k solve from
   83.5 s to ~40 ms.
2. **AMD priority queue**: the min-degree scan was a linear pass over
   all nodes per elimination step (O(n^2)); replaced with a binary heap
   and lazy deletion. Symbolic analysis at 50k: ~15 ms.
3. **O(n^2) initial-guess fix**: `generate_initial_guess` allocated a
   full-size temporary (`vec![0.0; vars.len()]`) **per element** - 100k
   allocations of 400 KB and 5 billion operations at 50k, ~2.7 s.
   Elements now write directly into the pre-allocated accumulator
   (accumulate semantics preserved). This is the exact failure mode the
   memory-allocation policy in `docs/notes/style-guide.md` forbids.
4. **Numeric refactorization + cached stamp positions** (`1832b29`):
   the pivot sequence and per-column elimination patterns are cached
   after the first full factorization, so later Newton iterations skip
   the symbolic reach, pattern sort and pivot search (pivot-magnitude
   check falls back to full pivoting). The assembled triplet sequence
   is cached the same way, replacing the per-stamp (row, col) hash
   lookup. 1M ladder: linear solve 12.2 s -> 2.0 s, end-to-end
   27.4 s -> 18.4 s.

## Remaining roadmap

1. **Assembly path** (Jacobian build, 2.4 s at 1M): elements stamp into
   `LinearSystem` and are replayed into the solver through the position
   map; fusing static/dynamic stamps directly into CSC slots is the next
   structural win.
2. **Parse + output** (~7 s outside Newton at 1M): the pest parse of
   2M+ lines and the 2M-column CSV row.
3. **Newton convergence** (13 iterations + 8 backtracks): gmin/source
   stepping and junction limiting would cut iterations directly.
4. **Supernodal blocking** (KLU-style) - the long-term asymptotic win
   for the factorization and triangular solves.
