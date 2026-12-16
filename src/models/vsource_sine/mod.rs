/// The `VSourceSin` Module. This module encapsulates everything regarding a sinusoidal voltage source bundle.
pub(crate) mod serde;
pub(crate) mod spice;

use super::*;
use crate::spot::NUMERIC_PI;
use num::{Complex, One, Zero};
use std::sync::Arc;

/// A structure representing a sinusoidal voltage source.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct VSourceSinBundle {
    name: Arc<str>,
    branch: Variable,
    node0: Option<Variable>,
    node1: Option<Variable>,
    dc_offset: Numeric,
    amplitude: Numeric,
    frequency: Numeric,
    phase: Numeric,
    ac_value: Option<Numeric>,
}

/// Builder for VSourceSinBundle
pub struct VSourceSinBuilder {
    name: Arc<str>,
    branch: Variable,
    node0: Option<Variable>,
    node1: Option<Variable>,
    dc_offset: Numeric,
    amplitude: Numeric,
    frequency: Numeric,
    phase: Numeric,
    ac_value: Option<Numeric>,
}

impl VSourceSinBundle {
    /// Creates a new VSourceSinBuilder with required parameters
    // Cannot be const: takes Arc<str> and Variable parameters (not const-constructible)
    pub const fn builder(name: Arc<str>, branch: Variable) -> VSourceSinBuilder {
        VSourceSinBuilder {
            name,
            branch,
            node0: None,
            node1: None,
            dc_offset: 0.0,
            amplitude: 0.0,
            frequency: 0.0,
            phase: 0.0,
            ac_value: None,
        }
    }

    /// Returns the name of the sinusoidal voltage source.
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

    /// Returns the AC triples representing matrix A.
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
            // SPICE: V(n+,n-) = V(node1,0) = V(node1) = value
            return Triples::new(&[
                (branch_idx, node1_idx, one_complex),
                (node1_idx, branch_idx, one_complex),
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

    /// Returns the pairs representing vector b.
    pub fn pairs(&self, time: Option<&Numeric>) -> Pairs<Numeric, 2> {
        let value = time.map_or(self.dc_offset, |t| {
            // For transient analysis: AC component only (sinusoidal part)
            let angular_freq = Numeric::from(2.0) * NUMERIC_PI * self.frequency;
            let phase_angle = angular_freq.mul_add(*t, self.phase);
            self.amplitude * phase_angle.sin()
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

    /// Sets the voltage of the sinusoidal voltage source.
    pub const fn set_voltage(&mut self, voltage: Numeric) {
        self.dc_offset = voltage;
    }
}

impl VSourceSinBuilder {
    // Cannot be const: Option<Variable> cannot be dropped in const contexts (Variable contains Arc)
    pub fn nodes(mut self, node0: Option<Variable>, node1: Option<Variable>) -> Self {
        self.node0 = node0;
        self.node1 = node1;
        self
    }

    pub const fn dc_offset(mut self, val: Numeric) -> Self {
        self.dc_offset = val;
        self
    }

    pub const fn amplitude(mut self, val: Numeric) -> Self {
        self.amplitude = val;
        self
    }

    pub const fn frequency(mut self, val: Numeric) -> Self {
        self.frequency = val;
        self
    }

    pub const fn phase(mut self, val: Numeric) -> Self {
        self.phase = val;
        self
    }

    pub const fn ac_value(mut self, val: Option<Numeric>) -> Self {
        self.ac_value = val;
        self
    }

    pub fn build(self) -> VSourceSinBundle {
        VSourceSinBundle {
            name: self.name,
            branch: self.branch,
            node0: self.node0,
            node1: self.node1,
            dc_offset: self.dc_offset,
            amplitude: self.amplitude,
            frequency: self.frequency,
            phase: self.phase,
            ac_value: self.ac_value,
        }
    }
}

#[cfg(test)]
mod tests;
