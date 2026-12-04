use num::One;

use crate::models::Triples;
use crate::spot::*;

/// Test Triples initialization with one element
///
/// **Given** a single (row, col, value) triplet
/// **When** Triples::new() is called
/// **Then** the Triples should contain exactly that element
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
