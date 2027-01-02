use crate::spot::Numeric;

/// Test-only snapshot of the store's setup-resolved stamp data - the
/// mutual-inductance resolution the regression tests pin.
#[cfg(test)]
pub struct SetupSnapshot {
    /// K elements: `(nodes, (l1, l2, mutual))` per element, with the node
    /// references flattened to variable indices (`None` = ground).
    pub coupled: Vec<([Option<usize>; 4], [Numeric; 3])>,
    /// Whether each inductor is owned by a coupling (it stamps through its
    /// K element only).
    pub inductor_coupled: Vec<bool>,
    /// The resolved control branch variable index per current-controlled
    /// switch (`None` = unresolved).
    pub csw_control: Vec<Option<usize>>,
}

/// One frequency-independent/dependent noise current source contribution.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoiseContribution {
    /// Positive node index (None = ground).
    pub p: Option<usize>,
    /// Negative node index (None = ground).
    pub n: Option<usize>,
    /// Current noise spectral density (A^2/Hz).
    pub si: Numeric,
}
