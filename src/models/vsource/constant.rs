//! Constant MNA contributions of a voltage source.
//!
//! A voltage source is [`ModelKind::Linear`](crate::models::ModelKind): its
//! stamps never depend on the solution, the frequency or the timestep.

use super::VSourceBundle;
use crate::models::*;
use crate::spot::*;
use num::{Complex, One, Zero};

impl VSourceBundle {
    /// Returns a reference to the triples representing matrix A.
    pub fn triples(&self) -> Triples<Numeric, 4> {
        let branch_idx = self.branch_idx();
        let node0_idx = self.node0_idx();
        let node1_idx = self.node1_idx();

        // Handle different connection cases using early returns
        if let (None, Some(node1_idx)) = (node0_idx, node1_idx) {
            // SPICE: V(n+,n-) = V(0,node1) = -V(node1) = value
            return Triples::new(&[
                (branch_idx, node1_idx, -Numeric::one()),
                (node1_idx, branch_idx, -Numeric::one()),
            ]);
        }
        if let (Some(node0_idx), None) = (node0_idx, node1_idx) {
            // SPICE: V(n+,n-) = V(node0,0) = V(node0) = value
            return Triples::new(&[
                (branch_idx, node0_idx, Numeric::one()),
                (node0_idx, branch_idx, Numeric::one()),
            ]);
        }
        if let (Some(node0_idx), Some(node1_idx)) = (node0_idx, node1_idx) {
            // Voltage source connected between two nodes
            return Triples::new(&[
                (branch_idx, node0_idx, Numeric::one()),
                (node0_idx, branch_idx, Numeric::one()),
                (branch_idx, node1_idx, -Numeric::one()),
                (node1_idx, branch_idx, -Numeric::one()),
            ]);
        }
        // This should not happen as voltage sources must have at least one connection
        Triples::new(&[])
    }

    /// Returns the triples indices.
    ///
    /// Must mirror the positions stamped by [`Self::triples`]: the MNA
    /// voltage-source stamps are off-diagonal `(branch, node)` and
    /// `(node, branch)` pairs, not diagonal entries.
    pub fn stamp_indices(&self) -> Option<StampIndices<4>> {
        let branch_idx = self.branch_idx();
        match (self.node0_idx(), self.node1_idx()) {
            (None, None) => None,
            (None, Some(idx_1)) => Some(StampIndices::new(&[
                (branch_idx, idx_1),
                (idx_1, branch_idx),
            ])),
            (Some(idx_0), None) => Some(StampIndices::new(&[
                (branch_idx, idx_0),
                (idx_0, branch_idx),
            ])),
            (Some(idx_0), Some(idx_1)) => Some(StampIndices::new(&[
                (branch_idx, idx_0),
                (idx_0, branch_idx),
                (branch_idx, idx_1),
                (idx_1, branch_idx),
            ])),
        }
    }

    /// Returns a reference to the triples representing matrix A.
    pub fn ac_triples(&self) -> Triples<ComplexNumeric, 4> {
        let branch_idx = self.branch_idx();
        let node0_idx = self.node0_idx();
        let node1_idx = self.node1_idx();
        let one_complex = Complex {
            re: Numeric::one(),
            im: Numeric::zero(),
        };
        let minus_one_complex = Complex {
            re: -Numeric::one(),
            im: Numeric::zero(),
        };

        // Handle different connection cases using early returns
        if let (None, Some(node1_idx)) = (node0_idx, node1_idx) {
            // SPICE: V(n+,n-) = V(0,node1) = -V(node1) = value
            return Triples::new(&[
                (branch_idx, node1_idx, minus_one_complex),
                (node1_idx, branch_idx, minus_one_complex),
            ]);
        }
        if let (Some(node0_idx), None) = (node0_idx, node1_idx) {
            // SPICE: V(n+,n-) = V(node0,0) = V(node0) = value
            return Triples::new(&[
                (branch_idx, node0_idx, one_complex),
                (node0_idx, branch_idx, one_complex),
            ]);
        }
        if let (Some(node0_idx), Some(node1_idx)) = (node0_idx, node1_idx) {
            // Voltage source connected between two nodes
            return Triples::new(&[
                (branch_idx, node0_idx, one_complex),
                (node0_idx, branch_idx, one_complex),
                (branch_idx, node1_idx, minus_one_complex),
                (node1_idx, branch_idx, minus_one_complex),
            ]);
        }
        // This should not happen as voltage sources must have at least one connection
        Triples::new(&[])
    }

    /// Returns a reference to the pair representing vector b.
    pub fn pairs(&self) -> Pairs<Numeric, 2> {
        Pairs::new(&[(self.branch_idx(), self.value)])
    }

    /// Returns a reference to the pair representing vector b.
    pub fn ac_pairs(&self) -> Pairs<ComplexNumeric, 2> {
        self.ac_value.map_or_else(
            || Pairs::new(&[]),
            |ac_val| Pairs::new(&[(self.branch_idx(), Complex::new(ac_val, Numeric::zero()))]),
        )
    }
}
