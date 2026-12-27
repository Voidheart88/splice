//! Terminal matching utilities for semiconductor devices
//!
//! This module provides helper functions for matching terminal configurations
//! in diodes, BJTs, and MOSFETs. It eliminates code duplication across device
//! models by providing common patterns for terminal connectivity.
//!
//! # Usage
//!
//! ```ignore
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

use crate::models::pairs::Pairs;
use crate::models::triples::Triples;
use crate::spot::Numeric;
use num::{One, Zero};

/// The node injection of a current source: `value` leaves node0 and enters
/// node1 (a source with one node grounded stamps the matching entry).
/// Shared by every current-source family (plain and waveform).
pub fn isource_pairs(nodes: [Option<usize>; 2], value: Numeric) -> Pairs<Numeric, 2> {
    match nodes {
        [None, None] => Pairs::new(&[]),
        [Some(node0_idx), None] => Pairs::new(&[(node0_idx, -value)]),
        [None, Some(node1_idx)] => Pairs::new(&[(node1_idx, value)]),
        [Some(node0_idx), Some(node1_idx)] => {
            Pairs::new(&[(node0_idx, -value), (node1_idx, value)])
        }
    }
}

/// The MNA branch-row stamp of a voltage source: the branch equation
/// `V(node0, node1) = value` with the branch current entering node0 and
/// leaving node1. Shared by every voltage-source family (plain and
/// waveform); a source with one node grounded stamps the matching pair.
pub fn vsource_branch_triples(
    branch: usize,
    node0: Option<usize>,
    node1: Option<usize>,
) -> Triples<Numeric, 4> {
    match (node0, node1) {
        (Some(node0_idx), Some(node1_idx)) => Triples::new(&[
            (branch, node0_idx, Numeric::one()),
            (node0_idx, branch, Numeric::one()),
            (branch, node1_idx, -Numeric::one()),
            (node1_idx, branch, -Numeric::one()),
        ]),
        (Some(node0_idx), None) => Triples::new(&[
            (branch, node0_idx, Numeric::one()),
            (node0_idx, branch, Numeric::one()),
        ]),
        (None, Some(node1_idx)) => Triples::new(&[
            (branch, node1_idx, Numeric::one()),
            (node1_idx, branch, Numeric::one()),
        ]),
        (None, None) => Triples::new(&[]),
    }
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
