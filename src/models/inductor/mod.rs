/// The Inductor Module. As every module this module encapsulates everything regarding an inductor bundle
/// This includes parsing from various formats as well as the conductance-behaviour.
pub(crate) mod serde;
pub(crate) mod spice;

use std::sync::Arc;

use num::traits::FloatConst;
use num::{Complex, One, Zero};

use super::*;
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
    /// history[0] = most recent, history[1] = previous, etc.
    pub current_history: Vec<Numeric>,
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
        }
    }

    /// Returns the name of the inductor bundle.
    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    /// Reassign the node variable indices.
    pub(crate) fn resolve_variables(&mut self, resolve: &mut impl FnMut(&Variable) -> Variable) {
        self.node0 = self.node0.as_ref().map(|var| resolve(var));
        self.node1 = self.node1.as_ref().map(|var| resolve(var));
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
    pub fn set_previous_voltage(&mut self, v: Numeric) {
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
        // Keep only the last few values (typically 2-3 for BDF2-3)
        if self.current_history.len() > 3 {
            self.current_history.truncate(3);
        }
    }

    /// Returns the triples representing the inductor's contribution to matrix A.
    /// If `delta_t` is provided, the transient conductance is calculated using trapezoidal integration.
    ///
    /// # Arguments
    ///
    /// * `delta_t` - Optional time step for transient simulation.
    pub fn triples(&self, delta_t: Option<&Numeric>) -> Triples<Numeric, 4> {
        // Equivalent conductance for the inductance (trapezoidal: 2*dt/L)
        let equivalent_conductance =
            delta_t.map_or(DEFAULT_CONDUCTANCE, |dt| (2.0 * dt) / self.value);

        let node0_idx = if let Some(node) = &self.node0 {
            node.idx()
        } else {
            // If node0 doesn't exist, inductor is connected to ground through node1
            let node1_idx = self
                .node1
                .as_ref()
                .expect("Inductor must have at least one node connected")
                .idx();
            return Triples::new(&[(node1_idx, node1_idx, equivalent_conductance)]);
        };

        let node1_idx = if let Some(node) = &self.node1 {
            node.idx()
        } else {
            return Triples::new(&[(node0_idx, node0_idx, equivalent_conductance)]);
        };

        Triples::new(&[
            (node0_idx, node0_idx, equivalent_conductance),
            (node1_idx, node1_idx, equivalent_conductance),
            (node0_idx, node1_idx, -equivalent_conductance),
            (node1_idx, node0_idx, -equivalent_conductance),
        ])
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

    /// Returns the index of node0 if it exists.
    pub fn node0_idx(&self) -> Option<usize> {
        self.node0.as_ref().map(|v| v.idx())
    }

    /// Returns the index of node1 if it exists.
    pub fn node1_idx(&self) -> Option<usize> {
        self.node1.as_ref().map(|v| v.idx())
    }

    /// Returns the pairs representing the right-hand side (RHS) for transient simulation.
    /// Backward Euler companion model: I_k = I_{k-1} + (dt/L) * V_k.
    /// With G_eq = dt/L, the history current source contributes +-I_{k-1} to RHS.
    pub fn pairs(&self, _delta_t: &Numeric) -> Pairs<Numeric, 2> {
        let i_prev = self.previous_current;

        let node0_idx = if let Some(idx) = self.node0_idx() {
            idx
        } else {
            let node1_idx = self
                .node1_idx()
                .expect("Inductor must have at least one node connected");
            return Pairs::new(&[(node1_idx, i_prev)]);
        };
        let node1_idx = if let Some(idx) = self.node1_idx() {
            idx
        } else {
            return Pairs::new(&[(node0_idx, -i_prev)]);
        };

        Pairs::new(&[(node0_idx, -i_prev), (node1_idx, i_prev)])
    }

    /// Returns the pairs representing the right-hand side (RHS) for trapezoidal integration.
    /// Trapezoidal: I_k = I_{k-1} + (dt/2L)*(V_k + V_{k-1})
    /// History term: I_{k-1} + (dt/2L)*V_{k-1}
    pub fn pairs_trapezoidal(&self, delta_t: &Numeric) -> Pairs<Numeric, 2> {
        // History current: I_{k-1} + (dt/2L)*V_{k-1}
        let history_current =
            (delta_t / (2.0 * self.value)).mul_add(self.previous_voltage, self.previous_current);

        let node0_idx = if let Some(idx) = self.node0_idx() {
            idx
        } else {
            let node1_idx = self
                .node1_idx()
                .expect("Inductor must have at least one node connected");
            return Pairs::new(&[(node1_idx, history_current)]);
        };
        let node1_idx = if let Some(idx) = self.node1_idx() {
            idx
        } else {
            return Pairs::new(&[(node0_idx, -history_current)]);
        };

        Pairs::new(&[(node0_idx, -history_current), (node1_idx, history_current)])
    }

    /// Returns the triples representing matrix A for trapezoidal integration.
    /// For trapezoidal: G_eq = (2 * Δt) / L
    pub fn triples_trapezoidal(&self, delta_t: &Numeric) -> Triples<Numeric, 4> {
        // Use the same formula as triples() since it already uses trapezoidal
        self.triples(Some(delta_t))
    }

    /// Returns the pairs representing the right-hand side (RHS) for BDF integration.
    /// History current source contribution: +-I_hist.
    pub fn pairs_bdf(&self, _delta_t: &Numeric) -> Pairs<Numeric, 2> {
        let i_hist = if !self.current_history.is_empty() {
            self.current_history[0]
        } else {
            Numeric::zero()
        };

        let node0_idx = if let Some(idx) = self.node0_idx() {
            idx
        } else {
            let node1_idx = self
                .node1_idx()
                .expect("Inductor must have at least one node connected");
            return Pairs::new(&[(node1_idx, i_hist)]);
        };
        let node1_idx = if let Some(idx) = self.node1_idx() {
            idx
        } else {
            return Pairs::new(&[(node0_idx, -i_hist)]);
        };

        Pairs::new(&[(node0_idx, -i_hist), (node1_idx, i_hist)])
    }

    /// Returns the triples representing the inductor's contribution to matrix A.
    pub fn ac_triples(&self, freq: Numeric) -> Triples<ComplexNumeric, 4> {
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
