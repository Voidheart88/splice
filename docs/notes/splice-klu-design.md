# splice-klu design

`splice-klu` is the second, fully independent sparse LU solver of Splice,
selectable as `-s splice-klu` (`Solvers::SpliceKlu`). `SpliceSolver` (the
Gilbert-Peierls column kernel) stays the reference and default. The live
state of the work is in `../todo.md` under "MOS0 accuracy track" and the
solver comments.

## Pipeline

```
pattern -> BTF -> per-block ordering -> supernodal symbolic -> numeric panels -> solve
```

| Stage | File | What it does |
|---|---|---|
| BTF | `solver/splice_klu/btf.rs` | Hopcroft-Karp maximum transversal, then the Dulmage-Mendelsohn blocks (strongly connected components of the matching graph, Kosaraju, reverse-topological order). Structurally singular patterns stay one block. |
| Ordering | `solver/splice_klu/amd.rs` | Exact minimum-degree elimination with fill simulation per block, lazily invalidated binary heap for the pivot search. |
| Symbolic | `solver/splice_klu/symbolic.rs` | Structural elimination gives the exact `L`/`U` patterns; the elimination tree of `A^T A` and the fundamental supernode partition follow, with the exact row pattern and size of every dense panel. |
| Numeric | `solver/splice_klu/numeric.rs` | Left-looking dense panels: scatter the matrix block, subtract earlier panel updates (unit-lower solve + dense product), LU the diagonal block with threshold partial pivoting, store. Forward/backward supernodal substitution solves. |
| Solver | `solver/splice_klu/mod.rs` | `Solver` implementation, buffer ownership, permutations, pivot replay. |

## Numerics

- **Threshold partial pivoting**: keep the diagonal when
  `|a_ii| >= tau * max|column|` with `tau = 1e-3` (KLU's default). The sweep
  over `{0, 1e-3, 1e-2, 0.1, 1}` solves the reference system identically, so
  the default is the smallest threshold that keeps the structure stable.
- **Pivot replay**: the pivot sequence of the previous factorization is
  replayed; a replayed pivot below `tau * max|column|` falls back to the
  threshold search. This is the Newton-loop case (same pattern, new values).
- **Scalar-generic**: the kernel works over a `Scalar` trait (field
  operations plus a magnitude), implemented for `f64` and `Complex<f64>` -
  the AC path uses the same code.
- **Exact patterns**: the symbolic stage does the structural elimination
  rather than the loose etree reach bound - with the bound, a ladder got
  nearly dense panels (two orders of magnitude too slow).

## Zero-allocation contract

Every per-solve buffer is owned by the solver and reused: the permuted
column structures, row/column permutations, panels, pivot sequence, the
factorization workspace (panel, positions, U block, row intersection,
permutation scratch, diagonal and pivot buffers) and both right-hand sides.
The proof is a counting-allocator test (`splice_klu_alloc`): a second,
identical assemble-and-solve performs zero heap allocations.

## Benchmarks (release, warm solves)

| Circuit | `SpliceSolver` | `splice-klu` | Ratio |
|---|---|---|---|
| 30x30 mesh (900 nodes, fill-heavy) | ~7-13 ms | ~1.4 ms | **5-7x faster** |
| rd-ladder circuit (real MNA) | ~67 ms | ~61 ms | **1.11x faster** |
| Tridiagonal ladder (1000 nodes) | ~0.053 ms | ~0.16 ms | ~0.32x (3x slower) |

The mesh and rd-ladder gains come from BLAS-3-style dense panels; the pure chain consists of thousands of width-1 panels where the per-panel bookkeeping of the
supernodal kernel outweighs the tiny dense blocks - the documented deviation
(relaxed amalgamation was measured twice - before and after flat panel
storage - and was worse both times; flat panel storage itself improved the
ladder substantially). The benchmark interleaves both solvers round by
round and reports the per-solver minimum, so load spikes do not bias the
ratio. Reproduce with
`cargo test --release --lib splice_klu_bench -- --ignored --nocapture`.

## Accuracy

OP, TRAN and AC through the simulation pipeline match `FaerSolver` within
1e-9 (`solver_parity` tests); the numeric kernel has its own parity test on
a tridiagonal system and a stiff-conductance MNA system.

## Known limitations

- The ladder overhead above (ratio ~2x against the 10% target).
- Tiny BTF blocks are not yet solved by a dedicated dense-LU path - they
  pass through the supernodal panels like any other block.
- The complex path reuses the real pivot sequence per solve type (the real
  and complex factorizations keep separate caches).
