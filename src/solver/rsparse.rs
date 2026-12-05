use std::collections::HashMap;
use std::panic::{self, AssertUnwindSafe};

use super::{Solver, SolverError};
use crate::spot::*;
use num::{Complex, Zero};
use rsparse::data::{Nmrc, Sprs, Symb, Trpl};
use rsparse::{lsolve, lusol, usolve};

/// A Solver implementation using the `RSparse` library.
///
/// This solver provides sparse matrix support for efficient handling of large,
/// sparse circuit matrices commonly encountered in electronic circuit simulations.
#[derive(Debug)]
pub struct RSparseSolver {
    vars: usize,
    /// The conductance matrix `A` as a sparse matrix.
    a_mat: HashMap<(usize, usize), Numeric>,
    /// The vector `b` as a dense vector.
    b_vec: Vec<Numeric>,
    /// The Solution vector `x`.
    x_vec: Vec<Numeric>,

    // Sparse Matrix Workspace
    sprs: Sprs<Numeric>,
    symb: Option<Symb>,
    lu: Nmrc<Numeric>,

    /// The conductance matrix `A` as a sparse matrix.
    cplx_a_mat: HashMap<(usize, usize), ComplexNumeric>,
    /// The vector `b` as a dense vector.
    cplx_b_vec: Vec<Numeric>,
    /// The Solution vector `x`.
    cplx_x_vec: Vec<Complex<Numeric>>,

    //Complex Sparse Matrix Workspace
    cplx_sprs: Sprs<Numeric>,
    cplx_symb: Option<Symb>,
}

impl Solver for RSparseSolver {
    /// Creates a new instance of the Solver with the given number of variables.
    fn new(vars: usize) -> Result<Self, SolverError> {
        let a_mat = HashMap::new();
        let b_vec = vec![0.; vars];
        let x_vec = vec![0.; vars];
        let sprs = Sprs::new();
        let lu = Nmrc::new();

        let cplx_a_mat = HashMap::new();
        let cplx_b_vec = vec![0.; 2 * vars];
        let cplx_x_vec = vec![ComplexNumeric { re: 0.0, im: 0.0 }; vars];
        let cplx_sprs = Sprs::new();

        Ok(Self {
            vars,
            a_mat,
            b_vec,
            x_vec,
            sprs,
            symb: None,
            lu,
            cplx_a_mat,
            cplx_b_vec,
            cplx_x_vec,
            cplx_sprs,
            cplx_symb: None,
        })
    }

    fn insert_a(&mut self, a_mat: &(usize, usize, Numeric)) {
        let (row, col, val) = *a_mat;
        match self.a_mat.get_mut(&(row, col)) {
            Some(v) => *v += val,
            None => {
                self.a_mat.insert((row, col), val);
            }
        };
    }

    fn insert_b(&mut self, b_vec: &(usize, Numeric)) {
        let (row, val) = *b_vec;
        self.b_vec[row] += val;
    }

    fn insert_cplx_a(&mut self, a_mat: &(usize, usize, ComplexNumeric)) {
        let (row, col, val) = *a_mat;
        match self.cplx_a_mat.get_mut(&(row, col)) {
            Some(v) => *v += val,
            None => {
                self.cplx_a_mat.insert((row, col), val);
            }
        };
    }

    fn insert_cplx_b(&mut self, b_vec: &(usize, ComplexNumeric)) {
        let (row, val) = *b_vec;
        let pivot = self.vars;
        self.cplx_b_vec[row] += val.re;
        self.cplx_b_vec[row + pivot] += val.im;
    }

    /// Solves the system of equations (Ax = B for x) and returns a reference to the solution.
    fn solve(&mut self) -> Result<&Vec<Numeric>, SolverError> {
        self.update_from_hashmap();

        // Perform symbolic factorization if not already done
        if self.symb.is_none() {
            self.symb = try_symbolic_factorization(&self.sprs)?;
        }

        let mut symb = self.symb.take().ok_or(SolverError::MatrixNonInvertible)?;

        // Wrap LU decomposition in catch_unwind
        self.lu = try_lu_decomposition(&self.sprs, &mut symb)?;

        ipvec(self.sprs.n, &self.lu.pinv, &self.b_vec, &mut self.x_vec[..]);
        lsolve(&self.lu.l, &mut self.x_vec);
        usolve(&self.lu.u, &mut self.x_vec[..]);
        ipvec(self.sprs.n, &symb.q, &self.x_vec[..], &mut self.b_vec[..]);

        self.a_mat.clear();
        self.b_vec.iter_mut().for_each(|val| *val = Numeric::zero());
        self.symb = Some(symb);
        Ok(&self.x_vec)
    }

    fn solve_cplx(&mut self) -> Result<&Vec<ComplexNumeric>, SolverError> {
        self.update_cplx_from_hashmap();

        // Wrap RSparse LU solve in catch_unwind
        let result = panic::catch_unwind(AssertUnwindSafe(|| {
            lusol(&self.cplx_sprs, &mut self.cplx_b_vec, 1, 1e-12)
        }));

        match result {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                log::error!("RSparse complex lusol failed: {e:?}");
                return Err(SolverError::MatrixNonInvertible);
            }
            Err(_) => {
                return Err(SolverError::MatrixNonInvertible);
            }
        }

        self.cplx_x_vec = self.real_vec_to_complex_vec();
        Ok(&self.cplx_x_vec)
    }

    fn try_init(
        &mut self,
        a_matrix: Vec<(usize, usize)>,
        cplx_a_matrix: Vec<(usize, usize)>,
    ) -> Result<(), SolverError> {
        // Validate input matrices
        if a_matrix.is_empty() || cplx_a_matrix.is_empty() {
            return Err(SolverError::MatrixNonInvertible);
        }

        // Check for obviously singular patterns (empty rows/cols would cause issues)
        let max_row = a_matrix.iter().map(|(r, _)| *r).max().unwrap_or(0);
        let max_col = a_matrix.iter().map(|(_, c)| *c).max().unwrap_or(0);
        if max_row >= self.vars || max_col >= self.vars {
            return Err(SolverError::MatrixNonInvertible);
        }

        let mut a_matrix = a_matrix;
        a_matrix.sort_unstable();
        a_matrix.dedup();

        let mut trpl = Trpl::new();
        a_matrix
            .into_iter()
            .for_each(|(row, col)| trpl.append(row, col, Numeric::zero()));

        let mut cplx_a_matrix = cplx_a_matrix;
        cplx_a_matrix.sort_unstable();
        cplx_a_matrix.dedup();

        let pivot = self.vars;
        let mut cplx_trpl = Trpl::new();
        cplx_a_matrix.into_iter().for_each(|(row, col)| {
            cplx_trpl.append(row, col, Numeric::zero());
            cplx_trpl.append(row, col + pivot, Numeric::zero());
            cplx_trpl.append(row + pivot, col, Numeric::zero());
            cplx_trpl.append(row + pivot, col + pivot, Numeric::zero());
        });

        let mut sprs = Sprs::new();
        sprs.from_trpl(&trpl);

        self.symb = try_symbolic_factorization(&sprs)?;

        let mut cplx_sprs = Sprs::new();
        cplx_sprs.from_trpl(&cplx_trpl);

        self.cplx_symb = try_symbolic_factorization(&cplx_sprs)?;

        Ok(())
    }

    fn reset(&mut self) {
        self.a_mat.clear();
        self.b_vec.iter_mut().for_each(|val| *val = Numeric::zero());
        self.cplx_a_mat.clear();
        self.cplx_b_vec
            .iter_mut()
            .for_each(|val| *val = Numeric::zero());
    }
}

impl RSparseSolver {
    fn real_vec_to_complex_vec(&self) -> Vec<ComplexNumeric> {
        let pivot = self.vars;
        self.cplx_b_vec[..pivot]
            .iter()
            .zip(self.cplx_b_vec[pivot..].iter())
            .map(|(&re, &im)| Complex { re, im })
            .collect()
    }

    /// Updates the complex sparse workspace from the hashmap
    fn update_cplx_from_hashmap(&mut self) {
        self.cplx_sprs.p.clear();
        self.cplx_sprs.i.clear();
        self.cplx_sprs.x.clear();

        if self.cplx_a_mat.is_empty() {
            self.cplx_sprs.nzmax = 0;
            self.cplx_sprs.m = 0;
            self.cplx_sprs.n = 0;
            self.cplx_sprs.p.push(0);
            return;
        }

        let (max_row, max_col) = self
            .cplx_a_mat
            .iter()
            .fold((0, 0), |(max_r, max_c), ((r, c), _)| {
                (max_r.max(*r), max_c.max(*c))
            });

        self.cplx_sprs.m = 2 * (max_row + 1);
        self.cplx_sprs.n = 2 * (max_col + 1);

        let mut entries: Vec<_> = self
            .cplx_a_mat
            .iter()
            .flat_map(|(&(row, col), &val)| generate_complex_entries(row, col, val, self.vars))
            .collect();

        entries.sort_unstable_by(
            |(r1, c1, _), (r2, c2, _)| {
                if c1 != c2 { c1.cmp(c2) } else { r1.cmp(r2) }
            },
        );

        self.cplx_sprs.nzmax = entries.len();

        // Build column pointer array: p[j] = start index of column j
        let mut p = vec![0; self.cplx_sprs.n + 1];
        // FIXME: This can be written as an iterator
        for (idx, (_, col, _)) in entries.iter().enumerate() {
            p[col + 1] = idx as isize + 1;
        }
        // Fill in gaps for empty columns
        // FIXME: This can be written as an iterator
        for j in 0..self.cplx_sprs.n {
            if p[j + 1] == 0 {
                p[j + 1] = p[j];
            }
        }

        self.cplx_sprs.p = p;
        self.cplx_sprs.i = entries.iter().map(|(r, _, _)| *r).collect();
        self.cplx_sprs.x = entries.iter().map(|(_, _, v)| *v).collect();
    }

    /// Updates the sparse workspace from the hashmap
    pub fn update_from_hashmap(&mut self) {
        self.sprs.p.clear();
        self.sprs.i.clear();
        self.sprs.x.clear();

        if self.a_mat.is_empty() {
            self.sprs.nzmax = 0;
            self.sprs.m = 0;
            self.sprs.n = 0;
            self.sprs.p.push(0);
            return;
        }

        let (max_row, max_col) = self
            .a_mat
            .iter()
            .fold((0, 0), |(max_r, max_c), ((r, c), _)| {
                (max_r.max(*r), max_c.max(*c))
            });

        self.sprs.m = max_row + 1;
        self.sprs.n = max_col + 1;

        let mut entries: Vec<_> = self
            .a_mat
            .iter()
            .map(|(&(row, col), &val)| (row, col, val))
            .collect();

        entries.sort_unstable_by(
            |(r1, c1, _), (r2, c2, _)| {
                if c1 != c2 { c1.cmp(c2) } else { r1.cmp(r2) }
            },
        );

        self.sprs.nzmax = entries.len();

        // Build column pointer array: p[j] = start index of column j
        let mut p = vec![0; self.sprs.n + 1];
        // FIXME: This can be written as an iterator
        for (idx, (_, col, _)) in entries.iter().enumerate() {
            p[col + 1] = idx as isize + 1;
        }
        // Fill in gaps for empty columns
        // FIXME: This can be written as an iterator
        for j in 0..self.sprs.n {
            if p[j + 1] == 0 {
                p[j + 1] = p[j];
            }
        }

        self.sprs.p = p;

        self.sprs.i = entries.iter().map(|(r, _, _)| *r).collect();
        self.sprs.x = entries.iter().map(|(_, _, v)| *v).collect();
    }
}

fn ipvec(n: usize, p: &Option<Vec<isize>>, b: &[Numeric], x: &mut [Numeric]) {
    if let Some(pvec) = p.as_ref() {
        b.iter()
            .take(n)
            .zip(pvec.iter().take(n))
            .for_each(|(&val, &idx)| x[idx as usize] = val);
    } else {
        x[..n].copy_from_slice(&b[..n]);
    }
}

/// Helper function to perform symbolic factorization with panic handling
fn try_symbolic_factorization(sprs: &Sprs<Numeric>) -> Result<Option<Symb>, SolverError> {
    let result = panic::catch_unwind(AssertUnwindSafe(|| rsparse::sqr(sprs, 1, false)));

    result
        .map(Some)
        .map_err(|_| SolverError::MatrixNonInvertible)
}

/// Helper function to perform LU decomposition with panic handling
fn try_lu_decomposition(
    sprs: &Sprs<Numeric>,
    symb: &mut Symb,
) -> Result<Nmrc<Numeric>, SolverError> {
    let result = panic::catch_unwind(AssertUnwindSafe(|| rsparse::lu(sprs, symb, 1e-6)));

    match result {
        Ok(Ok(lu)) => Ok(lu),
        Ok(Err(_)) | Err(_) => Err(SolverError::MatrixNonInvertible),
    }
}

/// Generate complex matrix entries from a single complex value
fn generate_complex_entries(
    row: usize,
    col: usize,
    val: ComplexNumeric,
    vars: usize,
) -> [(usize, usize, Numeric); 4] {
    [
        (row, col, val.re),
        (row, col + vars, val.im),
        (row + vars, col, -val.im),
        (row + vars, col + vars, val.re),
    ]
}

//Opens some Methods for Testing reasons
#[cfg(test)]
impl RSparseSolver {
    /// Set matrix element with bounds checking and error logging
    fn set_matrix_element(
        matrix: &mut [Vec<Numeric>],
        row: usize,
        col: isize,
        val: Numeric,
        index: usize,
        m: usize,
        n: usize,
    ) {
        if row < m && col < n as isize {
            matrix[row][col as usize] = val;
        } else {
            log::error!(
                "Index out of bounds detected for element at index {index} (row={row}, col={col}, dims={m}x{n}). Skipping.",
            );
        }
    }

    /// Print a single matrix row in formatted style
    fn print_matrix_row(row_data: &[Numeric], n: usize) {
        print!("[");
        row_data.iter().take(n).enumerate().for_each(|(col, val)| {
            print!("{:>8.2}", val);
            if col < n - 1 {
                print!(", ");
            }
        });
        println!("]");
    }

    /// Returns the length of the vector `b_vec`.
    pub fn b_vec_len(&self) -> usize {
        self.b_vec.len()
    }

    /// Returns the length of the vector `b_vec`.
    pub fn cplx_b_vec_len(&self) -> usize {
        self.cplx_b_vec.len()
    }

    /// Returns a reference to the matrix `a_mat`.
    pub fn a_mat(&self) -> &HashMap<(usize, usize), Numeric> {
        &self.a_mat
    }

    /// Returns a reference to the matrix `a_mat`.
    pub fn a_mat_mut(&mut self) -> &mut HashMap<(usize, usize), Numeric> {
        &mut self.a_mat
    }

    /// Returns a reference to the vector `b_vec`.
    pub fn b_vec(&self) -> &Vec<Numeric> {
        &self.b_vec
    }

    /// Returns a reference to the vector `b_vec`.
    pub fn x_vec(&self) -> &Vec<Numeric> {
        &self.x_vec
    }

    /// Returns a reference to the matrix `cplx_a_mat`.
    pub fn cplx_a_mat(&self) -> &HashMap<(usize, usize), ComplexNumeric> {
        &self.cplx_a_mat
    }

    /// Returns a reference to the vector `cplx_b_vec`.
    pub fn cplx_b_vec(&self) -> &Vec<Numeric> {
        &self.cplx_b_vec
    }

    /// Returns a reference to the vector `cplx_b_vec`.
    pub fn sprs(&self) -> &Sprs<Numeric> {
        &self.sprs
    }

    pub fn print_matrix_from_trpl(triple: Trpl<Numeric>) {
        let m = triple.m;
        let n = triple.n;
        let p = triple.p;
        let i = triple.i;
        let x = triple.x;

        let mut matrix = vec![vec![0.0; n]; m];
        i.iter()
            .zip(p.iter())
            .zip(x.iter())
            .enumerate()
            .for_each(|(k, ((&row, &col), &val))| {
                Self::set_matrix_element(&mut matrix, row, col, val, k, m, n);
            });

        // Print the matrix in a formatted way.
        matrix.iter().take(m).for_each(|row_data| {
            Self::print_matrix_row(row_data, n);
        });
    }
}
