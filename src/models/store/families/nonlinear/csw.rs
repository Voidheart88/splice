use super::super::super::*;

impl CswFamily {
    /// Appends one switch from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::CswBundle) {
        self.nodes.push([
            element.n1_idx().map(node_ref),
            element.n2_idx().map(node_ref),
            element.control_branch_idx.map(node_ref),
        ]);
        self.options.push(element.options.clone());
        self.names.push(element.name());
        self.model_names.push(element.model_name.clone());
        self.control_vsources.push(element.control_vsource.clone());
        self.ac_mode.push(None);
    }

    /// Resolves every switch's control branch index from the controlling
    /// voltage source's branch variable - the store-side twin of the
    /// bundle setup (preparation dual-writes both). `branch_indices` maps
    /// variable names to MNA indices.
    pub(in crate::models::store) fn resolve_control_branches(
        &mut self,
        branch_indices: &HashMap<Arc<str>, usize>,
    ) {
        self.control_vsources
            .iter()
            .zip(&mut self.nodes)
            .for_each(|(source, nodes)| {
                nodes[2] = control_branch_index(source.as_ref(), branch_indices).map(node_ref);
            });
    }

    /// Appends the Newton stamps of every switch to the flat buffers: one
    /// evaluation per device (the control-current conductance law).
    pub(crate) fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.options)
            .for_each(|(&nodes, options)| {
                // (node1, node2, control_branch) variable indices.
                let [n1, n2, control] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let stamps = csw_stamps(options, [n1, n2], control, x_vec);
                triplets.extend_from_slice(stamps.0.as_slice());
                pairs.extend_from_slice(stamps.1.as_slice());
            });
    }

    /// Appends the frequency-independent AC conductance stamps of every
    /// switch to `out`; an unlinearized switch falls back to its
    /// zero-control conductance, mirroring the bundle's AC mode fallback.
    pub(crate) fn ac_constant_triplets(&self, out: &mut Vec<(usize, usize, ComplexNumeric)>) {
        self.nodes
            .iter()
            .zip(&self.options)
            .zip(&self.ac_mode)
            .for_each(|((&nodes, options), ac_mode)| {
                // (node1, node2) variable indices.
                let [n1, n2, _] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let fallback = switch_conductance(options, Numeric::zero());
                let g = ac_mode.as_ref().map_or(fallback, |g| *g);
                let triplets = switch_conductance_triples([n1, n2], g);
                push_complex_triplets(out, triplets.as_slice());
            });
    }
}
