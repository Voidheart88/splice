//! The per-family structure-of-arrays device store.
//!
//! Goal plan: `docs/notes/aos-soa-goal-plan-2026-12-27.md`. The store is the
//! evaluation-oriented representation of the circuit: per device family, one
//! contiguous array of 32-bit node references, the packed
//! evaluation-relevant parameters, and the cold metadata (element names) in
//! separate vectors. Phase 1 grows it family by family behind the
//! `Vec<Element>` adapter; Phase 2 makes it the interchange format.
//!
//! Adapter-era invariant: a family enters the store only when its element
//! data is immutable after simulation setup (the store is built once in
//! `Simulator::try_from` and never synced). Resistors qualify - nothing
//! mutates them after setup; the DC sweep touches voltage sources and the
//! AC pass touches reactive bundles.

use std::num::NonZeroU32;
use std::sync::Arc;

use crate::models::Element;
use crate::spot::Numeric;

/// A node reference in the store: [`None`] is ground (node "0"), `Some(n)`
/// addresses the variable table at index `n.get() - 1`. 4 bytes (decision
/// D2 of the goal plan).
pub type NodeRef = Option<NonZeroU32>;

/// The resistor family: `(node0, node1)`, resistance and name per device,
/// in deck order. Purely linear - the stamps never depend on the solution,
/// the frequency or the timestep.
#[derive(Debug, Clone, Default)]
pub struct ResistorFamily {
    /// `(node0, node1)` per resistor.
    nodes: Vec<[NodeRef; 2]>,
    /// Resistance in ohms per resistor.
    values: Vec<Numeric>,
    /// Element names (cold metadata).
    names: Vec<Arc<str>>,
}

impl ResistorFamily {
    /// Appends one resistor from its bundle.
    fn push(&mut self, element: &crate::models::ResistorBundle) {
        let to_ref = |idx: Option<usize>| {
            let raw = idx?;
            let reference = NonZeroU32::new(raw as u32 + 1)
                .expect("variable index fits a 32-bit store reference");
            Some(reference)
        };
        self.nodes
            .push([to_ref(element.node0_idx()), to_ref(element.node1_idx())]);
        self.values.push(element.value());
        self.names.push(element.name());
    }

    /// Appends the constant MNA stamps of every resistor to `out`:
    /// the 4-entry conductance stamp between two nodes, the single diagonal
    /// for a grounded connection, nothing for a fully grounded device.
    ///
    /// The (row, col) pairs are recomputed from the 4-byte node references
    /// per call - cheap arithmetic; the pattern precomputation is a later
    /// phase.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.nodes
            .iter()
            .zip(&self.values)
            .for_each(|(&nodes, &value)| Self::constant_triplets_one(out, nodes, value));
    }

    /// The constant MNA stamps of one resistor.
    fn constant_triplets_one(
        out: &mut Vec<(usize, usize, Numeric)>,
        nodes: [NodeRef; 2],
        value: Numeric,
    ) {
        let conductance = 1.0 / value;
        let a = nodes[0].map(|node| node.get() as usize - 1);
        let c = nodes[1].map(|node| node.get() as usize - 1);
        match (a, c) {
            (Some(a), Some(c)) => {
                out.push((a, a, conductance));
                out.push((c, c, conductance));
                out.push((a, c, -conductance));
                out.push((c, a, -conductance));
            }
            (Some(idx), None) | (None, Some(idx)) => {
                out.push((idx, idx, conductance));
            }
            (None, None) => {}
        }
    }
}

/// The per-family device store (Phase 1: growing family by family).
#[derive(Debug, Clone, Default)]
pub struct Elements {
    /// The resistor family.
    pub(crate) resistors: ResistorFamily,
}

impl Elements {
    /// Collects the migrated families from the parsed elements (adapter
    /// era: `Vec<Element>` stays the source of truth for every non-migrated
    /// path).
    pub(crate) fn from_elements(elements: &[Element]) -> Self {
        let mut store = Self::default();
        elements.iter().for_each(|element| {
            if let Element::Resistor(resistor) = element {
                store.resistors.push(resistor);
            }
        });
        store
    }
}
