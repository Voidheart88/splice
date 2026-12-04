use crate::{models::Pairs, spot::Numeric};

/// Test Pairs creation with initial data
///
/// **Given** an array of two (index, value) pairs
/// **When** Pairs::new() is called
/// **Then** the Pairs should have correct length and not be empty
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
#[test]
#[should_panic(expected = "Initial data length exceeds the capacity N")]
fn test_pairs_capacity_exceeded() {
    // Given: a Pairs with capacity 2 but 3 elements provided
    // When: Pairs::new() is called
    let _ = Pairs::<Numeric, 2>::new(&[(0, 1.0), (1, 2.0), (2, 3.0)]);
    // Then: it should panic with capacity exceeded message
}
