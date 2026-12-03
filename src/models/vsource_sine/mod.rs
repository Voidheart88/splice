/// The `VSourceSin` Module. This module encapsulates everything regarding a sinusoidal voltage source bundle.
pub(crate) mod serde;
pub(crate) mod spice;

use super::*;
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
    pub fn builder(name: Arc<str>, branch: Variable) -> VSourceSinBuilder {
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
    /// Creates a new `VSourceSinBundle` object.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the sinusoidal voltage source.
    /// * `branch` - The branch variable.
    /// * `node0` - The first node.
    /// * `node1` - The second node.
    /// * `dc_offset` - The DC offset of the sinusoidal voltage source.
    /// * `amplitude` - The amplitude of the sinusoidal voltage source.
    /// * `frequency` - The frequency of the sinusoidal voltage source.
    /// * `phase` - The phase of the sinusoidal voltage source.
    /// * `ac_value` - The AC value of the sinusoidal voltage source.
    ///
    /// # Returns
    ///
    /// A new `VSourceSinBundle` object.
    #[deprecated(since = "0.5.2", note = "Use the builder pattern instead")]
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        name: Arc<str>,
        branch: Variable,
        node0: Option<Variable>,
        node1: Option<Variable>,
        dc_offset: Numeric,
        amplitude: Numeric,
        frequency: Numeric,
        phase: Numeric,
        ac_value: Option<Numeric>,
    ) -> Self {
        Self {
            name,
            branch,
            node0,
            node1,
            dc_offset,
            amplitude,
            frequency,
            phase,
            ac_value,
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
            // Voltage source connected to ground through node1
            return Triples::new(&[
                (branch_idx, node1_idx, Numeric::one()),
                (node1_idx, branch_idx, Numeric::one()),
            ]);
        }
        if let (Some(node0_idx), None) = (node0_idx, node1_idx) {
            // Voltage source connected to ground through node0
            return Triples::new(&[
                (branch_idx, node0_idx, -Numeric::one()),
                (node0_idx, branch_idx, -Numeric::one()),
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
    pub fn triple_idx(&self) -> Option<TripleIdx<4>> {
        match (self.node0_idx(), self.node1_idx()) {
            (None, None) => None,
            (None, Some(idx_1)) => Some(TripleIdx::new(&[(idx_1, idx_1)])),
            (Some(idx_0), None) => Some(TripleIdx::new(&[(idx_0, idx_0)])),
            (Some(idx_0), Some(idx_1)) => Some(TripleIdx::new(&[
                (idx_0, idx_0),
                (idx_1, idx_1),
                (idx_0, idx_1),
                (idx_1, idx_0),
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
            // Voltage source connected to ground through node1
            return Triples::new(&[
                (branch_idx, node1_idx, one_complex),
                (node1_idx, branch_idx, one_complex),
            ]);
        }
        if let (Some(node0_idx), None) = (node0_idx, node1_idx) {
            // Voltage source connected to ground through node0
            return Triples::new(&[
                (branch_idx, node0_idx, minus_one_complex),
                (node0_idx, branch_idx, minus_one_complex),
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
            self.amplitude
                * (2.0 * std::f64::consts::PI * self.frequency)
                    .mul_add(*t, self.phase)
                    .sin()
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
    pub fn nodes(mut self, node0: Option<Variable>, node1: Option<Variable>) -> Self {
        self.node0 = node0;
        self.node1 = node1;
        self
    }

    pub fn dc_offset(mut self, val: Numeric) -> Self {
        self.dc_offset = val;
        self
    }

    pub fn amplitude(mut self, val: Numeric) -> Self {
        self.amplitude = val;
        self
    }

    pub fn frequency(mut self, val: Numeric) -> Self {
        self.frequency = val;
        self
    }

    pub fn phase(mut self, val: Numeric) -> Self {
        self.phase = val;
        self
    }

    pub fn ac_value(mut self, val: Option<Numeric>) -> Self {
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
