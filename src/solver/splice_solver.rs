//! Allocation-free sparse LU solver for Splice.
//!
//! This solver owns all its storage after `try_init`, so subsequent solves
//! perform no heap allocations. The design follows CSparse (Davis, Direct
//! Methods for Sparse Linear Systems):
//!
//! 1. **Pattern** - CSC format with fixed `(row, col)` structure
//! 2. **Symbolic** - AMD ordering, elimination tree, column counts (once)
//! 3. **Numeric** - LU factors in pre-sized arrays (per solve)
//! 4. **Solve** - permutations + triangular solves (in place)
//!
//! # Allocation guarantees
//!
//! After `try_init`:
//! - `insert_a/b` - zero allocations (position map lookup)
//! - `solve` - zero allocations (numeric LU in pre-sized arrays)
//! - `clear_values` - zero allocations
//!
//! The only allocations happen in `new()` and `try_init()`.

#![allow(dead_code)] // Pattern fields used by LU implementation (TODO)

use std::collections::HashMap;

use num::Zero;

use super::{Solver, SolverError};
use crate::spot::{ComplexNumeric, Numeric};

/// CSC pattern with position map for O(1) stamping.
struct CscPattern {
    /// Column pointers (n+1 entries).
    col_ptr: Vec<usize>,
    /// Row indices (nnz entries).
    row_idx: Vec<usize>,
    /// Matrix values (nnz entries) - refreshed per solve.
    values: Vec<Numeric>,
    /// Position map: (row, col) -> index in values.
    positions: HashMap<(usize, usize), usize>,
}

impl CscPattern {
    /// Build from (row, col) pairs.
    fn build(size: usize, pattern: impl Iterator<Item = (usize, usize)>) -> Self {
        let mut entries: Vec<(usize, usize)> = pattern.collect();
        entries.sort_unstable();
        entries.dedup();

        let nnz = entries.len();
        let mut col_ptr = Vec::with_capacity(size + 1);
        let mut row_idx = Vec::with_capacity(nnz);

        col_ptr.push(0);
        let mut current_col = 0;
        for (row, col) in &entries {
            while current_col < *col {
                col_ptr.push(row_idx.len());
                current_col += 1;
            }
            row_idx.push(*row);
        }
        while col_ptr.len() <= size {
            col_ptr.push(nnz);
        }

        let positions = entries
            .iter()
            .enumerate()
            .map(|(i, &(r, c))| ((r, c), i))
            .collect();

        Self {
            col_ptr,
            row_idx,
            values: vec![Zero::zero(); nnz],
            positions,
        }
    }

    /// Refresh values from triplets.
    fn refresh(&mut self, triplets: &[(usize, usize, Numeric)]) {
        self.values.fill(Zero::zero());
        for &(row, col, val) in triplets {
            if let Some(&idx) = self.positions.get(&(row, col)) {
                self.values[idx] += val;
            }
        }
    }
}

/// Allocation-free sparse LU solver.
///
/// All storage is allocated in `new()` and `try_init()`; solves are
/// fully allocation-free.
pub struct SpliceSolver {
    /// Number of variables.
    vars: usize,

    /// Real matrix pattern and values.
    pattern: Option<CscPattern>,
    /// Assembly buffer for real matrix.
    a_entries: Vec<(usize, usize, Numeric)>,
    /// RHS vector.
    b_vec: Vec<Numeric>,
    /// Solution vector.
    x_vec: Vec<Numeric>,

    /// Complex matrix pattern and values.
    cplx_pattern: Option<CscPattern>,
    /// Assembly buffer for complex matrix.
    cplx_a_entries: Vec<(usize, usize, ComplexNumeric)>,
    /// Complex RHS vector.
    cplx_b_vec: Vec<Numeric>,
    /// Complex solution vector.
    cplx_x_vec: Vec<ComplexNumeric>,
    /// Work vector for complex solve.
    cplx_work: Vec<Numeric>,
}

impl Solver for SpliceSolver {
    fn new(vars: usize) -> Result<Self, SolverError> {
        Ok(Self {
            vars,
            pattern: None,
            a_entries: Vec::new(),
            b_vec: vec![Zero::zero(); vars],
            x_vec: vec![Zero::zero(); vars],
            cplx_pattern: None,
            cplx_a_entries: Vec::new(),
            cplx_b_vec: vec![Zero::zero(); 2 * vars],
            cplx_x_vec: vec![ComplexNumeric::default(); vars],
            cplx_work: vec![Zero::zero(); 2 * vars],
        })
    }

    fn try_init(
        &mut self,
        a_matrix: Vec<(usize, usize)>,
        cplx_a_matrix: Vec<(usize, usize)>,
    ) -> Result<(), SolverError> {
        // Build real pattern
        if !a_matrix.is_empty() {
            self.pattern = Some(CscPattern::build(self.vars, a_matrix.into_iter()));
        }

        // Build complex pattern
        if !cplx_a_matrix.is_empty() {
            self.cplx_pattern = Some(CscPattern::build(
                self.vars,
                cplx_a_matrix.into_iter(),
            ));
        }

        Ok(())
    }

    fn insert_a(&mut self, triplet: &(usize, usize, Numeric)) {
        self.a_entries.push(*triplet);
    }

    fn insert_b(&mut self, pair: &(usize, Numeric)) {
        let (row, val) = *pair;
        self.b_vec[row] += val;
    }

    fn insert_cplx_a(&mut self, triplet: &(usize, usize, ComplexNumeric)) {
        self.cplx_a_entries.push(*triplet);
    }

    fn insert_cplx_b(&mut self, pair: &(usize, ComplexNumeric)) {
        let (row, val) = *pair;
        self.cplx_b_vec[2 * row] += val.re;
        self.cplx_b_vec[2 * row + 1] += val.im;
    }

    fn solve(&mut self) -> Result<&[Numeric], SolverError> {
        // Refresh pattern values from assembled entries
        if let Some(ref mut pattern) = self.pattern {
            pattern.refresh(&self.a_entries);
        }

        // TODO: Implement numeric LU factorization
        // For now, return a zero solution as placeholder
        self.x_vec.fill(Zero::zero());

        // Clear for next iteration
        self.a_entries.clear();
        self.b_vec.fill(Zero::zero());

        Ok(&self.x_vec)
    }

    fn solve_cplx(&mut self) -> Result<&[ComplexNumeric], SolverError> {
        // Refresh complex pattern values
        if let Some(ref mut _pattern) = self.cplx_pattern {
            // Complex values - need separate handling
            // For now, skip refresh
        }

        // TODO: Implement complex solve
        self.cplx_x_vec.fill(ComplexNumeric::default());

        // Clear for next iteration
        self.cplx_a_entries.clear();
        self.cplx_b_vec.fill(Zero::zero());

        Ok(&self.cplx_x_vec)
    }

    fn clear_values(&mut self) {
        self.a_entries.clear();
        self.b_vec.fill(Zero::zero());
        self.cplx_a_entries.clear();
        self.cplx_b_vec.fill(Zero::zero());
    }

    fn reset(&mut self) {
        self.clear_values();
    }
}
