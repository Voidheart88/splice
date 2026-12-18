//! Constant MNA contributions of a resistor.
//!
//! A resistor is a purely [`ModelKind::Linear`](crate::models::ModelKind)
//! device: its stamps never depend on the solution, the frequency or the
//! timestep.

use super::ResistorBundle;
use crate::models::terminal_utils::symmetric_conductance_pairs;
use crate::models::{StampIndices, Triples};
use crate::spot::{ComplexNumeric, Numeric};
use num::{Complex, One, Zero};

impl ResistorBundle {
    /// Returns triples representing this elements contribution to the a matrix
    pub fn triples(&self) -> Triples<Numeric, 4> {
        let conductance = Numeric::one() / self.value;
        let node0_idx = self.node0_idx();
        let node1_idx = self.node1_idx();

        // Handle different connection cases using early returns
        if let (None, Some(node1_idx)) = (node0_idx, node1_idx) {
            // Resistor connected to ground through node1
            return Triples::new(&[(node1_idx, node1_idx, conductance)]);
        }
        if let (Some(node0_idx), None) = (node0_idx, node1_idx) {
            // Resistor connected to ground through node0
            return Triples::new(&[(node0_idx, node0_idx, conductance)]);
        }
        if let (Some(node0_idx), Some(node1_idx)) = (node0_idx, node1_idx) {
            // Resistor connected between two nodes
            return Triples::new(&[
                (node0_idx, node0_idx, conductance),
                (node1_idx, node1_idx, conductance),
                (node0_idx, node1_idx, -conductance),
                (node1_idx, node0_idx, -conductance),
            ]);
        }
        // This should not happen as resistors must have at least one connection
        Triples::new(&[])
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

    /// Returns triples representing this elements contribution to the a matrix
    pub fn ac_triples(&self) -> Triples<ComplexNumeric, 4> {
        let conductance = Complex {
            re: Numeric::one() / self.value,
            im: Numeric::zero(),
        };

        // Handle different connection cases using pattern matching
        match (self.node0_idx(), self.node1_idx()) {
            (None, Some(node1_idx)) => {
                // Resistor connected to ground through node1
                Triples::new(&[(node1_idx, node1_idx, conductance)])
            }
            (Some(node0_idx), None) => {
                // Resistor connected to ground through node0
                Triples::new(&[(node0_idx, node0_idx, conductance)])
            }
            (Some(node0_idx), Some(node1_idx)) => {
                // Resistor connected between two nodes
                let pattern = symmetric_conductance_pairs(node0_idx, node1_idx, conductance);
                Triples::new(&pattern)
            }
            (None, None) => {
                // This should not happen as resistors must have at least one connection
                Triples::new(&[])
            }
        }
    }
}
