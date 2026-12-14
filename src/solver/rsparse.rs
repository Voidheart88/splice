use std::panic::{self, AssertUnwindSafe};

use super::{Solver, SolverError};
use crate::spot::*;
use num::{Complex, Zero};
use rsparse::data::{Sprs, Symb, Trpl};

/// A Solver implementation using the `RSparse` library.
///
/// This solver provides sparse matrix support for efficient handling of large,
/// sparse circuit matrices commonly encountered in electronic circuit simulations.
#[derive(Debug)]
pub struct RSparseSolver {
    vars: usize,
    /// The conductance matrix `A` as sparse entries (row, col, val)
    /// Sorted by (col, row) for efficient CSR conversion
    a_entries: Vec<(usize, usize, Numeric)>,
    /// The vector `b` as a dense vector.
    b_vec: Vec<Numeric>,
    /// The Solution vector `x`.
    x_vec: Vec<Numeric>,

    // Sparse Matrix Workspace
    sprs: Sprs<Numeric>,
    symb: Option<Symb>,

    /// Cached entry indices for fast in-place value updates
    /// Maps (row, col) -> index in a_entries for O(1) lookup after first iteration
    entry_index: Option<Vec<Option<usize>>>,

    /// The conductance matrix `A` as sparse entries
    cplx_a_entries: Vec<(usize, usize, ComplexNumeric)>,
    /// The vector `b` as a dense vector.
    cplx_b_vec: Vec<Numeric>,
    /// The Solution vector `x`.
    cplx_x_vec: Vec<Complex<Numeric>>,
    /// Work vector for the complex solve (real-valued 2n system).
    cplx_work: Vec<Numeric>,

    //Complex Sparse Matrix Workspace
    cplx_sprs: Sprs<Numeric>,
    cplx_symb: Option<Symb>,
}

impl Solver for RSparseSolver {
    /// Creates a new instance of the Solver with the given number of variables.
    fn new(vars: usize) -> Result<Self, SolverError> {
        let a_entries = Vec::new();
        let b_vec = vec![0.; vars];
        let x_vec = vec![0.; vars];
        let sprs = Sprs::new();

        let cplx_a_entries = Vec::new();
        let cplx_b_vec = vec![0.; 2 * vars];
        let cplx_x_vec = vec![ComplexNumeric { re: 0.0, im: 0.0 }; vars];
        let cplx_work = vec![0.; 2 * vars];
        let cplx_sprs = Sprs::new();

        Ok(Self {
            vars,
            a_entries,
            b_vec,
            x_vec,
            sprs,
            symb: None,
            entry_index: None,
            cplx_a_entries,
            cplx_b_vec,
            cplx_x_vec,
            cplx_work,
            cplx_sprs,
            cplx_symb: None,
        })
    }

    fn insert_a(&mut self, a_mat: &(usize, usize, Numeric)) {
        let (row, col, val) = *a_mat;

        // Fast path: if we have cached indices, update in-place
        if let Some(ref mut index_map) = self.entry_index {
            let flat_idx = row * self.vars + col;
            if let Some(entry_idx) = index_map.get(flat_idx).copied().flatten() {
                self.a_entries[entry_idx].2 += val;
                return;
            }
        }

        // Slow path: first iteration, just collect entries
        self.a_entries.push((row, col, val));
    }

    fn insert_b(&mut self, b_vec: &(usize, Numeric)) {
        let (row, val) = *b_vec;
        self.b_vec[row] += val;
    }

    fn insert_cplx_a(&mut self, a_mat: &(usize, usize, ComplexNumeric)) {
        let (row, col, val) = *a_mat;
        // For now, just push to Vec - complex solver uses different path
        self.cplx_a_entries.push((row, col, val));
    }

    fn insert_cplx_b(&mut self, b_vec: &(usize, ComplexNumeric)) {
        let (row, val) = *b_vec;
        let pivot = self.vars;
        self.cplx_b_vec[row] += val.re;
        self.cplx_b_vec[row + pivot] += val.im;
    }

    /// Solves the system of equations (Ax = B for x) and returns a reference to the solution.
    fn solve(&mut self) -> Result<&[Numeric], SolverError> {
        // Use fast update if we have cached indices (subsequent Newton iterations)
        if self.entry_index.is_some() {
            self.update_values_fast();
        } else {
            // First iteration: build structure and cache it
            self.build_from_entries();
        }

        let tolerance = NUMERIC_EPSILON;
        // Solve in place: b_vec <- solution (rsparse handles permutations
        // internally, same as the complex path below).
        let result = panic::catch_unwind(AssertUnwindSafe(|| {
            // Symbolic analysis depends only on the pattern - reuse it.
            if self.symb.is_none() {
                self.symb = Some(rsparse::sqr(&self.sprs, 1, false));
            }
            let symb = self.symb.as_mut().ok_or(rsparse::Error::NoPivot)?;
            let numeric = rsparse::lu(&self.sprs, symb, tolerance)?;

            // x = P*b; x = L\x; x = U\x; b = Q*x (the permutations are
            // `ipvec` from rsparse, re-applied here on cached buffers).
            Self::apply_inverse_permutation(numeric.pinv.as_deref(), &self.b_vec, &mut self.x_vec);
            rsparse::lsolve(&numeric.l, &mut self.x_vec);
            rsparse::usolve(&numeric.u, &mut self.x_vec);
            Self::apply_inverse_permutation(symb.q.as_deref(), &self.x_vec, &mut self.b_vec);
            Ok::<(), rsparse::Error>(())
        }));

        match result {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                log::error!("RSparse lusol failed: {e:?}");
                return Err(SolverError::MatrixNonInvertible);
            }
            Err(_) => {
                return Err(SolverError::MatrixNonInvertible);
            }
        }

        self.x_vec.copy_from_slice(&self.b_vec);

        // Zero entries for next iteration but keep structure (cached indices stay valid)
        self.a_entries
            .iter_mut()
            .for_each(|entry| entry.2 = Numeric::zero());
        self.b_vec.iter_mut().for_each(|val| *val = Numeric::zero());
        Ok(&self.x_vec)
    }

    fn clear_values(&mut self) {
        self.a_entries
            .iter_mut()
            .for_each(|entry| entry.2 = Numeric::zero());
        self.b_vec.iter_mut().for_each(|val| *val = Numeric::zero());
    }

    fn solve_cplx(&mut self) -> Result<&[ComplexNumeric], SolverError> {
        self.update_cplx_from_hashmap();

        let tolerance = NUMERIC_EPSILON;
        // Wrap RSparse LU solve in catch_unwind
        let result = panic::catch_unwind(AssertUnwindSafe(|| {
            // Symbolic analysis depends only on the pattern - reuse it.
            if self.cplx_symb.is_none() {
                self.cplx_symb = Some(rsparse::sqr(&self.cplx_sprs, 1, false));
            }
            let symb = self.cplx_symb.as_mut().ok_or(rsparse::Error::NoPivot)?;
            let numeric = rsparse::lu(&self.cplx_sprs, symb, tolerance)?;

            Self::apply_inverse_permutation(
                numeric.pinv.as_deref(),
                &self.cplx_b_vec,
                &mut self.cplx_work,
            );
            rsparse::lsolve(&numeric.l, &mut self.cplx_work);
            rsparse::usolve(&numeric.u, &mut self.cplx_work);
            Self::apply_inverse_permutation(
                symb.q.as_deref(),
                &self.cplx_work,
                &mut self.cplx_b_vec,
            );
            Ok::<(), rsparse::Error>(())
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

        self.fill_cplx_solution();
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
        self.a_entries.clear();
        // Stale indices would point into the cleared entry list
        self.entry_index = None;
        self.b_vec.iter_mut().for_each(|val| *val = Numeric::zero());
        self.cplx_a_entries.clear();
        self.cplx_b_vec
            .iter_mut()
            .for_each(|val| *val = Numeric::zero());
    }
}

impl RSparseSolver {
    /// Applies the inverse permutation `out[perm[k]] = input[k]`
    /// (a plain copy if `perm` is `None`) - the `ipvec` step of `lusol`.
    fn apply_inverse_permutation(
        perm: Option<&[isize]>,
        input: &[Numeric],
        output: &mut [Numeric],
    ) {
        match perm {
            Some(perm) => perm
                .iter()
                .zip(input.iter())
                .for_each(|(&index, &value)| output[index as usize] = value),
            None => output.copy_from_slice(input),
        }
    }

    /// Writes the real 2n solution into the complex solution vector.
    fn fill_cplx_solution(&mut self) {
        let pivot = self.vars;
        let (real, imag) = self.cplx_b_vec.split_at(pivot);
        self.cplx_x_vec
            .iter_mut()
            .zip(real.iter().zip(imag.iter()))
            .for_each(|(out, (&re, &im))| *out = Complex { re, im });
    }

    /// Updates the complex sparse workspace from the hashmap
    fn update_cplx_from_hashmap(&mut self) {
        self.cplx_sprs.p.clear();
        self.cplx_sprs.i.clear();
        self.cplx_sprs.x.clear();

        if self.cplx_a_entries.is_empty() {
            self.cplx_sprs.nzmax = 0;
            self.cplx_sprs.m = 0;
            self.cplx_sprs.n = 0;
            self.cplx_sprs.p.push(0);
            return;
        }

        let (max_row, max_col) = self
            .cplx_a_entries
            .iter()
            .fold((0, 0), |(max_r, max_c), &(r, c, _)| {
                (max_r.max(r), max_c.max(c))
            });

        self.cplx_sprs.m = 2 * (max_row + 1);
        self.cplx_sprs.n = 2 * (max_col + 1);

        let mut entries: Vec<_> = self
            .cplx_a_entries
            .iter()
            .flat_map(|&(row, col, val)| generate_complex_entries(row, col, val, self.vars))
            .collect();

        entries.sort_unstable_by(
            |(r1, c1, _), (r2, c2, _)| {
                if c1 != c2 { c1.cmp(c2) } else { r1.cmp(r2) }
            },
        );

        self.cplx_sprs.nzmax = entries.len();

        // Build column pointer array: p[j] = start index of column j
        let mut p = vec![0; self.cplx_sprs.n + 1];
        entries
            .iter()
            .enumerate()
            .for_each(|(idx, (_, col, _))| p[col + 1] = idx as isize + 1);
        // Fill in gaps for empty columns
        (0..self.cplx_sprs.n).for_each(|j| {
            if p[j + 1] == 0 {
                p[j + 1] = p[j];
            }
        });

        self.cplx_sprs.p = p;
        self.cplx_sprs.i = entries.iter().map(|(r, _, _)| *r).collect();
        self.cplx_sprs.x = entries.iter().map(|(_, _, v)| *v).collect();
    }

    /// Build sparse matrix from entries, sort, accumulate duplicates, and cache structure
    /// Called on first Newton iteration to discover sparsity pattern
    pub fn build_from_entries(&mut self) {
        self.sprs.p.clear();
        self.sprs.i.clear();
        self.sprs.x.clear();

        if self.a_entries.is_empty() {
            self.sprs.nzmax = 0;
            self.sprs.m = 0;
            self.sprs.n = 0;
            self.sprs.p.push(0);
            return;
        }

        // Sort by (col, row) for CSR format
        self.a_entries.sort_unstable_by(
            |(r1, c1, _), (r2, c2, _)| {
                if c1 != c2 { c1.cmp(c2) } else { r1.cmp(r2) }
            },
        );

        // Accumulate duplicates and build unique entries
        let unique_entries: Vec<(usize, usize, Numeric)> = self
            .a_entries
            .chunk_by(|a, b| (a.0, a.1) == (b.0, b.1))
            .map(|group| {
                let (row, col, _) = group[0];
                (row, col, group.iter().map(|(_, _, v)| v).sum())
            })
            .collect();

        // Replace with deduplicated entries
        self.a_entries = unique_entries;

        let (max_row, max_col) = self
            .a_entries
            .iter()
            .fold((0, 0), |(max_r, max_c), &(r, c, _)| {
                (max_r.max(r), max_c.max(c))
            });

        self.sprs.m = max_row + 1;
        self.sprs.n = max_col + 1;
        self.sprs.nzmax = self.a_entries.len();

        // Build column pointer array: p[j] = start index of column j
        let mut p = vec![0; self.sprs.n + 1];
        self.a_entries
            .iter()
            .enumerate()
            .for_each(|(idx, (_, col, _))| p[col + 1] = idx as isize + 1);
        // Fill in gaps for empty columns
        (0..self.sprs.n).for_each(|j| {
            if p[j + 1] == 0 {
                p[j + 1] = p[j];
            }
        });

        self.sprs.p = p;
        self.sprs.i = self.a_entries.iter().map(|(r, _, _)| *r).collect();
        self.sprs.x = self.a_entries.iter().map(|(_, _, v)| *v).collect();

        // Build index cache for O(1) updates on subsequent iterations
        self.build_entry_index_cache();
    }

    /// Build lookup table: (row, col) -> index in a_entries
    /// Enables O(1) direct updates without HashMap or sorting
    fn build_entry_index_cache(&mut self) {
        let mut index_map = vec![None; self.vars * self.vars];

        let vars = self.vars;
        let cache_len = index_map.len();
        self.a_entries
            .iter()
            .enumerate()
            .filter(|(_, (row, col, _))| *row * vars + *col < cache_len)
            .for_each(|(idx, &(row, col, _))| index_map[row * vars + col] = Some(idx));

        self.entry_index = Some(index_map);
    }

    /// Fast update using cached indices - only updates values, no sorting
    /// This is 10-50x faster than build_from_entries() for repeated solves
    pub fn update_values_fast(&mut self) {
        // If structure grew since last build (e.g. device region change), rebuild
        if self.entry_index.is_none() || self.a_entries.len() != self.sprs.nzmax {
            self.build_from_entries();
            return;
        }

        // Structure unchanged - just copy values into existing matrix structure
        self.sprs.x.clear();
        self.sprs.x.reserve(self.a_entries.len());
        self.sprs
            .x
            .extend(self.a_entries.iter().map(|&(_, _, val)| val));
    }
}

/// Helper function to perform symbolic factorization with panic handling
fn try_symbolic_factorization(sprs: &Sprs<Numeric>) -> Result<Option<Symb>, SolverError> {
    let result = panic::catch_unwind(AssertUnwindSafe(|| rsparse::sqr(sprs, 1, false)));

    result
        .map(Some)
        .map_err(|_| SolverError::MatrixNonInvertible)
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

    /// Returns a reference to the matrix entries `a_entries`.
    pub fn a_entries(&self) -> &Vec<(usize, usize, Numeric)> {
        &self.a_entries
    }

    /// Looks up the accumulated value at `(row, col)`, if present.
    /// Sums duplicates that may exist before `build_from_entries` merges them.
    pub fn a_entry(&self, row: usize, col: usize) -> Option<Numeric> {
        let matching: Vec<Numeric> = self
            .a_entries
            .iter()
            .filter(|(r, c, _)| *r == row && *c == col)
            .map(|(_, _, v)| *v)
            .collect();
        (!matching.is_empty()).then(|| matching.iter().sum())
    }

    /// Returns a mutable reference to the matrix entries `a_entries`.
    pub fn a_entries_mut(&mut self) -> &mut Vec<(usize, usize, Numeric)> {
        &mut self.a_entries
    }

    /// Returns a reference to the vector `b_vec`.
    pub fn b_vec(&self) -> &Vec<Numeric> {
        &self.b_vec
    }

    /// Returns a reference to the vector `b_vec`.
    pub fn x_vec(&self) -> &Vec<Numeric> {
        &self.x_vec
    }

    /// Returns a reference to the matrix entries `cplx_a_entries`.
    pub fn cplx_a_entries(&self) -> &Vec<(usize, usize, ComplexNumeric)> {
        &self.cplx_a_entries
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
