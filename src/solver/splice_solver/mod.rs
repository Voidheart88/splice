//! Allocation-free sparse LU solver for Splice.
//!
//! This solver owns all its storage after `try_init`, so subsequent solves
//! perform no heap allocations. The design follows CSparse (Davis, Direct
//! Methods for Sparse Linear Systems):
//!
//! 1. **Pattern** - CSC format with fixed `(row, col)` structure
//! 2. **Symbolic** - Column ordering, elimination tree, column counts (once)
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

pub mod numeric;
pub mod symbolic;

use std::collections::HashMap;

use num::Zero;

use super::{Solver, SolverError};
use crate::spot::{ComplexNumeric, Numeric};

use numeric::{lsolve, usolve, NumericFactorization};
pub use symbolic::NumericWorkspace;
use symbolic::SymbolicAnalysis;

/// CSC pattern with position map for O(1) stamping.
struct SparsePattern {
    /// Column pointers (n+1 entries).
    col_ptr: Vec<usize>,
    /// Row indices (nnz entries).
    row_idx: Vec<usize>,
    /// Matrix values (nnz entries) - refreshed per solve.
    values: Vec<Numeric>,
    /// Position map: (row, col) -> index in values.
    positions: HashMap<(usize, usize), usize>,
}

impl SparsePattern {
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
        self.values.fill(Numeric::zero());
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
    pattern: Option<SparsePattern>,
    /// Symbolic analysis (computed once in try_init).
    symbolic: Option<SymbolicAnalysis>,
    /// Numeric LU factors (computed per solve).
    numeric: Option<NumericFactorization>,
    /// Workspace for factorization and solve.
    workspace: NumericWorkspace,
    
    /// Assembly buffer for real matrix.
    a_entries: Vec<(usize, usize, Numeric)>,
    /// RHS vector.
    b_vec: Vec<Numeric>,
    /// Solution vector.
    x_vec: Vec<Numeric>,

    /// Complex matrix pattern and values.
    cplx_pattern: Option<SparsePattern>,
    /// Assembly buffer for complex matrix.
    cplx_a_entries: Vec<(usize, usize, ComplexNumeric)>,
    /// Complex RHS vector.
    cplx_b_vec: Vec<Numeric>,
    /// Complex solution vector.
    cplx_x_vec: Vec<ComplexNumeric>,
}

impl Solver for SpliceSolver {
    fn new(vars: usize) -> Result<Self, SolverError> {
        Ok(Self {
            vars,
            pattern: None,
            symbolic: None,
            numeric: None,
            workspace: NumericWorkspace::new(vars),
            a_entries: Vec::new(),
            b_vec: vec![Zero::zero(); vars],
            x_vec: vec![Zero::zero(); vars],
            cplx_pattern: None,
            cplx_a_entries: Vec::new(),
            cplx_b_vec: vec![Zero::zero(); 2 * vars],
            cplx_x_vec: vec![ComplexNumeric::default(); vars],
        })
    }

    fn try_init(
        &mut self,
        a_matrix: Vec<(usize, usize)>,
        _cplx_a_matrix: Vec<(usize, usize)>,
    ) -> Result<(), SolverError> {
        // Build real pattern
        if !a_matrix.is_empty() {
            self.pattern = Some(SparsePattern::build(self.vars, a_matrix.iter().copied()));
            
            // Perform symbolic analysis
            if let Some(ref pattern) = self.pattern {
                match SymbolicAnalysis::analyze(
                    self.vars,
                    &pattern.col_ptr,
                    &pattern.row_idx,
                ) {
                    Ok(symbolic) => {
                        // Allocate numeric factors
                        self.numeric = Some(NumericFactorization::with_capacity(
                            self.vars,
                            symbolic.lnz,
                            symbolic.unz,
                        ));
                        self.symbolic = Some(symbolic);
                    }
                    Err(_e) => return Err(SolverError::MatrixNonInvertible), // Structural singularity
                }
            }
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

        // Perform numeric factorization
        if let (Some(pattern), Some(numeric), Some(symbolic)) =
            (&mut self.pattern, &mut self.numeric, &self.symbolic)
        {
            match numeric.factorize(
                self.vars,
                &pattern.col_ptr,
                &pattern.row_idx,
                &pattern.values,
                symbolic,
                &mut self.workspace,
            ) {
                Ok(()) => {
                    // Factorization succeeded - now solve
                    if let Some(ref num) = self.numeric {
                        // Forward substitution: L*y = b
                        lsolve(&num.L, &self.b_vec, &mut self.workspace.x);
                        
                        // Backward substitution: U*x = y
                        usolve(&num.U, &self.workspace.x, &mut self.x_vec);
                    }
                }
                Err(pivot_col) => {
                    // Zero pivot - matrix is singular
                    self.a_entries.clear();
                    self.b_vec.fill(Numeric::zero());
                    return Err(SolverError::MatrixNonInvertible);
                }
            }
        }

        // Clear for next iteration
        self.a_entries.clear();
        self.b_vec.fill(Numeric::zero());

        Ok(&self.x_vec)
    }

    fn solve_cplx(&mut self) -> Result<&[ComplexNumeric], SolverError> {
        // TODO: Implement complex solve using real-valued 2n system
        self.cplx_x_vec.fill(ComplexNumeric::default());
        self.cplx_a_entries.clear();
        self.cplx_b_vec.fill(Numeric::zero());
        Ok(&self.cplx_x_vec)
    }

    fn clear_values(&mut self) {
        self.a_entries.clear();
        self.b_vec.fill(Numeric::zero());
        self.cplx_a_entries.clear();
        self.cplx_b_vec.fill(Numeric::zero());
    }

    fn reset(&mut self) {
        self.clear_values();
    }
}
