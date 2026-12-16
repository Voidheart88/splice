/// The `VSourceStep` Module. This module encapsulates everything regarding a step voltage source bundle.
pub(crate) mod serde;
pub(crate) mod spice;

use super::*;
use num::{Complex, One, Zero};
use std::sync::Arc;

/// A structure representing a step voltage source.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct VSourceStepBundle {
    name: Arc<str>,
    branch: Variable,
    node0: Option<Variable>,
    node1: Option<Variable>,
    initial_value: Numeric,
    final_value: Numeric,
    step_time: Numeric,
    ac_value: Option<Numeric>,
}

/// Builder for VSourceStepBundle
pub struct VSourceStepBuilder {
    name: Arc<str>,
    branch: Variable,
    node0: Option<Variable>,
    node1: Option<Variable>,
    initial_value: Numeric,
    final_value: Numeric,
    step_time: Numeric,
    ac_value: Option<Numeric>,
}

impl VSourceStepBundle {
    /// Creates a new VSourceStepBuilder with required parameters
    // Cannot be const: takes Arc<str> and Variable parameters (not const-constructible)
    pub const fn builder(name: Arc<str>, branch: Variable) -> VSourceStepBuilder {
        VSourceStepBuilder {
            name,
            branch,
            node0: None,
            node1: None,
            initial_value: 0.0,
            final_value: 0.0,
            step_time: 0.0,
            ac_value: None,
        }
    }

    /// Returns the name of the step voltage source.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Returns the index of the branch.
    pub const fn branch_idx(&self) -> usize {
        self.branch.idx()
    }

    /// Returns the index of node0 if it exists.
    pub fn node0_idx(&self) -> Option<usize> {
        self.node0.as_ref().map(|v| v.idx())
    }

    /// Returns the index of node1 if it exists.
    pub fn node1_idx(&self) -> Option<usize> {
        self.node1.as_ref().map(|v| v.idx())
    }

    /// Returns the triples representing matrix A.
    pub fn triples(&self) -> Triples<Numeric, 4> {
        let branch_idx = self.branch_idx();
        let node0_idx = self.node0_idx();
        let node1_idx = self.node1_idx();

        // Handle different connection cases using early returns
        if let (None, Some(node1_idx)) = (node0_idx, node1_idx) {
            // SPICE: V(n+,n-) = V(node1,0) = V(node1) = value
            return Triples::new(&[
                (branch_idx, node1_idx, Numeric::one()),
                (node1_idx, branch_idx, Numeric::one()),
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

    /// Returns the pairs representing vector b.
    pub fn pairs(&self, time: Option<&Numeric>) -> Pairs<Numeric, 2> {
        let value = time.map_or(self.initial_value, |t| {
            // For transient analysis: step function
            if *t >= self.step_time {
                self.final_value
            } else {
                self.initial_value
            }
        });
        Pairs::new(&[(self.branch_idx(), value)])
    }

    /// Returns the AC pairs representing vector b.
    pub fn ac_pairs(&self) -> Pairs<ComplexNumeric, 2> {
        let Some(ac_val) = self.ac_value else {
            return Pairs::new(&[]);
        };
        Pairs::new(&[(
            self.branch_idx(),
            Complex {
                re: ac_val,
                im: Numeric::zero(),
            },
        )])
    }

    /// Sets the voltage of the step voltage source.
    pub const fn set_voltage(&mut self, voltage: Numeric) {
        self.initial_value = voltage;
        self.final_value = voltage;
    }
}

impl VSourceStepBuilder {
    // Cannot be const: Option<Variable> cannot be dropped in const contexts (Variable contains Arc)
    pub fn nodes(mut self, node0: Option<Variable>, node1: Option<Variable>) -> Self {
        self.node0 = node0;
        self.node1 = node1;
        self
    }

    pub const fn initial_value(mut self, val: Numeric) -> Self {
        self.initial_value = val;
        self
    }

    pub const fn final_value(mut self, val: Numeric) -> Self {
        self.final_value = val;
        self
    }

    pub const fn step_time(mut self, val: Numeric) -> Self {
        self.step_time = val;
        self
    }

    pub const fn ac_value(mut self, val: Option<Numeric>) -> Self {
        self.ac_value = val;
        self
    }

    pub fn build(self) -> VSourceStepBundle {
        VSourceStepBundle {
            name: self.name,
            branch: self.branch,
            node0: self.node0,
            node1: self.node1,
            initial_value: self.initial_value,
            final_value: self.final_value,
            step_time: self.step_time,
            ac_value: self.ac_value,
        }
    }
}

#[cfg(test)]
mod tests;
