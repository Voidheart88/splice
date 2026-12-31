//! Coupled inductors model for SPICE simulation.
//!
//! Implements mutual inductance between two inductors. The stamps are grouped
//! by contribution in [`reactive`] - a coupled pair has no constant or
//! nonlinear part.

pub mod serde;

pub mod help;
pub mod reactive;

use crate::sim::integration::COMPANION_MAX_ORDER;
use crate::spot::Numeric;
use num::Zero;
use std::sync::Arc;

/// Bundle containing two inductors and their mutual coupling.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub struct CoupledInductorsBundle {
    name: Arc<str>,
    inductor1: Arc<str>, // Name of first inductor
    inductor2: Arc<str>, // Name of second inductor
    coupling_factor: Numeric,
    mutual_inductance: Numeric, // M = k * sqrt(L1*L2)
    l1: Numeric,
    l2: Numeric,
    // Node indices for the coupled inductors (set during simulation setup)
    node0_idx1: Option<usize>,
    node1_idx1: Option<usize>,
    node0_idx2: Option<usize>,
    node1_idx2: Option<usize>,
    // Previous currents/voltages for transient simulation
    previous_current1: Numeric,
    previous_current2: Numeric,
    previous_voltage1: Numeric,
    previous_voltage2: Numeric,
    /// History of branch-1 currents for BDF (`history[0]` = most recent).
    current_history1: Vec<Numeric>,
    /// History of branch-2 currents for BDF (`history[0]` = most recent).
    current_history2: Vec<Numeric>,
}

impl CoupledInductorsBundle {
    /// Create a new coupled inductors bundle.
    pub fn new(
        name: Arc<str>,
        inductor1: Arc<str>,
        inductor2: Arc<str>,
        coupling_factor: Numeric,
    ) -> Self {
        Self {
            name,
            inductor1,
            inductor2,
            coupling_factor,
            mutual_inductance: 0.0,
            l1: 0.0,
            l2: 0.0,
            node0_idx1: None,
            node1_idx1: None,
            node0_idx2: None,
            node1_idx2: None,
            previous_current1: Numeric::zero(),
            previous_current2: Numeric::zero(),
            previous_voltage1: Numeric::zero(),
            previous_voltage2: Numeric::zero(),
            current_history1: Vec::new(),
            current_history2: Vec::new(),
        }
    }

    pub fn name(&self) -> Arc<str> {
        self.name.clone()
    }

    pub fn inductor1(&self) -> Arc<str> {
        self.inductor1.clone()
    }

    pub fn inductor2(&self) -> Arc<str> {
        self.inductor2.clone()
    }

    pub const fn coupling_factor(&self) -> Numeric {
        self.coupling_factor
    }

    /// Calculate mutual inductance from coupling factor and inductor values.
    pub fn calculate_mutual_inductance(&mut self, l1: Numeric, l2: Numeric) {
        self.l1 = l1;
        self.l2 = l2;
        self.mutual_inductance = crate::models::mutual_inductance(self.coupling_factor, l1, l2);
    }

    pub const fn mutual_inductance(&self) -> Numeric {
        self.mutual_inductance
    }

    /// Set the node indices for the coupled inductors.
    pub const fn set_node_indices(
        &mut self,
        node0_idx1: Option<usize>,
        node1_idx1: Option<usize>,
        node0_idx2: Option<usize>,
        node1_idx2: Option<usize>,
    ) {
        self.node0_idx1 = node0_idx1;
        self.node1_idx1 = node1_idx1;
        self.node0_idx2 = node0_idx2;
        self.node1_idx2 = node1_idx2;
    }

    /// Update the previous currents for transient simulation.
    pub fn update_previous_currents(&mut self, current1: Numeric, current2: Numeric) {
        self.previous_current1 = current1;
        self.previous_current2 = current2;
        self.current_history1.insert(0, current1);
        self.current_history1.truncate(COMPANION_MAX_ORDER);
        self.current_history2.insert(0, current2);
        self.current_history2.truncate(COMPANION_MAX_ORDER);
    }

    /// Update the previous terminal voltages for trapezoidal integration.
    pub const fn update_previous_voltages(&mut self, voltage1: Numeric, voltage2: Numeric) {
        self.previous_voltage1 = voltage1;
        self.previous_voltage2 = voltage2;
    }

    /// Get the previous currents.
    pub const fn previous_currents(&self) -> (Numeric, Numeric) {
        (self.previous_current1, self.previous_current2)
    }

    /// Get the previous voltages.
    pub const fn previous_voltages(&self) -> (Numeric, Numeric) {
        (self.previous_voltage1, self.previous_voltage2)
    }

    /// The BDF current history of branch 1.
    pub fn current_history1(&self) -> &[Numeric] {
        &self.current_history1
    }

    /// The BDF current history of branch 2.
    pub fn current_history2(&self) -> &[Numeric] {
        &self.current_history2
    }

    /// The four node indices `(node0_idx1, node1_idx1, node0_idx2,
    /// node1_idx2)`.
    pub const fn node_indices(&self) -> [Option<usize>; 4] {
        [
            self.node0_idx1,
            self.node1_idx1,
            self.node0_idx2,
            self.node1_idx2,
        ]
    }

    /// The packed inductances `(l1, l2, mutual)`.
    pub const fn inductances(&self) -> [Numeric; 3] {
        [self.l1, self.l2, self.mutual_inductance]
    }

    /// Coupled inductors are linear (but own dynamic state).
    pub const fn is_nonlinear(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests;
