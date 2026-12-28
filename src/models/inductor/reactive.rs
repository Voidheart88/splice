//! Reactive MNA contributions of an inductor.
//!
//! An inductor is [`ModelKind::LinearReactive`](crate::models::ModelKind):
//! its stamps depend on the timestep (companion model) or the frequency
//! (admittance), never on the solution.
//!
//! The companion stamps are data-taking: the free functions below work on
//! the terminal indices, the packed value, the `coupled` flag and the
//! per-timestep state (history, previous voltage), the device store calls
//! them per inductor; the [`InductorBundle`] methods delegate to them.

use super::InductorBundle;
use crate::models::{Pairs, StampIndices, Triples};
use crate::sim::integration::CompanionCoeffs;
use crate::spot::{ComplexNumeric, Numeric};
use num::traits::FloatConst;
use num::{Complex, One, Zero};

/// The inductor companion conductance stamp for the given coefficients.
///
/// The inductor becomes a conductance `g = Δt/(a0·L)` between its nodes
/// (or to ground if one node is missing). Coupled inductors stamp nothing -
/// their owning [`crate::models::CoupledInductorsBundle`] stamps them.
pub fn inductor_triples(
    nodes: [Option<usize>; 2],
    value: Numeric,
    coupled: bool,
    coeffs: &CompanionCoeffs,
) -> Triples<Numeric, 4> {
    if coupled {
        return Triples::new(&[]);
    }
    let equivalent_conductance = coeffs.inductor_conductance(value);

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

/// The inductor companion-current stamp: the history current source with
/// opposite signs on the two nodes (single-node inductors to ground use one
/// entry). Coupled inductors stamp nothing - their owning
/// [`crate::models::CoupledInductorsBundle`] stamps them.
pub fn inductor_pairs(
    nodes: [Option<usize>; 2],
    value: Numeric,
    coupled: bool,
    current_history: &[Numeric],
    previous_voltage: Numeric,
    coeffs: &CompanionCoeffs,
) -> Pairs<Numeric, 2> {
    if coupled {
        return Pairs::new(&[]);
    }
    let i_hist = coeffs.inductor_history_current(value, current_history, previous_voltage);

    match nodes {
        [Some(node0_idx), Some(node1_idx)] => {
            Pairs::new(&[(node0_idx, -i_hist), (node1_idx, i_hist)])
        }
        [Some(node0_idx), None] => Pairs::new(&[(node0_idx, -i_hist)]),
        [None, Some(node1_idx)] => Pairs::new(&[(node1_idx, i_hist)]),
        [None, None] => Pairs::new(&[]),
    }
}

/// The inductor's AC admittance stamp: `-j/(ωL)` between the nodes (a
/// grounded single-node inductor stamps its diagonal). Coupled inductors
/// stamp nothing - their owning [`crate::models::CoupledInductorsBundle`]
/// stamps them.
pub fn inductor_ac_triples(
    nodes: [Option<usize>; 2],
    value: Numeric,
    coupled: bool,
    freq: Numeric,
) -> Triples<ComplexNumeric, 4> {
    if coupled {
        return Triples::new(&[]);
    }
    let admittance = Complex {
        re: Numeric::zero(),
        im: -Numeric::one() / ((Numeric::one() + Numeric::one()) * Numeric::PI() * freq * value),
    };

    match nodes {
        [Some(a), Some(b)] => Triples::new(&[
            (a, a, admittance),
            (b, b, admittance),
            (a, b, -admittance),
            (b, a, -admittance),
        ]),
        [Some(a), None] => Triples::new(&[(a, a, admittance)]),
        [None, Some(b)] => Triples::new(&[(b, b, admittance)]),
        [None, None] => panic!("Inductor must have at least one node connected"),
    }
}

impl InductorBundle {
    /// Returns the triples representing the inductor's contribution to matrix A.
    ///
    /// The inductor becomes a conductance `g = Δt/(a0·L)` between its nodes
    /// (or to ground if one node is missing).
    pub fn triples(&self, coeffs: &CompanionCoeffs) -> Triples<Numeric, 4> {
        inductor_triples(
            [self.node0_idx(), self.node1_idx()],
            self.value,
            self.coupled,
            coeffs,
        )
    }

    /// Returns the triples indices.
    pub fn stamp_indices(&self) -> Option<StampIndices<4>> {
        match (self.node0_idx(), self.node1_idx()) {
            (None, None) => None,
            (None, Some(idx_1)) => Some(StampIndices::new(&[(idx_1, idx_1)])),
            (Some(idx_0), None) => Some(StampIndices::new(&[(idx_0, idx_0)])),
            (Some(idx_0), Some(idx_1)) => Some(StampIndices::new(&[
                (idx_0, idx_0),
                (idx_1, idx_1),
                (idx_0, idx_1),
                (idx_1, idx_0),
            ])),
        }
    }

    /// Returns the pairs representing the right-hand side (RHS) for the
    /// given companion coefficients.
    ///
    /// The history current source is stamped with opposite signs on the two
    /// nodes (single-node inductors to ground use one entry). Coupled
    /// inductors are stamped by their owning [`crate::models::CoupledInductorsBundle`].
    pub fn pairs(&self, coeffs: &CompanionCoeffs) -> Pairs<Numeric, 2> {
        inductor_pairs(
            [self.node0_idx(), self.node1_idx()],
            self.value,
            self.coupled,
            &self.current_history,
            self.previous_voltage,
            coeffs,
        )
    }

    /// Returns the triples representing the inductor's contribution to matrix A.
    pub fn ac_triples(&self, freq: Numeric) -> Triples<ComplexNumeric, 4> {
        inductor_ac_triples(
            [self.node0_idx(), self.node1_idx()],
            self.value,
            self.coupled,
            freq,
        )
    }
}
