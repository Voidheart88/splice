//! Terminal matching utilities for semiconductor devices
//!
//! This module provides helper functions for matching terminal configurations
//! in diodes, BJTs, and MOSFETs. It eliminates code duplication across device
//! models by providing common patterns for terminal connectivity.
//!
//! # Usage
//!
//! ```no_run
//! use splice::models::terminal_utils::{match_two_terminal, match_three_terminal};
//!
//! // For 2-terminal devices (diode)
//! // match_two_terminal(Some(0), Some(1), |a, c| {
//! //     // Both terminals connected
//! // }, |a| {}, |_| {}, || {});
//!
//! // For 3-terminal devices (BJT, MOSFET)
//! // let builder = match_three_terminal(Some(0), Some(1), Some(2));
//! // builder.build();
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

/// Handler types for three-terminal matching
type AllHandler<T> = Box<dyn FnOnce(usize, usize, usize) -> T>;
type TwoHandler<T> = Box<dyn FnOnce(usize, usize) -> T>;
type OneHandler<T> = Box<dyn FnOnce(usize) -> T>;
type NoHandler<T> = Box<dyn FnOnce() -> T>;

/// Builder for matching three-terminal device configurations
pub struct ThreeTerminalBuilder<T> {
    term1: Option<usize>,
    term2: Option<usize>,
    term3: Option<usize>,
    all: Option<AllHandler<T>>,
    first_second: Option<TwoHandler<T>>,
    first_third: Option<TwoHandler<T>>,
    second_third: Option<TwoHandler<T>>,
    first_only: Option<OneHandler<T>>,
    second_only: Option<OneHandler<T>>,
    third_only: Option<OneHandler<T>>,
    none: Option<NoHandler<T>>,
}

impl<T> ThreeTerminalBuilder<T> {
    pub fn new(term1: Option<usize>, term2: Option<usize>, term3: Option<usize>) -> Self {
        Self {
            term1,
            term2,
            term3,
            all: None,
            first_second: None,
            first_third: None,
            second_third: None,
            first_only: None,
            second_only: None,
            third_only: None,
            none: None,
        }
    }

    pub fn all<F>(mut self, f: F) -> Self
    where
        F: FnOnce(usize, usize, usize) -> T + 'static,
    {
        self.all = Some(Box::new(f));
        self
    }

    pub fn first_second<F>(mut self, f: F) -> Self
    where
        F: FnOnce(usize, usize) -> T + 'static,
    {
        self.first_second = Some(Box::new(f));
        self
    }

    pub fn first_third<F>(mut self, f: F) -> Self
    where
        F: FnOnce(usize, usize) -> T + 'static,
    {
        self.first_third = Some(Box::new(f));
        self
    }

    pub fn second_third<F>(mut self, f: F) -> Self
    where
        F: FnOnce(usize, usize) -> T + 'static,
    {
        self.second_third = Some(Box::new(f));
        self
    }

    pub fn first_only<F>(mut self, f: F) -> Self
    where
        F: FnOnce(usize) -> T + 'static,
    {
        self.first_only = Some(Box::new(f));
        self
    }

    pub fn second_only<F>(mut self, f: F) -> Self
    where
        F: FnOnce(usize) -> T + 'static,
    {
        self.second_only = Some(Box::new(f));
        self
    }

    pub fn third_only<F>(mut self, f: F) -> Self
    where
        F: FnOnce(usize) -> T + 'static,
    {
        self.third_only = Some(Box::new(f));
        self
    }

    pub fn none<F>(mut self, f: F) -> Self
    where
        F: FnOnce() -> T + 'static,
    {
        self.none = Some(Box::new(f));
        self
    }

    /// Dispatch to the stored closure for the configured terminal
    /// combination.
    ///
    /// # Panics
    ///
    /// Every arm requires its builder setter to have been called. The
    /// setters are the only way to populate the closures, and callers
    /// always configure all eight arms, so a missing closure is a
    /// programmer error, not a runtime condition.
    pub fn build(self) -> T {
        match (self.term1, self.term2, self.term3) {
            (Some(t1), Some(t2), Some(t3)) => self.all.expect("all arm not configured")(t1, t2, t3),
            (Some(t1), Some(t2), None) => {
                self.first_second.expect("first_second arm not configured")(t1, t2)
            }
            (Some(t1), None, Some(t3)) => {
                self.first_third.expect("first_third arm not configured")(t1, t3)
            }
            (None, Some(t2), Some(t3)) => {
                self.second_third.expect("second_third arm not configured")(t2, t3)
            }
            (Some(t1), None, None) => self.first_only.expect("first_only arm not configured")(t1),
            (None, Some(t2), None) => self.second_only.expect("second_only arm not configured")(t2),
            (None, None, Some(t3)) => self.third_only.expect("third_only arm not configured")(t3),
            (None, None, None) => self.none.expect("none arm not configured")(),
        }
    }
}

/// Match terminal configuration for a three-terminal device using builder pattern
///
/// # Arguments
/// * `term1` - Index of first terminal (e.g., base/gate)
/// * `term2` - Index of second terminal (e.g., collector/drain)
/// * `term3` - Index of third terminal (e.g., emitter/source)
///
/// # Returns
/// Builder for setting up handlers
pub fn match_three_terminal<T>(
    term1: Option<usize>,
    term2: Option<usize>,
    term3: Option<usize>,
) -> ThreeTerminalBuilder<T> {
    ThreeTerminalBuilder::new(term1, term2, term3)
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
    [(t1, t1, g), (t2, t2, g), (t1, t2, -g), (t2, t1, -g)]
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
pub const fn single_conductance<N: Copy>(t: usize, g: N) -> [(usize, usize, N); 1] {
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
