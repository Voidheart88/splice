//! Reactive MNA contributions of a capacitor.
//!
//! A capacitor is [`ModelKind::LinearReactive`](crate::models::ModelKind):
//! its stamps depend on the timestep (companion model) or the frequency
//! (admittance), never on the solution.
//!
//! The companion stamps are data-taking: the free functions below work on
//! the terminal indices, the packed value and the per-timestep state
//! (history, previous current), and the device store calls them per
//! capacitor.

use crate::models::{Pairs, Triples};
use crate::sim::integration::CompanionCoeffs;
use crate::spot::{ComplexNumeric, Numeric};
use num::traits::FloatConst;
use num::{Complex, One, Zero};

/// The capacitor companion conductance stamp for the given coefficients.
///
/// The capacitor becomes a conductance `g = a0·C/Δt` between its nodes
/// (or to ground if one node is missing).
pub fn capacitor_triples(
    nodes: [Option<usize>; 2],
    value: Numeric,
    coeffs: &CompanionCoeffs,
) -> Triples<Numeric, 4> {
    let equivalent_conductance = coeffs.capacitor_conductance(value);

    match nodes {
        [Some(node0_idx), Some(node1_idx)] => Triples::new(&[
            (node0_idx, node0_idx, equivalent_conductance),
            (node1_idx, node1_idx, equivalent_conductance),
            (node0_idx, node1_idx, -equivalent_conductance),
            (node1_idx, node0_idx, -equivalent_conductance),
        ]),
        [Some(node0_idx), None] => Triples::new(&[(node0_idx, node0_idx, equivalent_conductance)]),
        [None, Some(node1_idx)] => Triples::new(&[(node1_idx, node1_idx, equivalent_conductance)]),
        [None, None] => Triples::new(&[]),
    }
}

/// The capacitor companion-current stamp: the history current source with
/// opposite signs on the two nodes (single-node capacitors to ground use
/// one entry).
pub fn capacitor_pairs(
    nodes: [Option<usize>; 2],
    value: Numeric,
    voltage_history: &[Numeric],
    previous_current: Numeric,
    coeffs: &CompanionCoeffs,
) -> Pairs<Numeric, 2> {
    let i_hist = coeffs.capacitor_history_current(value, voltage_history, previous_current);

    // MNA: I = G_eq*v - i_hist flows n0->n1, so b[n0] += i_hist, b[n1] -= i_hist.
    match nodes {
        [Some(idx0), Some(idx1)] => Pairs::new(&[(idx0, i_hist), (idx1, -i_hist)]),
        [Some(idx0), None] => Pairs::new(&[(idx0, i_hist)]),
        [None, Some(idx1)] => Pairs::new(&[(idx1, -i_hist)]),
        [None, None] => Pairs::new(&[]),
    }
}

/// The capacitor's AC admittance stamp: `jωC` between the nodes (a
/// grounded single-node capacitor stamps its diagonal).
pub fn capacitor_ac_triples(
    nodes: [Option<usize>; 2],
    value: Numeric,
    freq: Numeric,
) -> Triples<ComplexNumeric, 4> {
    // Calculate the complex admittance: j * ω * C = j * 2πf * C
    let complex_admittance = Complex {
        re: Numeric::zero(),
        im: (Numeric::one() + Numeric::one()) * Numeric::PI() * freq * value,
    };

    // Handle different connection cases
    match nodes {
        [None, Some(node1_idx)] => Triples::new(&[(node1_idx, node1_idx, complex_admittance)]),
        [Some(node0_idx), None] => Triples::new(&[(node0_idx, node0_idx, complex_admittance)]),
        [Some(node0_idx), Some(node1_idx)] => Triples::new(&[
            (node0_idx, node0_idx, complex_admittance),
            (node1_idx, node1_idx, complex_admittance),
            (node0_idx, node1_idx, -complex_admittance),
            (node1_idx, node0_idx, -complex_admittance),
        ]),
        [None, None] => Triples::new(&[]),
    }
}
