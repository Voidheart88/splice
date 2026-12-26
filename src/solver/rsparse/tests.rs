//! Unit tests for the RSparse solver internals.

use super::*;

/// [RSparse] a complex entry expands into the real-valued 2x2 block
///
/// **Given** the complex value 2+3i at (1,1) in a 2-variable system
/// **When** `generate_complex_entries` is called
/// **Then** it returns the four real entries with the negated imaginary part
///
/// **Mutation coverage**
/// - `src/solver/rsparse.rs` - `generate_complex_entries`
///   (kills the `-` deletion on the lower-left entry)
///
/// **Characterization**
/// - Complex (2+3i) at (1,1) expands to the exact real 2x2 block with -3 on the lower-left.
///
/// Tags: [contract,solver,numerical]
#[test]
fn complex_entry_expands_to_four_reals() {
    assert_eq!(
        generate_complex_entries(1, 1, ComplexNumeric::new(2.0, 3.0), 2),
        [(1, 1, 2.0), (1, 3, 3.0), (3, 1, -3.0), (3, 3, 2.0)]
    );
}

/// [RSparse] the entry cache maps each (row, col) to its a_entries index
///
/// **Given** three matrix entries
/// **When** `build_entry_index_cache` runs
/// **Then** each (row, col) maps to its sorted position
///
/// **Mutation coverage**
/// - `src/solver/rsparse.rs` - `RSparseSolver::build_entry_index_cache`
///   (kills the `()` replacement and `*` -> `+`/`/`)
///
/// **Characterization**
/// - Cache maps each (row, col) to its sorted a_entries position.
///
/// Tags: [contract,solver]
#[test]
fn entry_cache_maps_positions() {
    let mut solver = RSparseSolver::new(2).expect("construction");
    solver
        .try_init(vec![(0, 0), (0, 1), (1, 0)], vec![(0, 0)])
        .expect("init");
    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(1, 0, 2.0));
    solver.insert_a(&(0, 1, 3.0));
    solver.insert_a(&(1, 1, 4.0));
    solver.build_from_entries();
    let cache = solver.entry_index.as_ref().expect("cache");
    // sorted (col, row): (0,0)=0, (1,0)=1, (0,1)=2 -> flat row*vars+col
    assert_eq!(cache[0], Some(0));
    assert_eq!(cache[2], Some(1));
    assert_eq!(cache[1], Some(2));
    assert_eq!(cache[3], Some(3));
}

/// [RSparse] out-of-range entries are filtered from the cache
///
/// **Given** an entry with row == vars
/// **When** `build_entry_index_cache` runs
/// **Then** it does not index past the cache (no panic)
///
/// **Mutation coverage**
/// - `src/solver/rsparse.rs` - `RSparseSolver::build_entry_index_cache`
///   (kills `<` -> `<=` on the bounds filter)
///
/// **Characterization**
/// - An entry with row == vars must be skipped without panicking; cache stays 4 long.
///
/// Tags: [contract,solver,boundary]
#[test]
fn entry_cache_ignores_out_of_range_entries() {
    let mut solver = RSparseSolver::new(2).expect("construction");
    solver
        .try_init(vec![(0, 0), (0, 1), (1, 0), (1, 1)], vec![(0, 0)])
        .expect("init");
    solver.a_entries.push((2, 0, 1.0)); // row == vars -> flat index == cache_len
    solver.build_entry_index_cache();
    let cache = solver.entry_index.as_ref().expect("cache");
    assert_eq!(cache.len(), 4);
}

/// [RSparse] fast update rebuilds when the structure grew
///
/// **Given** a built solver and one more entry
/// **When** `update_values_fast` runs
/// **Then** the matrix structure is rebuilt to include it
///
/// **Mutation coverage**
/// - `src/solver/rsparse.rs` - `RSparseSolver::update_values_fast`
///   (kills `||` -> `&&` and `!=` -> `==` on the rebuild condition)
///
/// **Characterization**
/// - After growing the entry list, nzmax must match the entry count.
///
/// Tags: [contract,solver]
#[test]
fn fast_update_rebuilds_on_growth() {
    let mut solver = RSparseSolver::new(2).expect("construction");
    solver
        .try_init(vec![(0, 0), (0, 1), (1, 0), (1, 1)], vec![(0, 0)])
        .expect("init");
    solver.insert_a(&(0, 0, 1.0));
    solver.build_from_entries();
    solver.a_entries.push((1, 1, 2.0)); // structure grows
    solver.update_values_fast();
    assert_eq!(solver.sprs.nzmax, solver.a_entries.len());
}

/// [RSparse] symbolic factorization returns a usable symbolic object
///
/// **Given** a non-empty sparse matrix
/// **When** `try_symbolic_factorization` is called
/// **Then** it returns `Ok(Some(_))`
///
/// **Characterization**
/// - Only checks Ok(Some(_)); the symbolic object's contents are not verified.
///
/// Tags: [contract,solver,fragile]
#[test]
fn symbolic_factorization_returns_some() {
    let mut solver = RSparseSolver::new(2).expect("construction");
    solver
        .try_init(vec![(0, 0), (1, 1)], vec![(0, 0)])
        .expect("init");
    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(1, 1, 1.0));
    solver.build_from_entries();
    assert!(matches!(
        try_symbolic_factorization(&solver.sprs),
        Ok(Some(_))
    ));
}

/// [RSparse] empty column gaps in the pointer array are filled
///
/// **Given** entries in columns 0 and 2 only
/// **When** `build_from_entries` runs
/// **Then** the column pointer array is [0, 2, 2, 3]
///
/// **Mutation coverage**
/// - `src/solver/rsparse.rs` - `RSparseSolver::build_from_entries`
///   (kills `p[j + 1] = p[j]` -> `p[j * 1] = p[j]`, a no-op that leaves the
///   gap at zero)
///
/// **Characterization**
/// - Exact CSC pointer array including a repeated pointer for the empty column 1.
///
/// Tags: [contract,solver,numerical]
#[test]
fn build_from_entries_fills_column_gaps() {
    let mut solver = RSparseSolver::new(3).expect("construction");
    let dense: Vec<(usize, usize)> = (0..3).flat_map(|r| (0..3).map(move |c| (r, c))).collect();
    solver.try_init(dense.clone(), dense).expect("init");
    solver.insert_a(&(0, 0, 1.0));
    solver.insert_a(&(1, 0, 2.0));
    solver.insert_a(&(2, 2, 3.0));
    solver.build_from_entries();
    assert_eq!(solver.sprs.p, vec![0, 2, 2, 3]);
}

/// [RSparse] complex structure covers both halves and empty columns
///
/// **Given** a single complex entry at (2,2) in a 3-variable system
/// **When** `update_cplx_from_hashmap` runs
/// **Then** the matrix is 6x6 and the column pointers fill the empty columns
///
/// **Mutation coverage**
/// - `src/solver/rsparse.rs` - `RSparseSolver::update_cplx_from_hashmap`
///   (kills `2 * (max + 1)` -> `2 + (max + 1)` and `p[j + 1] = p[j]`)
///
/// **Characterization**
/// - Complex matrix is 6x6 for 3 variables and the pointer array fills empty columns.
///
/// Tags: [contract,solver,numerical]
#[test]
fn cplx_structure_covers_empty_columns() {
    let mut solver = RSparseSolver::new(3).expect("construction");
    solver.insert_cplx_a(&(2, 2, ComplexNumeric::new(1.0, 1.0)));
    solver.update_cplx_from_hashmap();
    assert_eq!(solver.cplx_sprs.m, 6);
    assert_eq!(solver.cplx_sprs.n, 6);
    assert_eq!(solver.cplx_sprs.p, vec![0, 0, 0, 2, 2, 2, 4]);
}
