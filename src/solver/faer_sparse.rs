use faer::prelude::*;
use faer::sparse::SparseColMat;
use faer::sparse::Triplet;
use faer::sparse::linalg::LuError;
use num::Zero;

use super::{Solver, SolverError};
use crate::spot::*;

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

    fn solve(&mut self) -> Result<&Vec<Numeric>, SolverError> {
        let a_mat =
            SparseColMat::try_new_from_triplets(self.x_vec.len(), self.x_vec.len(), &self.a_mat)
                .expect("Failed to create sparse matrix from triplets. This indicates invalid matrix dimensions or data.");

        let lu = match a_mat.sp_lu() {
            Ok(lu) => lu,
            Err(_) => return Err(SolverError::MatrixNonInvertible),
        };

        let res = lu.solve(&self.b_vec);
        let solution = res.col_as_slice(0);
        // A numerical zero pivot does not make sp_lu() fail; the solution
        // becomes non-finite instead. Report that as a singular matrix.
        if solution.iter().any(|value| !value.is_finite()) {
            self.reset();
            return Err(SolverError::MatrixNonInvertible);
        }
        self.x_vec
            .iter_mut()
            .zip(solution.iter())
            .for_each(|(dest, src)| *dest = *src);

        self.a_mat.clear();
        self.b_vec
            .row_iter_mut()
            .flat_map(|row| row.iter_mut())
            .for_each(|val| *val = Numeric::zero());
        Ok(&self.x_vec)
    }

    fn residual_norm(&self, x: &[Numeric]) -> Numeric {
        let n = self.b_vec.nrows();
        let mut residual = vec![0.0; n];
        self.a_mat
            .iter()
            .filter(|triplet| triplet.row < n && triplet.col < x.len())
            .for_each(|triplet| {
                residual[triplet.row] = triplet.val.mul_add(x[triplet.col], residual[triplet.row]);
            });
        residual
            .iter_mut()
            .enumerate()
            .for_each(|(r, res)| *res -= self.b_vec[(r, 0)]);
        residual.iter().map(|v| v * v).sum::<Numeric>().sqrt()
    }

    fn clear_values(&mut self) {
        self.a_mat.clear();
        self.b_vec
            .row_iter_mut()
            .flat_map(|row| row.iter_mut())
            .for_each(|val| *val = Numeric::zero());
    }

    fn solve_cplx(&mut self) -> Result<&Vec<ComplexNumeric>, SolverError> {
        let a_mat = SparseColMat::try_new_from_triplets(
            self.x_vec.len(),
            self.x_vec.len(),
            &self.cplx_a_mat,
        )
        .expect("Failed to create complex sparse matrix from triplets. This indicates invalid matrix dimensions or data.");

        let lu = match a_mat.sp_lu() {
            Ok(lu) => lu,
            Err(_) => return Err(SolverError::MatrixNonInvertible),
        };

        let res = lu.solve(&self.cplx_b_vec);
        let solution = res.col_as_slice(0);
        // Same as the real path: a numerical zero pivot shows up as a
        // non-finite solution rather than a sp_lu() error.
        if solution
            .iter()
            .any(|value| !value.re.is_finite() || !value.im.is_finite())
        {
            self.reset();
            return Err(SolverError::MatrixNonInvertible);
        }
        self.cplx_x_vec
            .iter_mut()
            .zip(solution.iter())
            .for_each(|(dest, &src)| *dest = src);

        Ok(&self.cplx_x_vec)
    }

    fn try_init(
        &mut self,
        _: Vec<(usize, usize)>,
        _: Vec<(usize, usize)>,
    ) -> Result<(), SolverError> {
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
