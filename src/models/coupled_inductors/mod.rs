// Coupled inductors model for SPICE simulation
// Implements mutual inductance between two inductors

use crate::models::pairs::Pairs;
use crate::models::triples::StampIndices;
use crate::models::triples::Triples;
use crate::sim::integration::{COMPANION_MAX_ORDER, CompanionCoeffs};
use crate::spot::{ComplexNumeric, Numeric};
use num::traits::FloatConst;
use num::{Complex, One, Zero};
use std::sync::Arc;

pub mod serde;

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
        let k = self.coupling_factor;
        self.l1 = l1;
        self.l2 = l2;
        self.mutual_inductance = k * (l1 * l2).sqrt();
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

    /// Determinant K = L1*L2 - M^2.
    fn determinant(&self) -> Numeric {
        self.l1
            .mul_add(self.l2, -(self.mutual_inductance * self.mutual_inductance))
    }

    /// Conductance matrix G = (dt/a0) / K * [[L2, -M], [-M, L1]].
    /// Returns (g11, g22, g12) where g12 is the mutual (off-diagonal magnitude, negative).
    fn conductance_matrix(&self, coeffs: &CompanionCoeffs) -> Option<(Numeric, Numeric, Numeric)> {
        let k = self.determinant();
        if k <= Numeric::zero() || !k.is_finite() {
            return None;
        }
        // dt/a0 factor: equals inductor_conductance(1.0)
        let scale = coeffs.inductor_conductance(1.0) / k;
        let g11 = scale * self.l2;
        let g22 = scale * self.l1;
        let g12 = -(scale * self.mutual_inductance);
        Some((g11, g22, g12))
    }

    fn history_currents(&self, coeffs: &CompanionCoeffs) -> (Numeric, Numeric) {
        let k = self.determinant();
        if k <= Numeric::zero() || !k.is_finite() {
            return (Numeric::zero(), Numeric::zero());
        }
        // bdf history: -(1/a0)*sum(a_i*i[n-i])
        let h1 = coeffs.bdf_history_current(&self.current_history1);
        let h2 = coeffs.bdf_history_current(&self.current_history2);
        // trapezoidal previous-voltage contribution: weight * g * v[n-1]
        // For coupled system: g*v gives [g11*v1+g12*v2, g12*v1+g22*v2]
        let (g11, g22, g12) = match self.conductance_matrix(coeffs) {
            Some(v) => v,
            None => return (h1, h2),
        };
        let w = coeffs.trapezoidal_weight();
        let v1 = g11.mul_add(self.previous_voltage1, g12 * self.previous_voltage2);
        let v2 = g12.mul_add(self.previous_voltage1, g22 * self.previous_voltage2);
        (w.mul_add(v1, h1), w.mul_add(v2, h2))
    }

    fn stamp_conductance_block(
        out: &mut Vec<(usize, usize, Numeric)>,
        n0: Option<usize>,
        n1: Option<usize>,
        m0: Option<usize>,
        m1: Option<usize>,
        g: Numeric,
    ) {
        if let (Some(a), Some(b)) = (n0, m0) {
            out.push((a, b, g));
        }
        if let (Some(a), Some(b)) = (n0, m1) {
            out.push((a, b, -g));
        }
        if let (Some(a), Some(b)) = (n1, m0) {
            out.push((a, b, -g));
        }
        if let (Some(a), Some(b)) = (n1, m1) {
            out.push((a, b, g));
        }
    }

    /// Get the triple indices for MNA matrix contributions.
    pub fn get_stamp_indices(&self) -> Option<StampIndices<16>> {
        let triples = self.stamp_triples_entries(&CompanionCoeffs::dc());
        if triples.is_empty() {
            return None;
        }
        let mut idx = [(0usize, 0usize); 16];
        let len = triples.len().min(16);
        triples
            .into_iter()
            .take(16)
            .enumerate()
            .for_each(|(slot, (r, c, _))| idx[slot] = (r, c));
        Some(StampIndices::new(&idx[..len]))
    }

    fn stamp_triples_entries(&self, coeffs: &CompanionCoeffs) -> Vec<(usize, usize, Numeric)> {
        let Some((g11, g22, g12)) = self.conductance_matrix(coeffs) else {
            return Vec::new();
        };
        let (n00, n01) = (self.node0_idx1, self.node1_idx1);
        let (n10, n11) = (self.node0_idx2, self.node1_idx2);
        let mut out = Vec::with_capacity(16);
        // self blocks
        Self::stamp_conductance_block(&mut out, n00, n01, n00, n01, g11);
        Self::stamp_conductance_block(&mut out, n10, n11, n10, n11, g22);
        // mutual blocks
        Self::stamp_conductance_block(&mut out, n00, n01, n10, n11, g12);
        Self::stamp_conductance_block(&mut out, n10, n11, n00, n01, g12);
        out
    }

    /// Get time-variant triples for transient/DC companion stamping.
    pub fn get_time_variant_triples(&self, coeffs: &CompanionCoeffs) -> Triples<Numeric, 16> {
        let entries = self.stamp_triples_entries(coeffs);
        Triples::new(&entries)
    }

    /// Get RHS current-source contributions (history terms).
    pub fn get_pairs(&self, coeffs: &CompanionCoeffs) -> Pairs<Numeric, 4> {
        let (i1, i2) = self.history_currents(coeffs);
        let mut out: Vec<(usize, Numeric)> = Vec::with_capacity(4);
        match (self.node0_idx1, self.node1_idx1) {
            (Some(n0), Some(n1)) => {
                out.push((n0, -i1));
                out.push((n1, i1));
            }
            (Some(n0), None) => out.push((n0, -i1)),
            (None, Some(n1)) => out.push((n1, i1)),
            (None, None) => {}
        }
        match (self.node0_idx2, self.node1_idx2) {
            (Some(n0), Some(n1)) => {
                out.push((n0, -i2));
                out.push((n1, i2));
            }
            (Some(n0), None) => out.push((n0, -i2)),
            (None, Some(n1)) => out.push((n1, i2)),
            (None, None) => {}
        }
        Pairs::new(&out)
    }

    /// Get AC triples for AC analysis.
    pub fn get_ac_triples(&self, freq: Numeric) -> Triples<ComplexNumeric, 16> {
        let k = self.determinant();
        if k <= Numeric::zero() || !k.is_finite() || freq < Numeric::zero() {
            return Triples::new(&[]);
        }
        let omega = (Numeric::one() + Numeric::one()) * Numeric::PI() * freq;
        if omega == 0.0 {
            return Triples::new(&[]);
        }
        // Y = -j/(omega*K) * [[L2, -M], [-M, L1]]
        let scale = -Numeric::one() / (omega * k);
        let y11 = Complex {
            re: Numeric::zero(),
            im: scale * self.l2,
        };
        let y22 = Complex {
            re: Numeric::zero(),
            im: scale * self.l1,
        };
        let y12 = Complex {
            re: Numeric::zero(),
            im: -(scale * self.mutual_inductance),
        };

        fn stamp_c(
            out: &mut Vec<(usize, usize, ComplexNumeric)>,
            n0: Option<usize>,
            n1: Option<usize>,
            m0: Option<usize>,
            m1: Option<usize>,
            g: ComplexNumeric,
        ) {
            if let (Some(a), Some(b)) = (n0, m0) {
                out.push((a, b, g));
            }
            if let (Some(a), Some(b)) = (n0, m1) {
                out.push((a, b, -g));
            }
            if let (Some(a), Some(b)) = (n1, m0) {
                out.push((a, b, -g));
            }
            if let (Some(a), Some(b)) = (n1, m1) {
                out.push((a, b, g));
            }
        }

        let (n00, n01) = (self.node0_idx1, self.node1_idx1);
        let (n10, n11) = (self.node0_idx2, self.node1_idx2);
        let mut out = Vec::with_capacity(16);
        stamp_c(&mut out, n00, n01, n00, n01, y11);
        stamp_c(&mut out, n10, n11, n10, n11, y22);
        stamp_c(&mut out, n00, n01, n10, n11, y12);
        stamp_c(&mut out, n10, n11, n00, n01, y12);
        Triples::new(&out)
    }

    /// Get complex triple indices for AC analysis.
    pub fn get_cplx_stamp_indices(&self) -> Option<StampIndices<16>> {
        self.get_stamp_indices()
    }

    /// Coupled inductors are linear (but own dynamic state).
    pub const fn is_nonlinear(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests;
