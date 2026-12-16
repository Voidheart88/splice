# ngspice vs Splice: rd-ladder scaling results (2026-12-16)
#
# Environment: Windows, ngspice 45 (console build, SPARSE 1.3 solver) vs
# Splice feature/sparse-lu-phase2 (d8533fb, release build, SpliceSolver).
# Both timed end-to-end (parse + OP solve + output) via subprocess.
# Temperature aligned at 20 C; the V(N1) difference is the documented
# TNOM gap (ngspice scales IS from TNOM=27 C, Splice does not yet
# implement IS temperature scaling - see notes/todo.md).
#
# ladder | elements |  ngspice |  splice  | ratio
# --------+----------+----------+----------+------
#    1k   |    1 000 |   0.080s |   0.038s | 2.1x faster
#   10k   |   10 000 |   0.353s |   0.375s | 0.9x (6% slower)
#   20k   |   20 000 |   0.710s |   0.796s | 0.9x (12% slower)
#   50k   |   50 000 |   1.838s |   3.274s | 0.6x (78% slower)
#
# Notes:
# - Splice's 20k output writing is ~11% of its runtime (40k-column CSV);
#   the simulation alone is ~0.71s, level with ngspice.
# - History: with the pre-sparse solver the 1k diode ladder took 83.5 s
#   (2026-12-07 analysis); the sparse Phase-2 kernel brings the same solve
#   to 38 ms - a ~2200x improvement, and from 100-1000x slower than ngspice
#   to within 10% at 10-20k.
# - The gap at 50k (0.6x) reflects remaining per-Newton costs (assembly
#   stamping of 150k entries per iteration and the O(n) dense RHS/permute
#   passes), not the factorization.
