//! Terminal matching utilities for semiconductor devices
//!
//! This module provides helper functions for matching terminal configurations
//! in diodes, BJTs, and MOSFETs. It eliminates code duplication across device
//! models by providing common patterns for terminal connectivity.
//!
//! # Usage
//!
//! ```rust
//! use crate::models::terminal_utils::{match_two_terminal, match_three_terminal};
//!
//! // For 2-terminal devices (diode)
//! match_two_terminal(a_idx, c_idx, |a, c| {
//!     // Both terminals connected
//! });
//!
//! // For 3-terminal devices (BJT, MOSFET)
//! match_three_terminal(b_idx, c_idx, e_idx, |b, c, e| {
//!     // All three terminals connected
//! });
//! ```

use num::Zero;

/// Configuration for a two-terminal device (diode)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TwoTerminalConfig {
    /// Both terminals connected
    Both(usize, usize),
    /// Only first terminal connected (anode)
    First(usize),
    /// Only second terminal connected (cathode)
    Second(usize),
    /// No terminals connected
    None,
}

/// Configuration for a three-terminal device (BJT, MOSFET)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreeTerminalConfig {
    /// All three terminals connected
    All(usize, usize, usize),
    /// First and second connected, third grounded
    FirstSecond(usize, usize),
    /// First and third connected, second grounded
    FirstThird(usize, usize),
    /// Second and third connected, first grounded
    SecondThird(usize, usize),
    /// Only first terminal connected
    First(usize),
    /// Only second terminal connected
    Second(usize),
    /// Only third terminal connected
    Third(usize),
    /// No terminals connected
    None,
}

/// Match terminal configuration for a two-terminal device
///
/// # Arguments
/// * `term1` - Index of first terminal (e.g., anode)
/// * `term2` - Index of second terminal (e.g., cathode)
/// * `both_fn` - Called when both terminals are connected
/// * `first_fn` - Called when only first terminal is connected
/// * `second_fn` - Called when only second terminal is connected
/// * `none_fn` - Called when no terminals are connected
///
/// # Returns
/// Result from the matched closure
pub fn match_two_terminal<T, F1, F2, F3, F4>(
    term1: Option<usize>,
    term2: Option<usize>,
    both_fn: F1,
    first_fn: F2,
    second_fn: F3,
    none_fn: F4,
) -> T
where
    F1: FnOnce(usize, usize) -> T,
    F2: FnOnce(usize) -> T,
    F3: FnOnce(usize) -> T,
    F4: FnOnce() -> T,
{
    match (term1, term2) {
        (Some(t1), Some(t2)) => both_fn(t1, t2),
        (Some(t1), None) => first_fn(t1),
        (None, Some(t2)) => second_fn(t2),
        (None, None) => none_fn(),
    }
}

/// Match terminal configuration for a three-terminal device
///
/// # Arguments
/// * `term1` - Index of first terminal (e.g., base/gate)
/// * `term2` - Index of second terminal (e.g., collector/drain)
/// * `term3` - Index of third terminal (e.g., emitter/source)
/// * `all_fn` - Called when all three terminals are connected
/// * `first_second_fn` - Called when first and second are connected
/// * `first_third_fn` - Called when first and third are connected
/// * `second_third_fn` - Called when second and third are connected
/// * `first_only_fn` - Called when only first terminal is connected
/// * `second_only_fn` - Called when only second terminal is connected
/// * `third_only_fn` - Called when only third terminal is connected
/// * `none_fn` - Called when no terminals are connected
///
/// # Returns
/// Result from the matched closure
#[allow(clippy::too_many_arguments)]
pub fn match_three_terminal<T, F1, F2, F3, F4, F5, F6, F7, F8>(
    term1: Option<usize>,
    term2: Option<usize>,
    term3: Option<usize>,
    all_fn: F1,
    first_second_fn: F2,
    first_third_fn: F3,
    second_third_fn: F4,
    first_only_fn: F5,
    second_only_fn: F6,
    third_only_fn: F7,
    none_fn: F8,
) -> T
where
    F1: FnOnce(usize, usize, usize) -> T,
    F2: FnOnce(usize, usize) -> T,
    F3: FnOnce(usize, usize) -> T,
    F4: FnOnce(usize, usize) -> T,
    F5: FnOnce(usize) -> T,
    F6: FnOnce(usize) -> T,
    F7: FnOnce(usize) -> T,
    F8: FnOnce() -> T,
{
    match (term1, term2, term3) {
        (Some(t1), Some(t2), Some(t3)) => all_fn(t1, t2, t3),
        (Some(t1), Some(t2), None) => first_second_fn(t1, t2),
        (Some(t1), None, Some(t3)) => first_third_fn(t1, t3),
        (None, Some(t2), Some(t3)) => second_third_fn(t2, t3),
        (Some(t1), None, None) => first_only_fn(t1),
        (None, Some(t2), None) => second_only_fn(t2),
        (None, None, Some(t3)) => third_only_fn(t3),
        (None, None, None) => none_fn(),
    }
}

/// Helper to create a symmetric conductance pair for two terminals
///
/// Creates the pattern: [(t1, t1, g), (t2, t2, g), (t1, t2, -g), (t2, t1, -g)]
///
/// # Arguments
/// * `t1` - First terminal index
/// * `t2` - Second terminal index
/// * `g` - Conductance value
///
/// # Returns
/// Array of 4 triples representing the conductance matrix
pub fn symmetric_conductance_pairs<N: Copy + Zero + std::ops::Neg<Output = N>>(
    t1: usize,
    t2: usize,
    g: N,
) -> [(usize, usize, N); 4] {
    [
        (t1, t1, g),
        (t2, t2, g),
        (t1, t2, -g),
        (t2, t1, -g),
    ]
}

/// Helper to create a single-terminal conductance
///
/// Creates the pattern: [(t, t, g)]
///
/// # Arguments
/// * `t` - Terminal index
/// * `g` - Conductance value
///
/// # Returns
/// Array of 1 triple
pub fn single_conductance<N: Copy>(t: usize, g: N) -> [(usize, usize, N); 1] {
    [(t, t, g)]
}

/// Helper to create a default conductance for unconnected terminals
///
/// Returns zero conductance to maintain matrix structure
///
/// # Arguments
/// * `t` - Terminal index
///
/// # Returns
/// Array of 1 triple with zero conductance
pub fn default_conductance<N: Copy + Zero>(t: usize) -> [(usize, usize, N); 1] {
    single_conductance(t, N::zero())
}

/// Combine multiple triple arrays into a Vec
///
/// # Arguments
/// * `arrays` - Slice of triple arrays
///
/// # Returns
/// Vec containing all triples
pub fn combine_triples<N: Copy>(arrays: &[&[(usize, usize, N)]]) -> Vec<(usize, usize, N)> {
    arrays.iter().flat_map(|arr| arr.iter().copied()).collect()
}
