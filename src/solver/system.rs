//! Solver Typestate and Pure Linear System
//!
//! Separates the two responsibilities that used to be tangled in the mutable
//! [`Solver`] interface:
//!
//! 1. **Pure assembly** - [`LinearSystem`] is plain data built from element
//!    stamps (`Simulator` → `LinearSystem`).
//! 2. **Stateful numerics** - [`SolverState`] is a typestate wrapper around a
//!    solver backend. A backend can only be solved after its sparsity pattern
//!    has been initialized exactly once:
//!
//! ```text
//! SO::new() → SolverState<SO, Uninitialized>
//!           → with_pattern(..) → SolverState<SO, PatternReady>
//!           → solve(&LinearSystem) → Solution
//! ```
//!
//! The marker types are zero-sized, so the typestate costs nothing at runtime.

use std::marker::PhantomData;

use num::Zero;

use super::{Solver, SolverError};
use crate::spot::{ComplexNumeric, Numeric};

/// Marker: the solver backend exists but its sparsity pattern is not set up.
#[derive(Debug, Clone, Copy)]
pub struct Uninitialized;

/// Marker: the sparsity pattern is initialized and numerical solves are allowed.
#[derive(Debug, Clone, Copy)]
pub struct PatternReady;

/// Typestate wrapper enforcing the solver lifecycle.
///
/// `with_pattern` consumes an [`Uninitialized`] state and produces a
/// [`PatternReady`] one - pattern setup can happen exactly once and a solve
/// cannot be attempted before it.
#[derive(Debug)]
pub struct SolverState<SO, State> {
    solver: SO,
    marker: PhantomData<State>,
}

impl<SO> SolverState<SO, Uninitialized> {
    /// Wrap a freshly created solver backend.
    pub const fn new(solver: SO) -> Self {
        Self {
            solver,
            marker: PhantomData,
        }
    }
}

impl<SO: Solver> SolverState<SO, Uninitialized> {
    /// Initialize the sparsity pattern of the backend.
    ///
    /// # Errors
    ///
    /// Returns [`SolverError`] if the symbolic factorization fails.
    pub fn with_pattern(
        mut self,
        a_matrix: Vec<(usize, usize)>,
        cplx_a_matrix: Vec<(usize, usize)>,
    ) -> Result<SolverState<SO, PatternReady>, SolverError> {
        self.solver.try_init(a_matrix, cplx_a_matrix)?;
        Ok(SolverState {
            solver: self.solver,
            marker: PhantomData,
        })
    }
}

impl<SO: Solver> SolverState<SO, PatternReady> {
    /// Solve the real-valued system.
    ///
    /// # Errors
    ///
    /// Returns [`SolverError`] if the matrix is not invertible.
    pub fn solve(&mut self, system: &LinearSystem) -> Result<&[Numeric], SolverError> {
        self.solver.solve_system(system)
    }

    /// Solve the complex-valued system.
    ///
    /// # Errors
    ///
    /// Returns [`SolverError`] if the matrix is not invertible.
    pub fn solve_cplx(&mut self, system: &LinearSystem) -> Result<&[ComplexNumeric], SolverError> {
        self.solver.solve_cplx_system(system)
    }
}

/// A pure, fully assembled linear system `A·x = b` (with optional complex
/// entries for AC analysis).
///
/// Assembly only appends stamps; the structure is backend-agnostic data that
/// can be inspected, tested and replayed without touching a solver.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LinearSystem {
    vars: usize,
    a: Vec<(usize, usize, Numeric)>,
    b: Vec<(usize, Numeric)>,
    cplx_a: Vec<(usize, usize, ComplexNumeric)>,
    cplx_b: Vec<(usize, ComplexNumeric)>,
}

/// A position in the assembled system: entry counts for each slot.
///
/// Returned by [`LinearSystem::mark`] and consumed by
/// [`LinearSystem::truncate`] to drop stamps appended after the mark.
pub type SystemMark = (usize, usize, usize, usize);

impl LinearSystem {
    /// Create an empty system for `vars` unknowns.
    #[must_use]
    pub const fn new(vars: usize) -> Self {
        Self {
            vars,
            a: Vec::new(),
            b: Vec::new(),
            cplx_a: Vec::new(),
            cplx_b: Vec::new(),
        }
    }

    /// Number of unknowns.
    #[must_use]
    pub const fn vars(&self) -> usize {
        self.vars
    }

    /// Reset to an empty system for `vars` unknowns, keeping all capacity.
    pub fn reset(&mut self, vars: usize) {
        self.vars = vars;
        self.a.clear();
        self.b.clear();
        self.cplx_a.clear();
        self.cplx_b.clear();
    }

    /// Copy all entries from `other`, keeping this system's capacity.
    pub fn copy_from(&mut self, other: &Self) {
        self.reset(other.vars);
        self.a.extend_from_slice(&other.a);
        self.b.extend_from_slice(&other.b);
        self.cplx_a.extend_from_slice(&other.cplx_a);
        self.cplx_b.extend_from_slice(&other.cplx_b);
    }

    /// Stamp one real matrix entry.
    pub fn stamp_a(&mut self, triplet: (usize, usize, Numeric)) {
        self.a.push(triplet);
    }

    /// Stamp several real matrix entries.
    pub fn stamp_a_entries(&mut self, triplets: &[(usize, usize, Numeric)]) {
        self.a.extend_from_slice(triplets);
    }

    /// Stamp one real right-hand-side entry.
    pub fn stamp_b(&mut self, pair: (usize, Numeric)) {
        self.b.push(pair);
    }

    /// Stamp several real right-hand-side entries.
    pub fn stamp_b_entries(&mut self, pairs: &[(usize, Numeric)]) {
        self.b.extend_from_slice(pairs);
    }

    /// Stamp one complex matrix entry.
    pub fn stamp_cplx_a(&mut self, triplet: (usize, usize, ComplexNumeric)) {
        self.cplx_a.push(triplet);
    }

    /// Stamp several complex matrix entries.
    pub fn stamp_cplx_a_entries(&mut self, triplets: &[(usize, usize, ComplexNumeric)]) {
        self.cplx_a.extend_from_slice(triplets);
    }

    /// Stamp one complex right-hand-side entry.
    pub fn stamp_cplx_b(&mut self, pair: (usize, ComplexNumeric)) {
        self.cplx_b.push(pair);
    }

    /// Stamp several complex right-hand-side entries.
    pub fn stamp_cplx_b_entries(&mut self, pairs: &[(usize, ComplexNumeric)]) {
        self.cplx_b.extend_from_slice(pairs);
    }

    /// Real matrix entries.
    #[must_use]
    pub fn a(&self) -> &[(usize, usize, Numeric)] {
        &self.a
    }

    /// Real right-hand-side entries.
    #[must_use]
    pub fn b(&self) -> &[(usize, Numeric)] {
        &self.b
    }

    /// Complex matrix entries.
    #[must_use]
    pub fn cplx_a(&self) -> &[(usize, usize, ComplexNumeric)] {
        &self.cplx_a
    }

    /// Complex right-hand-side entries.
    #[must_use]
    pub fn cplx_b(&self) -> &[(usize, ComplexNumeric)] {
        &self.cplx_b
    }

    /// Record the current length of every entry list.
    #[must_use]
    pub const fn mark(&self) -> SystemMark {
        (
            self.a.len(),
            self.b.len(),
            self.cplx_a.len(),
            self.cplx_b.len(),
        )
    }

    /// Drop all stamps appended after `mark`.
    ///
    /// Used to reuse a base system (constant + time-variant stamps) across
    /// Newton iterations: only the nonlinear stamps are re-appended.
    pub fn truncate(&mut self, mark: SystemMark) {
        self.a.truncate(mark.0);
        self.b.truncate(mark.1);
        self.cplx_a.truncate(mark.2);
        self.cplx_b.truncate(mark.3);
    }

    /// L2 norm of the residual `‖A·x − b‖₂`.
    ///
    /// This is a pure function of the assembled data, so the Newton merit
    /// function needs no solver state.
    #[must_use]
    pub fn residual_norm(&self, x: &[Numeric]) -> Numeric {
        let mut residual = vec![Numeric::zero(); self.vars];
        self.residual_norm_with_scratch(x, &mut residual)
    }

    /// L2 norm of the residual using a caller-provided scratch buffer.
    ///
    /// The buffer must hold at least [`Self::vars`] entries; it is
    /// overwritten. Reusing it keeps the Newton loop allocation-free.
    #[must_use]
    pub fn residual_norm_with_scratch(&self, x: &[Numeric], scratch: &mut [Numeric]) -> Numeric {
        scratch.fill(Numeric::zero());
        self.a.iter().for_each(|&(row, col, value)| {
            scratch[row] = value.mul_add(x[col], scratch[row]);
        });
        self.b
            .iter()
            .for_each(|&(row, value)| scratch[row] -= value);
        scratch.iter().map(|r| r * r).sum::<Numeric>().sqrt()
    }
}
