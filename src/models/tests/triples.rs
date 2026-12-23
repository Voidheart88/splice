use num::One;

use crate::models::{StampIndices, Triples};
use crate::spot::*;

/// Test Triples initialization with one element
///
/// **Given** a single (row, col, value) triplet
/// **When** Triples::new() is called
/// **Then** the Triples should contain exactly that element
///
/// **Characterization**
/// - One triplet round-trips through len and data.
///
/// Tags: [contract,models]
#[test]
fn init_one_triple() {
    // Given: a single (row, col, value) triplet
    let triplet = (0, 0, Numeric::one());
    // When: Triples::new() is called
    let triples = Triples::new(&[triplet]);

    // Then: the Triples should contain exactly that element
    assert_eq!(triples.len(), 1);
    assert_eq!(triples.data(), [(0, 0, Numeric::one())]);
}

/// Test Triples initialization with two elements
///
/// **Given** two (row, col, value) triplets
/// **When** Triples::new() is called
/// **Then** the Triples should contain both elements
///
/// **Characterization**
/// - Two numeric triplets round-trip in order.
///
/// Tags: [contract,models]
#[test]
fn init_two_triple() {
    // Given: two (row, col, value) triplets
    let triplet_1 = (0, 0, Numeric::one());
    let triplet_2 = (1, 1, Numeric::one() + Numeric::one());
    // When: Triples::new() is called
    let triples = Triples::new(&[triplet_1, triplet_2]);

    // Then: the Triples should contain both elements
    assert_eq!(triples.len(), 2);
    assert_eq!(
        triples.data(),
        [
            (0, 0, Numeric::one()),
            (1, 1, Numeric::one() + Numeric::one())
        ]
    );
}

/// Test Triples initialization with complex numbers
///
/// **Given** two ComplexNumeric triplets
/// **When** Triples::new() is called
/// **Then** the Triples should store complex values correctly
///
/// **Characterization**
/// - Complex triplets round-trip in order.
///
/// Tags: [contract,models]
#[test]
fn init_complex_two_triple() {
    // Given: two ComplexNumeric triplets
    let triplet_1 = (0, 0, ComplexNumeric::one());
    let triplet_2 = (1, 1, ComplexNumeric::one() + ComplexNumeric::one());
    // When: Triples::new() is called
    let triples = Triples::new(&[triplet_1, triplet_2]);

    // Then: the Triples should store complex values correctly
    assert_eq!(triples.len(), 2);
    assert_eq!(
        triples.data(),
        [
            (0, 0, ComplexNumeric::one()),
            (1, 1, ComplexNumeric::one() + ComplexNumeric::one())
        ]
    );
}

/// Test Triples is_empty for empty and non-empty containers
///
/// **Given** an empty and a non-empty Triples
/// **When** is_empty() is called
/// **Then** it is true only for the empty container
///
/// **Mutation coverage**
/// - `src/models/triples.rs` - `Triples<T, N>::is_empty`
///   (kills `true`/`false` substitutions and `==`→`!=`)
///
/// **Characterization**
/// - is_empty is true only for the empty container.
///
/// Tags: [contract,models,boundary]
#[test]
fn is_empty_reflects_length() {
    // Given: empty and non-empty containers
    let empty: Triples<Numeric, 4> = Triples::new(&[]);
    let one: Triples<Numeric, 4> = Triples::new(&[(0, 1, 1.0)]);

    // When/Then: is_empty tracks the length
    assert!(empty.is_empty());
    assert!(!one.is_empty());
}

/// Test Triples as_slice only exposes valid entries
///
/// **Given** a Triples with two entries and capacity 4
/// **When** as_slice() is called
/// **Then** only the two valid entries are returned
///
/// **Characterization**
/// - as_slice exposes valid entries only, not the padding.
///
/// Tags: [contract,models]
#[test]
fn as_slice_exposes_only_valid_entries() {
    // Given: two valid entries
    let triples: Triples<Numeric, 4> = Triples::new(&[(1, 2, 3.0), (4, 5, 6.0)]);

    // When/Then: the slice has exactly the valid entries
    assert_eq!(triples.as_slice(), &[(1, 2, 3.0), (4, 5, 6.0)]);
}

/// Test Triples index reads valid entries
///
/// **Given** a Triples with two entries
/// **When** entries are read by index
/// **Then** the stored values are returned
///
/// **Characterization**
/// - Index reads the stored entries.
///
/// Tags: [contract,models]
#[test]
fn index_reads_valid_entry() {
    // Given: two entries
    let triples: Triples<Numeric, 4> = Triples::new(&[(1, 2, 3.0), (4, 5, 6.0)]);

    // When/Then: both indices return their entry
    assert_eq!(triples[0], (1, 2, 3.0));
    assert_eq!(triples[1], (4, 5, 6.0));
}

/// Test Triples index panics at the length boundary
///
/// **Given** a Triples with two entries
/// **When** index 2 is accessed
/// **Then** it panics with the bounds message
///
/// **Mutation coverage**
/// - `src/models/triples.rs` - `<impl Index<usize> for Triples<T, N>>::index`
///   (kills `>=`→`>` boundary substitution)
///
/// **Characterization**
/// - Out-of-bounds read panics with the exact message and length.
///
/// Tags: [contract,models,boundary]
#[test]
#[should_panic(expected = "Index 2 out of bounds for Triples with length 2")]
fn index_panics_at_length_boundary() {
    // Given: two entries
    let triples: Triples<Numeric, 4> = Triples::new(&[(1, 2, 3.0), (4, 5, 6.0)]);

    // When: index 2 is accessed
    let _ = triples[2];
    // Then: it panics
}

/// Test Triples index_mut writes valid entries
///
/// **Given** a Triples with one entry
/// **When** index 0 is assigned
/// **Then** the new value is stored
///
/// **Mutation coverage**
/// - `src/models/triples.rs` - `<impl IndexMut<usize> for Triples<T, N>>::index_mut`
///   (kills `Box::leak` substitution and `>=`→`<`)
///
/// **Characterization**
/// - IndexMut writes the new entry.
///
/// Tags: [contract,models]
#[test]
fn index_mut_writes_valid_entry() {
    // Given: one entry
    let mut triples: Triples<Numeric, 4> = Triples::new(&[(1, 2, 3.0)]);

    // When: index 0 is assigned
    triples[0] = (7, 8, 9.0);

    // Then: the new value is stored
    assert_eq!(triples[0], (7, 8, 9.0));
}

/// Test Triples index_mut panics at the length boundary
///
/// **Given** a Triples with one entry
/// **When** index 1 is assigned
/// **Then** it panics with the bounds message
///
/// **Mutation coverage**
/// - `src/models/triples.rs` - `<impl IndexMut<usize> for Triples<T, N>>::index_mut`
///   (kills `>=`→`<` boundary substitution)
///
/// **Characterization**
/// - Out-of-bounds write panics with the exact message.
///
/// Tags: [contract,models,boundary]
#[test]
#[should_panic(expected = "Index 1 out of bounds for Triples with length 1")]
fn index_mut_panics_at_length_boundary() {
    // Given: one entry
    let mut triples: Triples<Numeric, 4> = Triples::new(&[(1, 2, 3.0)]);

    // When: index 1 is assigned
    triples[1] = (0, 0, 0.0);
    // Then: it panics
}

/// Test Triples iterator yields exactly the valid entries
///
/// **Given** a Triples with two entries
/// **When** the iterator is consumed
/// **Then** both entries appear once, then None
///
/// **Mutation coverage**
/// - `src/models/triples.rs` - `<impl Iterator for TriplesIter<'a, T, N>>::next`
///   (kills `None` substitution, `<`→`==`, `<`→`<=`, `+=`→`-=`, `+=`→`*=`)
///
/// **Characterization**
/// - Iterator yields each valid entry once and then None.
///
/// Tags: [contract,models]
#[test]
fn iterator_yields_exactly_the_valid_entries() {
    // Given: two entries
    let triples: Triples<Numeric, 4> = Triples::new(&[(1, 2, 3.0), (4, 5, 6.0)]);

    // When: the iterator is consumed
    let mut iter = triples.into_iter();

    // Then: each entry appears exactly once
    assert_eq!(iter.next(), Some(&(1, 2, 3.0)));
    assert_eq!(iter.next(), Some(&(4, 5, 6.0)));
    assert_eq!(iter.next(), None);
    assert_eq!(iter.next(), None);
}

/// Test Triples iterator size_hint and len count down
///
/// **Given** a Triples with two entries
/// **When** entries are consumed one by one
/// **Then** size_hint and ExactSizeIterator::len report the remaining count
///
/// **Mutation coverage**
/// - `src/models/triples.rs` - `<impl Iterator for TriplesIter<'a, T, N>>::size_hint`
///   (kills `(0, None)` and `(0, Some(0))` substitutions)
/// - `src/models/triples.rs` - `<impl ExactSizeIterator for TriplesIter<'_, T, N>>::len`
///   (kills `0` substitution)
///
/// **Characterization**
/// - size_hint and len count down exactly to zero.
///
/// Tags: [contract,models]
#[test]
fn iterator_size_hint_counts_down() {
    // Given: two entries
    let triples: Triples<Numeric, 4> = Triples::new(&[(1, 2, 3.0), (4, 5, 6.0)]);

    // When: entries are consumed
    let mut iter = triples.into_iter();

    // Then: remaining counts decrease exactly
    assert_eq!(iter.size_hint(), (2, Some(2)));
    assert_eq!(iter.len(), 2);
    iter.next();
    assert_eq!(iter.size_hint(), (1, Some(1)));
    assert_eq!(iter.len(), 1);
    iter.next();
    assert_eq!(iter.size_hint(), (0, Some(0)));
    assert_eq!(iter.len(), 0);
}

/// Test StampIndices accessors
///
/// **Given** a StampIndices with two entries
/// **When** len, is_empty, as_slice, to_vec and data are called
/// **Then** they expose exactly the valid entries and padded data
///
/// **Mutation coverage**
/// - `src/models/triples.rs` - `StampIndices<N>::to_vec`
///   (kills `vec![]` and element substitutions)
///
/// **Characterization**
/// - StampIndices accessors expose valid entries and padded data.
///
/// Tags: [contract,models]
#[test]
fn stamp_indices_exposes_valid_entries() {
    // Given: two entries
    let idx: StampIndices<4> = StampIndices::new(&[(1, 2), (3, 4)]);

    // When/Then: accessors expose the valid entries
    assert_eq!(idx.len(), 2);
    assert!(!idx.is_empty());
    assert_eq!(idx.as_slice(), &[(1, 2), (3, 4)]);
    assert_eq!(idx.to_vec(), vec![(1, 2), (3, 4)]);
    assert_eq!(idx.data(), [(1, 2), (3, 4), (0, 0), (0, 0)]);
}

/// Test empty StampIndices
///
/// **Given** an empty StampIndices
/// **When** accessors are called
/// **Then** it reports empty with no entries
///
/// **Characterization**
/// - Empty StampIndices: len 0, is_empty, empty slice and vec.
///
/// Tags: [contract,models,boundary]
#[test]
fn stamp_indices_empty() {
    // Given: an empty StampIndices
    let idx: StampIndices<2> = StampIndices::new(&[]);

    // When/Then: it is empty
    assert_eq!(idx.len(), 0);
    assert!(idx.is_empty());
    assert_eq!(idx.as_slice(), &[]);
    assert_eq!(idx.to_vec(), Vec::<(usize, usize)>::new());
}

/// Test Triples capacity assertion
///
/// **Given** three entries for a capacity-2 Triples
/// **When** Triples::new() is called
/// **Then** it panics with the capacity message
///
/// **Characterization**
/// - Capacity overflow panics with the documented message.
///
/// Tags: [contract,models,boundary]
#[test]
#[should_panic(expected = "Initial data length exceeds the capacity N")]
fn triples_new_panics_when_capacity_exceeded() {
    let _: Triples<Numeric, 2> = Triples::new(&[(0, 0, 1.0), (1, 1, 1.0), (2, 2, 1.0)]);
}

/// Test StampIndices capacity assertion
///
/// **Given** three entries for a capacity-2 StampIndices
/// **When** StampIndices::new() is called
/// **Then** it panics with the capacity message
///
/// **Characterization**
/// - Capacity overflow panics with the documented message.
///
/// Tags: [contract,models,boundary]
#[test]
#[should_panic(expected = "Initial data length exceeds the capacity N")]
fn stamp_indices_new_panics_when_capacity_exceeded() {
    let _: StampIndices<2> = StampIndices::new(&[(0, 0), (1, 1), (2, 2)]);
}
