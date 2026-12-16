/// The Inductor Module. As every module this module encapsulates everything regarding an inductor bundle
/// This includes parsing from various formats as well as the conductance-behaviour.
pub(crate) mod serde;
pub(crate) mod spice;

use std::sync::Arc;

use num::traits::FloatConst;
use num::{Complex, One, Zero};

use super::*;
use crate::sim::integration::{COMPANION_MAX_ORDER, CompanionCoeffs};
use crate::spot::*;

/// A structure representing a bundle of inductors.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct InductorBundle {
    pub name: Arc<str>,
    pub node0: Option<Variable>,
    pub node1: Option<Variable>,
    pub value: Numeric,
    /// Previous current through the inductor for transient simulation
    /// This stores the current from the last time step for proper integration
    pub previous_current: Numeric,
    /// Previous voltage across the inductor for trapezoidal integration
    /// This stores the voltage from the last time step for proper integration
    pub previous_voltage: Numeric,
    /// History of currents for multi-step integration methods (BDF)
    /// `history[0]` = most recent, `history[1]` = previous, etc.
    pub current_history: Vec<Numeric>,
    /// When true, this inductor's MNA stamps are owned by a coupled-inductor
    /// element and must not be stamped independently.
    pub coupled: bool,
}

impl InductorBundle {
    /// Creates a new `InductorBundle` object.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the inductor bundle.
    /// * `node0` - The first node of the inductor.
    /// * `node1` - The second node of the inductor.
    /// * `value` - The value of the inductor.
    ///
    /// # Returns
    ///
    /// A new `InductorBundle` object.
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
            previous_current: Numeric::zero(), // Initialize to 0A
            previous_voltage: Numeric::zero(), // Initialize to 0V
            current_history: Vec::new(),
            coupled: false,
        }
    }

    /// Returns the name of the inductor bundle.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Reassign the node variable indices.
    pub(crate) fn resolve_variables(&mut self, resolve: &mut impl FnMut(&Variable) -> Variable) {
        self.node0 = self.node0.as_ref().map(&mut *resolve);
        self.node1 = self.node1.as_ref().map(resolve);
    }

    /// Returns the previous current through the inductor
    pub const fn previous_current(&self) -> Numeric {
        self.previous_current
    }

    /// Returns the previous voltage across the inductor
    pub const fn previous_voltage(&self) -> Numeric {
        self.previous_voltage
    }

    /// Updates the previous voltage for trapezoidal integration
    /// This should be called after each time step with the current voltage
    pub const fn set_previous_voltage(&mut self, v: Numeric) {
        self.previous_voltage = v;
    }

    /// Returns the current history for multi-step methods (BDF)
    /// history[0] = most recent, history[1] = previous, etc.
    pub fn current_history(&self) -> &[Numeric] {
        &self.current_history
    }

    /// Updates the previous current for transient simulation
    /// This should be called after each time step with the current current
    pub fn update_previous_current(&mut self, current: Numeric) {
        self.previous_current = current;

        // For BDF multi-step methods, store the current in history
        self.current_history.insert(0, current);
        self.current_history.truncate(COMPANION_MAX_ORDER);
    }

    /// Returns the triples representing the inductor's contribution to matrix A.
    ///
    /// The inductor becomes a conductance `g = Δt/(a0·L)` between its nodes
    /// (or to ground if one node is missing).
    pub fn triples(&self, coeffs: &CompanionCoeffs) -> Triples<Numeric, 4> {
        if self.coupled {
            return Triples::new(&[]);
        }
        let equivalent_conductance = coeffs.inductor_conductance(self.value);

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

    /// Returns the index of node0 if it exists.
    pub fn node0_idx(&self) -> Option<usize> {
        self.node0.as_ref().map(|v| v.idx())
    }

    /// Returns the index of node1 if it exists.
    pub fn node1_idx(&self) -> Option<usize> {
        self.node1.as_ref().map(|v| v.idx())
    }

    /// Returns the pairs representing the right-hand side (RHS) for the
    /// given companion coefficients.
    ///
    /// The history current source is stamped with opposite signs on the two
    /// nodes (single-node inductors to ground use one entry). Coupled
    /// inductors are stamped by their owning [`CoupledInductorsBundle`].
    pub fn pairs(&self, coeffs: &CompanionCoeffs) -> Pairs<Numeric, 2> {
        if self.coupled {
            return Pairs::new(&[]);
        }
        let i_hist = coeffs.inductor_history_current(
            self.value,
            &self.current_history,
            self.previous_voltage,
        );

        match (self.node0_idx(), self.node1_idx()) {
            (Some(node0_idx), Some(node1_idx)) => {
                Pairs::new(&[(node0_idx, -i_hist), (node1_idx, i_hist)])
            }
            (Some(node0_idx), None) => Pairs::new(&[(node0_idx, -i_hist)]),
            (None, Some(node1_idx)) => Pairs::new(&[(node1_idx, i_hist)]),
            (None, None) => Pairs::new(&[]),
        }
    }

    /// Returns the triples representing the inductor's contribution to matrix A.
    pub fn ac_triples(&self, freq: Numeric) -> Triples<ComplexNumeric, 4> {
        if self.coupled {
            return Triples::new(&[]);
        }
        let admittance = Complex {
            re: Numeric::zero(),
            im: -Numeric::one()
                / ((Numeric::one() + Numeric::one()) * Numeric::PI() * freq * self.value),
        };

        let node0_idx = if let Some(node) = &self.node0 {
            node.idx()
        } else {
            // If node0 doesn't exist, inductor is connected to ground through node1
            let node1_idx = self
                .node1
                .as_ref()
                .expect("Inductor must have at least one node connected")
                .idx();
            return Triples::new(&[(node1_idx, node1_idx, admittance)]);
        };

        let node1_idx = if let Some(node) = &self.node1 {
            node.idx()
        } else {
            return Triples::new(&[(node0_idx, node0_idx, admittance)]);
        };

        Triples::new(&[
            (node0_idx, node0_idx, admittance),
            (node1_idx, node1_idx, admittance),
            (node0_idx, node1_idx, -admittance),
            (node1_idx, node0_idx, -admittance),
        ])
    }
}

#[cfg(test)]
mod tests;
