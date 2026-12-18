//! Reactive MNA contributions of a capacitor.
//!
//! A capacitor is [`ModelKind::LinearReactive`](crate::models::ModelKind):
//! its stamps depend on the timestep (companion model) or the frequency
//! (admittance), never on the solution.

use super::CapacitorBundle;
use crate::models::{Pairs, StampIndices, Triples};
use crate::sim::integration::CompanionCoeffs;
use crate::spot::{ComplexNumeric, Numeric};
use num::traits::FloatConst;
use num::{Complex, One, Zero};

impl CapacitorBundle {
    /// Returns the triples representing matrix A for the given companion coefficients.
    ///
    /// The capacitor becomes a conductance `g = a0·C/Δt` between its nodes
    /// (or to ground if one node is missing).
    pub fn triples(&self, coeffs: &CompanionCoeffs) -> Triples<Numeric, 4> {
        let equivalent_conductance = coeffs.capacitor_conductance(self.value);

        match (self.node0_idx(), self.node1_idx()) {
            (Some(node0_idx), Some(node1_idx)) => Triples::new(&[
                (node0_idx, node0_idx, equivalent_conductance),
                (node1_idx, node1_idx, equivalent_conductance),
                (node0_idx, node1_idx, -equivalent_conductance),
                (node1_idx, node0_idx, -equivalent_conductance),
            ]),
            (Some(node0_idx), None) => {
                Triples::new(&[(node0_idx, node0_idx, equivalent_conductance)])
            }
            (None, Some(node1_idx)) => {
                Triples::new(&[(node1_idx, node1_idx, equivalent_conductance)])
            }
            (None, None) => Triples::new(&[]),
        }
    }

    /// Returns a reference to the triples representing matrix A.
    pub fn ac_triples(&self, freq: Numeric) -> Triples<ComplexNumeric, 4> {
        let node0_idx = self.node0_idx();
        let node1_idx = self.node1_idx();

        // Calculate the complex admittance: j * ω * C = j * 2πf * C
        let complex_admittance = Complex {
            re: Numeric::zero(),
            im: (Numeric::one() + Numeric::one()) * Numeric::PI() * freq * self.value,
        };

        // Handle different connection cases
        match (node0_idx, node1_idx) {
            (None, Some(node1_idx)) => Triples::new(&[(node1_idx, node1_idx, complex_admittance)]),
            (Some(node0_idx), None) => Triples::new(&[(node0_idx, node0_idx, complex_admittance)]),
            (Some(node0_idx), Some(node1_idx)) => Triples::new(&[
                (node0_idx, node0_idx, complex_admittance),
                (node1_idx, node1_idx, complex_admittance),
                (node0_idx, node1_idx, -complex_admittance),
                (node1_idx, node0_idx, -complex_admittance),
            ]),
            (None, None) => Triples::new(&[]),
        }
    }

    /// Returns the (row, col) positions the capacitor stamps.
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
    /// nodes (single-node capacitors to ground use one entry).
    pub fn pairs(&self, coeffs: &CompanionCoeffs) -> Pairs<Numeric, 2> {
        let i_hist = coeffs.capacitor_history_current(
            self.value,
            &self.voltage_history,
            self.previous_current,
        );

        match (self.node0_idx(), self.node1_idx()) {
            (Some(idx0), Some(idx1)) => Pairs::new(&[(idx0, -i_hist), (idx1, i_hist)]),
            (Some(idx0), None) => Pairs::new(&[(idx0, i_hist)]),
            (None, Some(idx1)) => Pairs::new(&[(idx1, -i_hist)]),
            (None, None) => Pairs::new(&[]),
        }
    }
}
