# Splice's Linear Solvers

## What actually happens in `SpliceSolver` and `splice-klu`

*Companion to `docs/notes/sparse-lu-design.md` and `docs/notes/splice-klu-design.md`.*

---

## The problem both solvers solve

Every Newton iteration of the simulator assembles a sparse linear system

$$J\,\delta x = -F(x)$$

over the circuit's MNA matrix and asks a solver backend for the step. The
matrix has two properties that shape everything below:

- **The pattern is fixed by the circuit topology.** Which $(i, j)$ entries can
  ever be non-zero is known from the elements' declared stamp indices before
  the first value arrives.
- **The values change every iteration** (and, in AC analysis, every frequency
  point) while the pattern stays the same.

Both in-house solvers therefore do their structural work exactly once
(`try_init`), keep every buffer for the lifetime of the simulation, and are
held to a **zero-allocation contract**: after warm-up, an assemble-and-solve
performs no heap allocation (proved by counting-allocator tests in
`splice_solver_alloc` and `splice_klu_alloc`).

### The shared interface

All backends implement the same trait (`src/solver/mod.rs`):

| Call | Purpose |
|---|---|
| `new(vars)` | allocate for an $n \times n$ system |
| `try_init(A, C)` | fix the real and complex sparsity patterns (once) |
| `insert_a / insert_b` | stamp one value into $A$ or $b$ |
| `solve / solve_cplx` | factorize in place and run the triangular solves |
| `clear_values / reset` | zero the values, keeping the structure |

A typestate (`SolverState<SO, Uninitialized | PatternReady>`) makes it a
compile error to solve before the pattern is initialized. The matrix is stored
in compressed sparse column (CSC) form with a position map from $(i, j)$ to
the value slot, so stamping is $O(1)$ per entry.

Both solvers are generic over a `Scalar` trait implemented for `f64` and
`Complex<f64>` - the AC path reuses the exact same code.

## `SpliceSolver`: the column kernel

`src/solver/splice_solver/` - Gilbert-Peierls sparse left-looking LU with
partial pivoting. This is the reference and the default (`-s splice`).

### Pipeline

```
pattern -> AMD ordering -> etree + column counts -> GP numeric LU -> triangular solves -> refinement
```

### Symbolic phase (once)

`symbolic.rs` orders the columns with approximate minimum degree (AMD) *with
fill simulation* on the pattern of $A + A^T$ (the ordering sees the symmetric
structure of the square), then builds the elimination tree with path
compression and derives upper bounds for the entry counts of $L$ and $U$.
These bound the storage exactly once; the numeric phase may never exceed
them.

### Numeric phase (per solve)

`numeric.rs` runs the classic Gilbert-Peierls algorithm, column by column:

```
for k in 0..n:
    top = reach(k)                # DFS over the graph of factored columns
    x = 0; scatter A(:, k) into x
    for i in topological order:
        x[i] /= pivot[i]; store L(i, k); x[i] = 0
        scatter L(:, i) into x     # symbolic step of column i
    pivot = argmax |x[i]| over non-pivoted rows   # partial pivoting
    store L(:, k) and U(k, :)
```

The *lazy row permutation* is the neat trick here: the stored $L$ keeps the
original row numbers and `pinv` re-interprets them at use time, so a pivot
swap never touches the already-stored factors.

### Refactorization: the Newton case

After the first full factorization the pivot sequence and, per column, the
elimination pattern in final position space are cached. Later solves with the
same pattern skip the reach, the sort and the pivot search entirely: they
scatter, reduce along the cached pattern and write the factors with the fixed
pivot on the diagonal. A pivot-magnitude check falls back to a fresh partial
pivoting when the reused sequence is numerically unusable. The assembled
stamp sequence is cached the same way, so unchanged triplet order skips the
position lookups.

### Solve and iterative refinement

```
x = P b    ->   L \ x   ->   U \ x   ->   Q x
```

all in place on pre-allocated buffers. One step of iterative refinement
follows: the residual $r = b - A x$ is rebuilt from the CSC pattern,
$A\,\delta = r$ is solved with the existing factors and $\delta$ is added to
$x$ - skipped when the residual is non-finite or already at round-off level.

### Character

Excellent on **chain-like** matrices (tridiagonal ladders, long device
stacks): there is no dense work, every column is processed independently. It
pays per-column graph searching, which mesh-heavy patterns make expensive.

## `splice-klu`: the supernodal solver

`src/solver/splice_klu/` - a KLU-style solver built around **dense panels**.
Selected with `-s splice-klu`.

### Pipeline

```
pattern -> BTF -> per-block AMD -> supernodal symbolic -> numeric panels -> solve
```

### Block triangular form (`btf.rs`)

First a maximum transversal (Hopcroft-Karp) finds a perfect matching of rows
to columns - i.e. it decides which diagonal entries can be used as pivots.
Then the Dulmage-Mendelsohn decomposition splits the matrix into strongly
connected components of the matching graph (Kosaraju), ordered
reverse-topologically. The result is a block lower-triangular form: solving
means solving each diagonal block in order, which shortens the dependencies
that fill-in has to propagate. Structurally singular patterns stay one block.

### Ordering (`amd.rs`)

Each block is reordered independently with exact minimum-degree elimination
including fill simulation, using a lazily invalidated binary heap for the
pivot search. Works on blocks that are often much smaller than the whole
matrix - the reason BTF comes first.

### Supernodal symbolic (`symbolic.rs`)

Structural elimination gives the **exact** $L/U$ patterns (not the loose
etree reach bound - with the bound a ladder produced nearly dense panels, two
orders of magnitude too slow). From the elimination tree of $A^T A$ the
algorithm forms the fundamental supernode partition, and records the exact
row pattern and size of every dense panel.

### Numeric (`numeric.rs`)

Supernodes are factored left-looking, one dense panel at a time:

- scatter the panel's matrix block,
- subtract the updates of earlier panels: a unit-lower solve plus a dense
  matrix product (BLAS-3-style - this is where the speed on meshes comes
  from),
- LU-factorize the diagonal block with **threshold partial pivoting**: keep
  the diagonal when $|a_{ii}| \ge \tau \cdot \max_j |a_{jk}|$ with
  $\tau = 10^{-3}$ (KLU's default; the sweep over
  $\tau \in \{0, 10^{-3}, 10^{-2}, 0.1, 1\}$ solved the reference system
  identically, so the default is the smallest stable threshold),
- store the panel.

The pivot sequence of the previous factorization is **replayed**; a replayed
pivot that falls below $\tau \cdot \max_j |a_{jk}|$ falls back to the
threshold search. That is the Newton-loop case: same pattern, new values.

### Solve

Forward/backward substitution with the supernodal blocks, applying the row
and column permutations of the BTF reordering.

### Character

Wins wherever the panels are **wide**: 2D/3D meshes and circuits whose blocks
are dense. Loses on pure chains, where the analysis produces thousands of
width-1 panels and the per-panel bookkeeping outweighs the tiny dense blocks.

## Who picks which solver?

`SolverSelector` (`src/solver/selector.rs`) resolves `-s auto` by running
BTF, AMD and the supernodal analysis on the pattern alone and looking at two
numbers:

$$\text{mean width} = \frac{n}{\#\text{supernodes}}, \qquad
\text{nnz per column} = \frac{\text{nnz}(L)}{n}$$

If `nnz_per_column > 5` or `mean_width >= 1.4` the supernodal solver is
chosen, otherwise the column kernel. The thresholds come from the measured
sparsity sweep (`splice_klu_bench`), which is why they are heuristics rather
than proofs.

## Measured behavior

From the design note (release builds, warm solves, interleaved runs):

| Circuit | `SpliceSolver` | `splice-klu` | Ratio |
|---|---|---|---|
| 30x30 mesh, 900 nodes | ~7-13 ms | ~1.4 ms | **5-7x faster** |
| rd-ladder (real MNA) | ~67 ms | ~61 ms | **1.11x faster** |
| tridiagonal ladder, 1000 nodes | ~0.053 ms | ~0.16 ms | ~0.32x |

The mesh gain is the dense-panel effect; the ladder loss is the width-1 panel
overhead. A scalar chain kernel inside the supernodal solver brought the
ladder to ~0.46x and the mesh to ~8x.

## What keeps them honest

- **Allocation proofs**: counting-allocator tests assert zero heap allocation
  on a warm solve (banded and fill-heavy systems).
- **Cross-solver parity**: OP, TRAN and AC results match `FaerSolver` within
  $10^{-9}$ (`solver_parity` tests).
- **Pattern completeness**: every position an element actually stamps must be
  declared in `get_stamp_indices` - a missing entry would silently drop a
  stamp and make the matrix singular (`pattern_completeness` tests).
- **Singular detection**: a zero pivot column reports `MatrixNonInvertible`.
- **Mutation testing**: both solvers are held above a 90% mutation score by
  the test suite; the remaining survivors are documented equivalents.

## Where the code lives

| Path | Role |
|---|---|
| `src/solver/mod.rs` | the `Solver` trait and the `Solvers` enum |
| `src/solver/system.rs` | typestate wrapper around a backend |
| `src/solver/splice_solver/` | `SpliceSolver`: pattern, symbolic (AMD/etree), GP numeric, refine |
| `src/solver/splice_klu/` | `SpliceKluSolver`: BTF, AMD, supernodal symbolic, panels, solve |
| `src/solver/selector.rs` | the `-s auto` heuristic |
| `src/solver/tests/` | unit tests, parity, allocation proofs, benchmarks |

For the algorithmic background,
`docs/papers/Algorithm_907_KLU_A_Direct_Sparse_Solver_for_Circu.pdf` (the
original KLU paper) and Davis, *Direct Methods for Sparse Linear Systems* are
the references both implementations follow.
