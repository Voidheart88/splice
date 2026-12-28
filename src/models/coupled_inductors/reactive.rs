//! Reactive MNA contributions of coupled inductors.
//!
//! Coupled inductors are [`ModelKind::LinearReactive`](crate::models::ModelKind):
//! their stamps depend on the timestep (companion model) or the frequency
//! (admittance), never on the solution.
//!
//! The companion stamps are data-taking: the free functions below work on
//! the four node indices, the packed inductances `(l1, l2, mutual)` and the
//! per-timestep state (both BDF histories, both previous voltages), the
//! device store calls them per K element; the [`CoupledInductorsBundle`]
//! methods delegate to them.

use super::CoupledInductorsBundle;
use crate::models::{Pairs, StampIndices, Triples};
use crate::sim::integration::CompanionCoeffs;
use crate::spot::{ComplexNumeric, Numeric};
use num::traits::FloatConst;
use num::{Complex, One, Zero};

/// The coupled conductance matrix `G = (dt/a0) / K * [[L2, -M], [-M, L1]]`
/// with `K = L1*L2 - M^2`.
///
/// Returns `(g11, g22, g12)` where `g12` is the mutual (off-diagonal
/// magnitude, negative); `None` for a non-positive or non-finite
/// determinant.
pub fn coupled_conductances(
    inductances: [Numeric; 3],
    coeffs: &CompanionCoeffs,
) -> Option<(Numeric, Numeric, Numeric)> {
    let [l1, l2, mutual] = inductances;
    let k = l1.mul_add(l2, -(mutual * mutual));
    if k <= Numeric::zero() || !k.is_finite() {
        return None;
    }
    // dt/a0 factor: equals inductor_conductance(1.0)
    let scale = coeffs.inductor_conductance(1.0) / k;
    let g11 = scale * l2;
    let g22 = scale * l1;
    let g12 = -(scale * mutual);
    Some((g11, g22, g12))
}

/// The BDF history currents plus the trapezoidal previous-voltage
/// contribution of the coupled pair.
///
/// For the coupled system `g*v` gives `[g11*v1+g12*v2, g12*v1+g22*v2]`.
pub fn coupled_history_currents(
    inductances: [Numeric; 3],
    history1: &[Numeric],
    history2: &[Numeric],
    previous_voltage1: Numeric,
    previous_voltage2: Numeric,
    coeffs: &CompanionCoeffs,
) -> (Numeric, Numeric) {
    let [l1, l2, mutual] = inductances;
    let k = l1.mul_add(l2, -(mutual * mutual));
    if k <= Numeric::zero() || !k.is_finite() {
        return (Numeric::zero(), Numeric::zero());
    }
    // bdf history: -(1/a0)*sum(a_i*i[n-i])
    let h1 = coeffs.bdf_history_current(history1);
    let h2 = coeffs.bdf_history_current(history2);
    let (g11, g22, g12) = match coupled_conductances(inductances, coeffs) {
        Some(v) => v,
        None => return (h1, h2),
    };
    let w = coeffs.trapezoidal_weight();
    let v1 = g11.mul_add(previous_voltage1, g12 * previous_voltage2);
    let v2 = g12.mul_add(previous_voltage1, g22 * previous_voltage2);
    (w.mul_add(v1, h1), w.mul_add(v2, h2))
}

/// Appends the four conductance entries between two node pairs.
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

/// The coupled conductance stamp entries for the given coefficients: the
/// two self blocks and the two mutual blocks.
pub fn coupled_stamp_entries(
    nodes: [Option<usize>; 4],
    inductances: [Numeric; 3],
    coeffs: &CompanionCoeffs,
) -> Vec<(usize, usize, Numeric)> {
    let Some((g11, g22, g12)) = coupled_conductances(inductances, coeffs) else {
        return Vec::new();
    };
    let [n00, n01, n10, n11] = nodes;
    let mut out = Vec::with_capacity(16);
    // self blocks
    stamp_conductance_block(&mut out, n00, n01, n00, n01, g11);
    stamp_conductance_block(&mut out, n10, n11, n10, n11, g22);
    // mutual blocks
    stamp_conductance_block(&mut out, n00, n01, n10, n11, g12);
    stamp_conductance_block(&mut out, n10, n11, n00, n01, g12);
    out
}

/// The coupled history-current pairs: `-i1`/`+i1` on branch-1's nodes and
/// `-i2`/`+i2` on branch-2's nodes (grounded terminals drop their entry).
pub fn coupled_history_pairs(
    nodes: [Option<usize>; 4],
    i1: Numeric,
    i2: Numeric,
) -> Pairs<Numeric, 4> {
    let [n00, n01, n10, n11] = nodes;
    let mut out: Vec<(usize, Numeric)> = Vec::with_capacity(4);
    match (n00, n01) {
        (Some(n0), Some(n1)) => {
            out.push((n0, -i1));
            out.push((n1, i1));
        }
        (Some(n0), None) => out.push((n0, -i1)),
        (None, Some(n1)) => out.push((n1, i1)),
        (None, None) => {}
    }
    match (n10, n11) {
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

/// The coupled inductors' AC admittance stamps: `Y = -j/(ωK)·[[L2, -M],
/// [-M, L1]]` with `K = L1·L2 - M²`. Nothing for a non-positive
/// determinant, a non-finite determinant or a non-positive frequency.
pub fn coupled_ac_triples(
    nodes: [Option<usize>; 4],
    inductances: [Numeric; 3],
    freq: Numeric,
) -> Triples<ComplexNumeric, 16> {
    let [l1, l2, mutual] = inductances;
    let k = l1.mul_add(l2, -(mutual * mutual));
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
        im: scale * l2,
    };
    let y22 = Complex {
        re: Numeric::zero(),
        im: scale * l1,
    };
    let y12 = Complex {
        re: Numeric::zero(),
        im: -(scale * mutual),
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

    let (n00, n01) = (nodes[0], nodes[1]);
    let (n10, n11) = (nodes[2], nodes[3]);
    let mut out = Vec::with_capacity(16);
    stamp_c(&mut out, n00, n01, n00, n01, y11);
    stamp_c(&mut out, n10, n11, n10, n11, y22);
    stamp_c(&mut out, n00, n01, n10, n11, y12);
    stamp_c(&mut out, n10, n11, n00, n01, y12);
    Triples::new(&out)
}

impl CoupledInductorsBundle {
    fn history_currents(&self, coeffs: &CompanionCoeffs) -> (Numeric, Numeric) {
        coupled_history_currents(
            self.inductances(),
            &self.current_history1,
            &self.current_history2,
            self.previous_voltage1,
            self.previous_voltage2,
            coeffs,
        )
    }

    /// Get the triple indices for MNA matrix contributions.
    pub fn get_stamp_indices(&self) -> Option<StampIndices<16>> {
        let triples = coupled_stamp_entries(
            self.node_indices(),
            self.inductances(),
            &CompanionCoeffs::dc(),
        );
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

    /// Get time-variant triples for transient/DC companion stamping.
    pub fn get_time_variant_triples(&self, coeffs: &CompanionCoeffs) -> Triples<Numeric, 16> {
        Triples::new(&coupled_stamp_entries(
            self.node_indices(),
            self.inductances(),
            coeffs,
        ))
    }

    /// Get RHS current-source contributions (history terms).
    pub fn get_pairs(&self, coeffs: &CompanionCoeffs) -> Pairs<Numeric, 4> {
        let (i1, i2) = self.history_currents(coeffs);
        coupled_history_pairs(self.node_indices(), i1, i2)
    }

    /// Get AC triples for AC analysis.
    pub fn get_ac_triples(&self, freq: Numeric) -> Triples<ComplexNumeric, 16> {
        coupled_ac_triples(self.node_indices(), self.inductances(), freq)
    }

    /// Get complex triple indices for AC analysis.
    pub fn get_cplx_stamp_indices(&self) -> Option<StampIndices<16>> {
        self.get_stamp_indices()
    }
}
