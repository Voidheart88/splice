# Design: Allocation-Free Sparse LU Solver

**Status:** Phase 1 (dense numeric kernel) is implemented, integrated and
verified; see section 6. Phase 2 (sparse left-looking kernel) remains future
work. The phase-2 sections below are the design for that step.

**Goal:** a sparse LU solver owned by Splice that never allocates after
initialization. It must implement the existing `Solver` trait and support
either a functional API (`solve(&LinearSystem) -> &[Numeric]`) or an in-place
one (`solve_in_place(&mut [Numeric])`), with all storage owned by the solver.

**Reference:** Davis, *Direct Methods for Sparse Linear Systems* (SIAM 2006),
chapter 4-6 (`cs_sqr`, `cs_lu`, `cs_lsolve`, `cs_usolve`, `cs_ipvec`).

## 1. What is necessary

Everything a solve needs must exist before the first solve:

1. **A fixed matrix pattern.** The element sparsity union
   (`Element::get_stamp_indices`) already provides `(row, col)` pairs at
   `try_init`. The solver stores them in CSC form and never changes them.
   Any stamp outside this pattern is a bug in `stamp_indices` - the solver must
   return an error, never grow (growing would allocate).
2. **Symbolic analysis, once.** Column ordering (AMD/COLAMD), elimination
   tree, column counts of L, fill estimate for U. This sizes L/U exactly.
3. **All numeric workspaces, pre-sized.** L, U, pivot vector, scatter
   vector, stack, solution vector.
4. **A position map** from `(row, col)` to the value slot in CSC, built once,
   so assembly is O(1) per stamp without allocating.

## 2. Data layout (all owned, all fixed after init)

```text
A (CSC, n x n, nnz fixed):
    col_ptr: Vec<usize>          n + 1
    row_idx: Vec<usize>          nnz
    values:  Vec<Numeric>        nnz          <- refreshed every solve
    positions: HashMap<(usize, usize), usize> or sorted key Vec

Symbolic (from cs_sqr):
    q:    Vec<usize>            n          column permutation
    parent: Vec<isize>         n          elimination tree
    cp:   Vec<usize>           n + 1      column pointers of L
    lnz:  usize                           exact entries of L
    unz:  usize                           exact entries of U

Numeric (from cs_lu, in place):
    L:  lp Vec<usize> (n+1), li Vec<usize> (lnz), lx Vec<Numeric> (lnz)
    U:  up Vec<usize> (n+1), ui Vec<usize> (unz), ux Vec<Numeric> (unz)
    pinv: Vec<isize>           n          row permutation

Workspace (fixed):
    x:    Vec<Numeric>         n          scatter/gather
    xi:   Vec<usize>           2n         nonzero pattern
    stack:Vec<usize>           n
    sol:  Vec<Numeric>         n
```

The `Solver` trait's `insert_a`/`insert_b` API feeds the CSC matrix through
`positions`; `solve` runs factorization + triangular solves in place.

## 3. Phases

### 3.1 Assembly (per Newton iteration) - must be allocation-free
```text
values.fill(0)
for each stamp (r, c, v):
    values[positions[(r, c)]] += v
b.fill(0); for each (r, v): b[r] += v
```
No growth: `values` has exactly `nnz` entries and every stamp is inside the
pattern. `HashMap::get` does not allocate.

### 3.2 Symbolic analysis (once, in `try_init`)
`cs_sqr`-style:
- column ordering on A^T A (AMD) - `q`
- elimination tree and postorder
- column counts of L via the etree + skeleton algorithm
- U fill estimate
Store `q`, `parent`, `cp`, `lnz`, `unz`; allocate L/U/workspaces from them.

### 3.3 Numeric factorization (per solve, in place)
`cs_lu`-style left-looking LU with partial pivoting:
```text
for k in 0..n:
    top = ereach(k)                 // pattern of row k of L (uses stack)
    x[..] = 0; scatter A(:, k) into x
    for i in pattern (topological order):
        x[i] /= pivot;  l_ki = x[i];  x[i] = 0
        scatter L(:, i) into x       // symbolic step of column i
    pivot = argmax |x[i]| over non-pivoted i      // partial pivoting
    store L column k and U row k into the pre-sized arrays
```
Every write goes into pre-allocated slots; the pivot search and scatter use
the fixed workspace. Singularity is a zero pivot column -> `MatrixNonInvertible`.

**Refactorization (per solve after the first):** the first full
factorization caches the pivot sequence and, per column, its elimination
pattern in final position space (`{U rows} ∪ {k} ∪ pinv(L rows)` - closed
under L edges by construction). Later solves with the same matrix pattern
(Newton iterations, AC frequency points) skip the reach, the pattern sort
and the pivot search: they scatter, reduce along the cached pattern and
write the factors with the fixed pivot at the diagonal. A pivot-magnitude
check falls back to a full factorization with fresh partial pivoting when
the reused sequence is numerically unusable. The assembled triplet
sequence is cached the same way (`SparsePattern::last_indices`), so the
per-stamp hash lookup is skipped when the stamp order is unchanged.

### 3.4 Triangular solves (per solve, in place)
```text
x = P*b        (ipvec, cached buffer)
x = L\x        (lsolve, in place)
x = U\x        (usolve, in place)
b = Q*x        (ipvec, cached buffer)
```
All in place; no temporaries.

## 4. Pitfalls / details that matter

- **Pivoting changes L/U between solves.** The *pattern* of L/U is
  data-dependent; only the *capacity* is fixed. The symbolic counts must be
  worst-case bounds (cs_sqr provides this); the factorization fills slots
  sequentially and must never exceed `lnz`/`unz` - assert instead of growing.
  (Phase 1 relaxes this: the dense kernel extracts into `Vec`s that grow
  once on the first solve and keep their capacity; warm solves allocate
  nothing, proven by the banded and fill-heavy allocation tests.)
- **Exact pattern.** `stamp_indices` must be a superset of every stamp ever
  produced. A missing entry must be a hard error (or fixed in the model),
  never a silent drop or a grow.
- **Duplicates.** Multiple stamps can hit one `(r, c)`; accumulate.
- **No formatting/logging in the solver hot path** - `format!`/`log!` with
  arguments can allocate when a logger formats the message.
- **No `catch_unwind` needed** - no panics in the numeric path (guard
  divisions).
- **Complex systems.** Either a complex specialization (`T: ComplexField`)
  or the existing real-2n split used by rsparse (b and A doubled). The
  solver is generic over `Numeric`/`ComplexNumeric`.
- **Sorting.** `sort_unstable` is in-place (no allocation), but only needed
  at init.
- **Numerical pivoting tolerance** (`tol`) is a solver threshold and belongs
  in `spot.rs`.

## 5. API sketch

```rust
pub struct OwnSparseSolver {
    pattern: CscPattern,        // fixed
    positions: HashMap<(usize, usize), usize>,
    symbolic: Option<SymbolicLu>,
    numeric: Option<NumericLu>,
    x: Vec<Numeric>, xi: Vec<usize>, stack: Vec<usize>,
    sol: Vec<Numeric>,
}

impl Solver for OwnSparseSolver {
    fn new(vars: usize) -> Result<Self, SolverError>;
    fn try_init(&mut self, a: Vec<(usize, usize)>, c: Vec<(usize, usize)>) -> Result<(), SolverError>;
    fn insert_a(&mut self, a: &(usize, usize, Numeric));      // into values
    fn insert_b(&mut self, b: &(usize, Numeric));
    fn solve(&mut self) -> Result<&[Numeric], SolverError>;    // in place
    fn solve_cplx(&mut self) -> Result<&[ComplexNumeric], SolverError>;
    fn clear_values(&mut self);
    fn reset(&mut self);
}
```

## 6. Testing strategy

- The counting allocator tests (`src/sim/tests/allocation.rs`) already prove
  zero allocation after warm-up: reuse them with the new backend.
- Correctness against the existing backends: random sparse systems, compare
  solution vectors with `FaerSolver`/`NalgebraSolver` (relative error).
- Singular systems must report `MatrixNonInvertible`.
- Pattern-mismatch stamps must error.
- Circuit-level regression: full test suite with the new backend as default.

## 7. Effort

| Part | Estimate |
|------|----------|
| CSC pattern + position map + assembly | 1 day |
| Symbolic analysis (AMD, etree, column counts) | 2-3 days |
| Numeric LU with partial pivoting | 2-3 days |
| Triangular solves + permutations | 0.5 day |
| Complex path | 1-2 days |
| Tests (allocator, cross-backend, circuits) | 1-2 days |
| **Total** | **~1.5-2 weeks** |

## 8. In-place and functional APIs

Both shapes are supported from one core:

- **In-place (primitive):** `solve_slice_in_place(&mut self, b: &mut [T])`
  runs factorization + permutations + triangular solves directly on the
  caller's buffer - zero allocation.
- **Functional (wrappers):**
  - `Solver::solve(&mut self) -> Result<&[T], SolverError>` copies the
    solver-owned `b` into the owned solution buffer, solves in place and
    returns a borrow of it (the shape the trait requires).
  - `solve_into(&mut self, out: &mut [T])` writes into caller storage.

A functional variant returning a freshly allocated `Vec` is excluded by the
no-allocation-after-init rule; the functional form always returns a borrow
or writes into caller-owned memory. Both entry points share the same
factorization state (L/U arrays are reused; factorization runs per call
because the matrix changes every iteration).

## 9. Implementation status (Phases 1+2 - shipped)

`src/solver/splice_solver/` implements the solver with a **sparse
left-looking numeric kernel**, integrated like every other backend
(`Solvers::Splice` through the network dispatch and the simulation
pipeline).

**Implemented:**
- CSC pattern with position map (`mod.rs::SparsePattern`), sorted in
  true CSC order `(col, row)`; stamps outside the pattern are dropped.
- Symbolic phase (`symbolic.rs`): AMD min-degree ordering with fill
  simulation on `A + A^T`, elimination tree with path compression,
  heuristic lnz/unz entry-count hints.
- Numeric phase (`numeric.rs`): Gilbert-Peierls sparse left-looking LU
  with partial pivoting - per-column DFS pattern over the graph of the
  already-factored columns, numeric reduction only over that pattern,
  and a lazy row permutation (`pinv`): the stored L keeps original row
  numbers and is re-interpreted at use time, so a pivot swap never
  touches the stored factors. Generic over a `Scalar` trait so the real
  and complex systems share one code path; entry vectors grow once on
  the first solve and keep their capacity.
- Numeric refactorization (`numeric.rs::refactor_numeric`): after the
  first full factorization the pivot sequence and per-column patterns
  are cached, so subsequent solves with the same pattern skip the
  symbolic reach/sort/pivot search; a pivot-magnitude check falls back
  to full pivoting. Plus cached stamp positions
  (`SparsePattern::last_indices`) to skip the hash lookup on unchanged
  triplet sequences.
- Solve pipeline: row permutation (`piv`), forward/backward substitution
  with the `pinv` row mapping, column permutation (`q`) - all in place on
  pre-allocated buffers. One step of iterative refinement follows
  (`refine_real`): the residual `b - A·x` is rebuilt from the CSC pattern,
  `A·δ = r` is solved with the existing LU factors, and `δ` is added to `x`
  (skipped when the residual is non-finite or already at round-off level).
  This mirrors the one-step refinement of `SpliceKluSolver` and reuses the
  `x`/`sol` workspace buffers, so it allocates nothing.
- `solve_cplx`: complex pattern, symbolic analysis and factorization own
  their state; exercised end-to-end by the AC parity test.

**Complexity:** the factorization scales with fill (O(flops(LU))) and the
memory with O(nnz) - there is no dense work matrix. Measured on the
tridiagonal 100x100 benchmark: 21 us vs 359 us (nalgebra dense) and
4 439 us (faer). Fully dense systems pay the pattern overhead on top of
dense-equivalent flops (~25% over the Phase-1 dense kernel); structurally
sparse circuit matrices - the target workload - gain ~4x over Phase 1.

**Verified by:**
- Unit tests incl. complex solves and singular detection
  (`src/solver/tests/splice_solver.rs`).
- Cross-backend consistency and full-analysis parity: OP, transient and
  AC results match `FaerSolver` within 1e-9
  (`src/sim/tests/solver_parity.rs`).
- Allocation proofs beyond the small diode baseline: banded and
  fill-heavy 100x100 systems allocate zero bytes per warm solve
  (`src/solver/tests/splice_solver_alloc.rs`).
- Pattern-completeness guards: real stamps vs `get_stamp_indices`, AC
  stamps vs `get_cplx_stamp_indices` for every element type
  (`src/models/tests/pattern_completeness.rs`).

**Possible future work:** the etree in the symbolic phase is computed and
tested but not yet exploited by the numeric kernel (the DFS walks the
stored L directly; the refactorization path skips the reach altogether for
repeat solves, so the etree would mainly help the first factorization).
Supernodal/blocked variants are the standard next step beyond that, and
the assembly path (element stamping into `LinearSystem`) is now the
largest Newton-loop cost on million-node ladders.
