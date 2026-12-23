use crate::{models::Pairs, spot::Numeric};

/// Test Pairs creation with initial data
///
/// **Given** an array of two (index, value) pairs
/// **When** Pairs::new() is called
/// **Then** the Pairs should have correct length and not be empty
///
/// **Characterization**
/// - len and is_empty on a two-entry Pairs.
///
/// Tags: [contract,models]
#[test]
fn test_pairs_creation() {
    // Given: an array of two (index, value) pairs
    // When: Pairs::new() is called
    let pairs: Pairs<Numeric, 2> = Pairs::new(&[(0, 1.0), (1, 2.0)]);
    // Then: the Pairs should have correct length and not be empty
    assert_eq!(pairs.len(), 2);
    assert!(!pairs.is_empty());
}

/// Test Pairs indexing access
///
/// **Given** a Pairs with two elements
/// **When** elements are accessed by index
/// **Then** the correct (index, value) tuples should be returned
///
/// **Characterization**
/// - Index operator returns the stored tuples in order.
///
/// Tags: [contract,models]
#[test]
fn test_pairs_indexing() {
    // Given: a Pairs with two elements
    let pairs: Pairs<Numeric, 2> = Pairs::new(&[(0, 1.0), (1, 2.0)]);
    // When: elements are accessed by index
    // Then: the correct (index, value) tuples should be returned
    assert_eq!(pairs[0], (0, 1.0));
    assert_eq!(pairs[1], (1, 2.0));
}

/// Test Pairs index out of bounds panic
///
/// **Given** a Pairs with capacity 2
/// **When** accessing index 2 (out of bounds)
/// **Then** it should panic with bounds error message
///
/// **Characterization**
/// - Out-of-bounds read panics with the exact message.
///
/// Tags: [contract,models,boundary]
#[test]
#[should_panic(expected = "Index 2 out of bounds")]
fn test_pairs_index_out_of_bounds() {
    // Given: a Pairs with capacity 2
    let pairs: Pairs<Numeric, 2> = Pairs::new(&[(0, 1.0), (1, 2.0)]);
    // When: accessing index 2 (out of bounds)
    let _ = &pairs[2];
    // Then: it should panic with bounds error message
}

/// Test Pairs iteration
///
/// **Given** a Pairs with three elements
/// **When** iterating through all elements
/// **Then** each element should be returned in order
///
/// **Characterization**
/// - Iterator yields entries in order and then None.
///
/// Tags: [contract,models]
#[test]
fn test_pairs_iteration() {
    // Given: a Pairs with three elements
    let pairs: Pairs<Numeric, 3> = Pairs::new(&[(0, 1.0), (1, 2.0), (2, 3.0)]);
    let mut iter = pairs.into_iter();

    // When: iterating through all elements
    // Then: each element should be returned in order
    assert_eq!(iter.next(), Some(&(0, 1.0)));
    assert_eq!(iter.next(), Some(&(1, 2.0)));
    assert_eq!(iter.next(), Some(&(2, 3.0)));
    assert_eq!(iter.next(), None);
}

/// Test Pairs iterator size hint
///
/// **Given** a Pairs with three elements
/// **When** creating an iterator and checking size_hint
/// **Then** it should report exact size of 3
///
/// **Characterization**
/// - size_hint reports the exact remaining size.
///
/// Tags: [contract,models]
#[test]
fn test_pairs_size_hint() {
    // Given: a Pairs with three elements
    let pairs: Pairs<Numeric, 3> = Pairs::new(&[(0, 1.0), (1, 2.0), (2, 3.0)]);
    // When: creating an iterator and checking size_hint
    let iter = pairs.into_iter();
    // Then: it should report exact size of 3
    assert_eq!(iter.size_hint(), (3, Some(3)));
}

/// Test Pairs iterator exact size
///
/// **Given** a Pairs with two elements
/// **When** creating an iterator and calling len()
/// **Then** it should return the exact length
///
/// **Characterization**
/// - ExactSizeIterator::len reports two.
///
/// Tags: [contract,models]
#[test]
fn test_pairs_exact_size() {
    // Given: a Pairs with two elements
    let pairs: Pairs<Numeric, 2> = Pairs::new(&[(0, 1.0), (1, 2.0)]);
    // When: creating an iterator and calling len()
    let iter = pairs.into_iter();
    // Then: it should return the exact length
    assert_eq!(iter.len(), 2);
}

/// Test Pairs with empty data
///
/// **Given** an empty array for Pairs creation
/// **When** Pairs::new() is called with empty data
/// **Then** the Pairs should be empty and iteration should yield nothing
///
/// **Characterization**
/// - Empty data: len 0, is_empty and zero iteration.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_pairs_empty() {
    // Given: an empty array for Pairs creation
    let pairs: Pairs<Numeric, 2> = Pairs::new(&[]);
    // When: Pairs::new() is called with empty data
    // Then: the Pairs should be empty and iteration should yield nothing
    assert_eq!(pairs.len(), 0);
    assert!(pairs.is_empty());
    assert_eq!(pairs.into_iter().count(), 0);
}

/// Test Pairs capacity usage
///
/// **Given** a Pairs with capacity 2 and 2 elements
/// **When** the Pairs is created
/// **Then** it should use the full capacity
///
/// **Characterization**
/// - Only asserts len == 2 - a subset of test_pairs_creation.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_pairs_capacity() {
    // Given: a Pairs with capacity 2 and 2 elements
    // When: the Pairs is created
    let pairs: Pairs<Numeric, 2> = Pairs::new(&[(0, 1.0), (1, 2.0)]);
    // Then: it should use the full capacity
    assert_eq!(pairs.len(), 2);
}

/// Test Pairs capacity exceeded panic
///
/// **Given** a Pairs with capacity 2 but 3 elements provided
/// **When** Pairs::new() is called
/// **Then** it should panic with capacity exceeded message
///
/// **Characterization**
/// - Construction beyond capacity panics with the exact message.
///
/// Tags: [contract,models,boundary]
#[test]
#[should_panic(expected = "Initial data length exceeds the capacity N")]
fn test_pairs_capacity_exceeded() {
    // Given: a Pairs with capacity 2 but 3 elements provided
    // When: Pairs::new() is called
    let _ = Pairs::<Numeric, 2>::new(&[(0, 1.0), (1, 2.0), (2, 3.0)]);
    // Then: it should panic with capacity exceeded message
}

/// Test Pairs as_slice exposes only valid entries
///
/// **Given** a Pairs with two entries and capacity 4
/// **When** as_slice() is called
/// **Then** only the two valid entries are returned
///
/// **Characterization**
/// - as_slice exposes only the valid entries, not the padding.
///
/// Tags: [contract,models]
#[test]
fn test_pairs_as_slice() {
    // Given: two valid entries
    let pairs: Pairs<Numeric, 4> = Pairs::new(&[(2, 5.0), (7, 9.0)]);

    // When/Then: the slice has exactly the valid entries
    assert_eq!(pairs.as_slice(), &[(2, 5.0), (7, 9.0)]);
}

/// Test Pairs index_mut writes valid entries
///
/// **Given** a Pairs with one entry
/// **When** index 0 is assigned
/// **Then** the new value is stored
///
/// **Mutation coverage**
/// - `src/models/pairs.rs` - `<impl IndexMut<usize> for Pairs<T, N>>::index_mut`
///   (kills `Box::leak` substitution and `>=`→`<`)
///
/// **Characterization**
/// - IndexMut writes through to the stored entry.
///
/// Tags: [contract,models]
#[test]
fn test_pairs_index_mut() {
    // Given: one entry
    let mut pairs: Pairs<Numeric, 4> = Pairs::new(&[(2, 5.0)]);

    // When: index 0 is assigned
    pairs[0] = (9, 11.0);

    // Then: the new value is stored
    assert_eq!(pairs[0], (9, 11.0));
}

/// Test Pairs index_mut panics at the length boundary
///
/// **Given** a Pairs with one entry
/// **When** index 1 is assigned
/// **Then** it panics with the bounds message
///
/// **Characterization**
/// - Out-of-bounds write panics with the length in the message.
///
/// Tags: [contract,models,boundary]
#[test]
#[should_panic(expected = "Index 1 out of bounds for Pairs with length 1")]
fn test_pairs_index_mut_out_of_bounds() {
    // Given: one entry
    let mut pairs: Pairs<Numeric, 2> = Pairs::new(&[(0, 1.0)]);

    // When: index 1 is assigned
    pairs[1] = (1, 2.0);
    // Then: it panics
}

/// Test Pairs iterator size_hint and len count down
///
/// **Given** a Pairs with three entries
/// **When** one entry is consumed
/// **Then** size_hint and len report the remaining count
///
/// **Mutation coverage**
/// - `src/models/pairs.rs` - `<impl Iterator for PairsIter<'a, T, N>>::size_hint`
///   (kills `-`→`+` and `Some`→`None` substitutions)
/// - `src/models/pairs.rs` - `<impl ExactSizeIterator for PairsIter<'_, T, N>>::len`
///   (kills `-`→`+`)
///
/// **Characterization**
/// - size_hint and len count down after consuming one entry.
///
/// Tags: [contract,models]
#[test]
fn test_pairs_size_hint_counts_down() {
    // Given: three entries
    let pairs: Pairs<Numeric, 3> = Pairs::new(&[(0, 1.0), (1, 2.0), (2, 3.0)]);

    // When: one entry is consumed
    let mut iter = pairs.into_iter();
    assert_eq!(iter.size_hint(), (3, Some(3)));
    assert_eq!(iter.len(), 3);
    iter.next();

    // Then: remaining count is two
    assert_eq!(iter.size_hint(), (2, Some(2)));
    assert_eq!(iter.len(), 2);
}

/// Test Pairs data padding
///
/// **Given** a Pairs with one entry and capacity 4
/// **When** data() is called
/// **Then** the padded array is returned
///
/// **Characterization**
/// - data() returns the entry followed by zero padding.
///
/// Tags: [contract,models]
#[test]
fn test_pairs_data_padding() {
    // Given: one entry
    let pairs: Pairs<Numeric, 4> = Pairs::new(&[(3, 7.0)]);

    // When/Then: data returns the entry plus zero padding
    assert_eq!(pairs.data(), [(3, 7.0), (0, 0.0), (0, 0.0), (0, 0.0)]);
}
