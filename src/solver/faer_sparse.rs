use std::collections::HashMap;

use faer::prelude::*;
use faer::sparse::SparseColMat;
use faer::sparse::Triplet;
use faer::sparse::linalg::LuError;
use faer::sparse::linalg::solvers::{Lu, SymbolicLu};
use num::Zero;

use super::{Solver, SolverError};
use crate::spot::*;

/// Reusable sparse factorization pattern for one matrix kind.
///
/// The matrix structure and the symbolic LU are built once; every solve only
/// refreshes the values and re-runs the numeric factorization.
struct SparseCache<T> {
    /// Matrix with the fixed sparsity pattern; values refreshed per solve.
    matrix: SparseColMat<usize, T>,
    /// Position of each `(row, col)` in the matrix values.
    positions: HashMap<(usize, usize), usize>,
    /// Symbolic LU factorization of `matrix`.
    symbolic: SymbolicLu<usize>,
}

impl<T: faer::traits::ComplexField + Zero + Copy> SparseCache<T> {
    /// Build the cached pattern and its symbolic LU from `(row, col)` pairs.
    fn build(
        size: usize,
        pattern: impl Iterator<Item = (usize, usize)>,
    ) -> Result<Self, SolverError> {
        let triplets: Vec<Triplet<usize, usize, T>> = pattern
            .map(|(row, col)| Triplet::new(row, col, T::zero()))
            .collect();
        let matrix = SparseColMat::try_new_from_triplets(size, size, &triplets)
            .map_err(|_| SolverError::MatrixNonInvertible)?;
        let symbolic =
            SymbolicLu::try_new(matrix.symbolic()).map_err(|_| SolverError::MatrixNonInvertible)?;
        let positions = Self::index_positions(&matrix);
        Ok(Self {
            matrix,
            positions,
            symbolic,
        })
    }

    /// Map every `(row, col)` of the pattern to its index in the values array.
    fn index_positions(matrix: &SparseColMat<usize, T>) -> HashMap<(usize, usize), usize> {
        let symbolic = matrix.symbolic();
        let col_ptr = symbolic.col_ptr();
        let row_idx = symbolic.row_idx();
        let mut positions = HashMap::new();
        (0..symbolic.ncols()).for_each(|col| {
            (col_ptr[col]..col_ptr[col + 1]).for_each(|position| {
                positions.insert((row_idx[position], col), position);
            });
        });
        positions
    }

    /// Refresh the matrix values from assembled triplets.
    ///
    /// Returns `false` if a triplet is outside the cached pattern (the caller
    /// must then fall back to a full rebuild to stay correct).
    fn refresh(&mut self, triplets: &[Triplet<usize, usize, T>]) -> bool {
        let values = self.matrix.val_mut();
        values.fill(T::zero());
        let mut complete = true;
        triplets.iter().for_each(
            |triplet| match self.positions.get(&(triplet.row, triplet.col)) {
                Some(&position) => values[position] += triplet.val,
                None => complete = false,
            },
        );
        complete
    }
}

/// A backend implementation using the Faer library with sparse matrix support.
///
/// This solver uses sparse matrix representations for improved memory efficiency
/// and performance on large, sparse circuit matrices typical in electronic simulations.
pub struct FaerSparseSolver {
    /// The conductance matrix `A`.
    a_mat: Vec<Triplet<usize, usize, Numeric>>,

    /// The vector `b`.
    b_vec: Mat<Numeric>,

    /// The Solution vector
    x_vec: Vec<Numeric>,

    /// The conductance matrix `A`.
    cplx_a_mat: Vec<Triplet<usize, usize, ComplexNumeric>>,

    /// The vector `b`.
    cplx_b_vec: Mat<c64>,

    /// The Solution vector
    cplx_x_vec: Vec<ComplexNumeric>,

    /// Cached real factorization pattern.
    real_cache: Option<SparseCache<Numeric>>,

    /// Cached complex factorization pattern.
    cplx_cache: Option<SparseCache<ComplexNumeric>>,
}

impl Solver for FaerSparseSolver {
    fn new(vars: usize) -> Result<Self, SolverError>
    where
        Self: Sized,
    {
        Ok(Self {
            a_mat: Vec::new(),
            b_vec: Mat::full(vars, 1, 0.0),
            x_vec: vec![0.0; vars],
            cplx_a_mat: Vec::new(),
            cplx_b_vec: Mat::full(vars, 1, c64 { re: 0.0, im: 0.0 }),
            cplx_x_vec: vec![num::Complex { re: 0.0, im: 0.0 }; vars],
            real_cache: None,
            cplx_cache: None,
        })
    }

    fn insert_a(&mut self, a_mat: &(usize, usize, Numeric)) {
        let (row, col, val) = *a_mat;
        self.a_mat.push(Triplet::new(row, col, val));
    }

    fn insert_b(&mut self, b_vec: &(usize, Numeric)) {
        let (row, val) = *b_vec;
        let value = self.b_vec.get_mut(row, 0);
        *value += val;
    }

    fn insert_cplx_a(&mut self, a_mat: &(usize, usize, ComplexNumeric)) {
        let (row, col, val) = *a_mat;
        self.cplx_a_mat.push(Triplet::new(row, col, val));
    }

    fn insert_cplx_b(&mut self, b_vec: &(usize, ComplexNumeric)) {
        let (row, val) = *b_vec;
        let value = self.cplx_b_vec.get_mut(row, 0);
        *value += val;
    }

    fn solve(&mut self) -> Result<&[Numeric], SolverError> {
        let size = self.x_vec.len();

        // Fallback for solvers used without try_init (unit tests): build the
        // pattern from the current triplets.
        if self.real_cache.is_none() {
            let pattern = self.a_mat.iter().map(|triplet| (triplet.row, triplet.col));
            self.real_cache = Some(SparseCache::build(size, pattern)?);
        }

        let cache = self
            .real_cache
            .as_mut()
            .ok_or(SolverError::MatrixNonInvertible)?;
        let complete = cache.refresh(&self.a_mat);
        if !complete {
            // A stamp outside the cached pattern: rebuild once from triplets.
            cache.matrix = SparseColMat::try_new_from_triplets(size, size, &self.a_mat)
                .map_err(|_| SolverError::MatrixNonInvertible)?;
            cache.positions = SparseCache::index_positions(&cache.matrix);
            cache.symbolic = SymbolicLu::try_new(cache.matrix.symbolic())
                .map_err(|_| SolverError::MatrixNonInvertible)?;
        }
        let lu = Lu::try_new_with_symbolic(cache.symbolic.clone(), cache.matrix.as_ref())
            .map_err(|_| SolverError::MatrixNonInvertible)?;

        // Solve in place on b, then move the solution out (no result matrix).
        lu.solve_in_place(self.b_vec.as_mut());
        let solution = self.b_vec.col_as_slice(0);
        // A numerical zero pivot does not make the factorization fail; the
        // solution becomes non-finite instead. Report that as singular.
        if solution.iter().any(|value| !value.is_finite()) {
            self.reset();
            return Err(SolverError::MatrixNonInvertible);
        }
        self.x_vec.copy_from_slice(solution);

        self.a_mat.clear();
        self.b_vec
            .row_iter_mut()
            .flat_map(|row| row.iter_mut())
            .for_each(|val| *val = Numeric::zero());
        Ok(&self.x_vec)
    }

    fn clear_values(&mut self) {
        self.a_mat.clear();
        self.b_vec
            .row_iter_mut()
            .flat_map(|row| row.iter_mut())
            .for_each(|val| *val = Numeric::zero());
    }

    fn solve_cplx(&mut self) -> Result<&[ComplexNumeric], SolverError> {
        let size = self.cplx_x_vec.len();

        // Fallback for solvers used without try_init (unit tests).
        if self.cplx_cache.is_none() {
            let pattern = self
                .cplx_a_mat
                .iter()
                .map(|triplet| (triplet.row, triplet.col));
            self.cplx_cache = Some(SparseCache::build(size, pattern)?);
        }

        let cache = self
            .cplx_cache
            .as_mut()
            .ok_or(SolverError::MatrixNonInvertible)?;
        let complete = cache.refresh(&self.cplx_a_mat);
        if !complete {
            cache.matrix = SparseColMat::try_new_from_triplets(size, size, &self.cplx_a_mat)
                .map_err(|_| SolverError::MatrixNonInvertible)?;
            cache.positions = SparseCache::index_positions(&cache.matrix);
            cache.symbolic = SymbolicLu::try_new(cache.matrix.symbolic())
                .map_err(|_| SolverError::MatrixNonInvertible)?;
        }
        let lu = Lu::try_new_with_symbolic(cache.symbolic.clone(), cache.matrix.as_ref())
            .map_err(|_| SolverError::MatrixNonInvertible)?;

        // Solve in place on b, then move the solution out (no result matrix).
        lu.solve_in_place(self.cplx_b_vec.as_mut());
        let solution = self.cplx_b_vec.col_as_slice(0);
        // Same as the real path: a numerical zero pivot shows up as a
        // non-finite solution rather than a factorization error.
        if solution
            .iter()
            .any(|value| !value.re.is_finite() || !value.im.is_finite())
        {
            self.reset();
            return Err(SolverError::MatrixNonInvertible);
        }
        self.cplx_x_vec.copy_from_slice(solution);

        Ok(&self.cplx_x_vec)
    }

    fn try_init(
        &mut self,
        a_matrix: Vec<(usize, usize)>,
        cplx_a_matrix: Vec<(usize, usize)>,
    ) -> Result<(), SolverError> {
        let size = self.x_vec.len();
        self.real_cache = Some(SparseCache::build(size, a_matrix.into_iter())?);
        self.cplx_cache = Some(SparseCache::build(size, cplx_a_matrix.into_iter())?);
        Ok(())
    }

    fn reset(&mut self) {
        self.a_mat.clear();
        self.b_vec
            .row_iter_mut()
            .flat_map(|row| row.iter_mut())
            .for_each(|val| *val = Numeric::zero());
        self.cplx_a_mat.clear();
        self.cplx_b_vec
            .row_iter_mut()
            .flat_map(|row| row.iter_mut())
            .for_each(|val| *val = ComplexNumeric::zero());
    }
}

impl From<LuError> for SolverError {
    fn from(value: LuError) -> Self {
        match value {
            LuError::Generic(_) => Self::MatrixNonInvertible,
            LuError::SymbolicSingular { index: _ } => Self::MatrixNonInvertible,
        }
    }
}

//Opens some Methods for Testing reasons
#[cfg(test)]
impl FaerSparseSolver {
    /// Returns the number of rows in the matrix `a_mat`.
    pub fn rows(&self) -> usize {
        self.x_vec.len()
    }

    /// Returns the number of columns in the matrix `a_mat`.
    pub fn cols(&self) -> usize {
        self.x_vec.len()
    }

    /// Returns the length of the vector `b_vec`.
    pub fn b_vec_len(&self) -> usize {
        self.b_vec.nrows()
    }

    /// Returns the number of entries in the sparse matrix `a_mat`.
    ///
    /// This is used for testing purposes to verify the matrix is cleared after reset.
    pub fn a_mat_len(&self) -> usize {
        self.a_mat.len()
    }
}

#[cfg(test)]
mod tests;
