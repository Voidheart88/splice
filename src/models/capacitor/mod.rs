/// The Capacitor Module. As every module this module encapsulates everything regarding this bundle
/// This includes parsing from various formats as well as the conductance-behaviour.
pub mod serde;
pub(crate) mod spice;

use std::sync::Arc;

use num::traits::FloatConst;
use num::{Complex, One, Zero};

use super::*;
use crate::sim::integration::{COMPANION_MAX_ORDER, CompanionCoeffs};
use crate::spot::*;

/// A structure representing a bundle of capacitors.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct CapacitorBundle {
    pub name: Arc<str>,
    pub node0: Option<Variable>,
    pub node1: Option<Variable>,
    pub value: Numeric,
    /// Previous voltage across the capacitor for transient simulation
    /// This stores the voltage from the last time step for proper integration
    pub previous_voltage: Numeric,
    /// Previous current through the capacitor (trapezoidal integration)
    pub previous_current: Numeric,
    /// History of voltages for multi-step integration methods (BDF)
    /// `history[0]` = most recent, `history[1]` = previous, etc.
    pub voltage_history: Vec<Numeric>,
}

impl CapacitorBundle {
    /// Creates a new `CapacitorBundle` object.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the capacitor bundle.
    /// * `node0` - The name of the first node.
    /// * `node1` - The name of the second node.
    /// * `node0_idx` - The index of the first node.
    /// * `node1_idx` - The index of the second node.
    /// * `value` - The value of the capacitor.
    ///
    /// # Returns
    ///
    /// A new `CapacitorBundle` object.
    pub fn new(
        name: Arc<str>,
        node0: Option<Variable>,
        node1: Option<Variable>,
        value: Numeric,
    ) -> Self {
        Self {
            name,
            node0,
            node1,
            value,
            previous_voltage: Numeric::zero(), // Initialize to 0V
            previous_current: Numeric::zero(), // Initialize to 0A
            voltage_history: Vec::new(),
        }
    }

    /// Returns the name of the capacitor bundle.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Reassign the node variable indices.
    pub(crate) fn resolve_variables(&mut self, resolve: &mut impl FnMut(&Variable) -> Variable) {
        self.node0 = self.node0.as_ref().map(&mut *resolve);
        self.node1 = self.node1.as_ref().map(resolve);
    }

    /// Returns the index of node0 if it exists.
    pub fn node0_idx(&self) -> Option<usize> {
        self.node0.as_ref().map(|v| v.idx())
    }

    /// Returns the index of node1 if it exists.
    pub fn node1_idx(&self) -> Option<usize> {
        self.node1.as_ref().map(|v| v.idx())
    }

    /// Returns the previous voltage across the capacitor
    pub const fn previous_voltage(&self) -> Numeric {
        self.previous_voltage
    }

    /// Returns the previous current through the capacitor
    pub const fn previous_current(&self) -> Numeric {
        self.previous_current
    }

    /// Returns the voltage history for multi-step methods (BDF)
    /// history[0] = most recent, history[1] = previous, etc.
    pub fn voltage_history(&self) -> &[Numeric] {
        &self.voltage_history
    }

    /// Records the solved state for the next timestep.
    ///
    /// Pushes the voltage into the BDF history (bounded by
    /// [`COMPANION_MAX_ORDER`]) and stores the current for trapezoidal
    /// integration.
    pub fn update_state(&mut self, voltage: Numeric, current: Numeric) {
        self.previous_voltage = voltage;
        self.previous_current = current;

        // For BDF multi-step methods, store the voltage in history
        self.voltage_history.insert(0, voltage);
        self.voltage_history.truncate(COMPANION_MAX_ORDER);
    }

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

#[cfg(test)]
mod tests;
