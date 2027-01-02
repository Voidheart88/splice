use super::super::super::*;

impl SwFamily {
    /// Appends one switch from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::SwBundle) {
        self.nodes.push([
            element.n1_idx().map(node_ref),
            element.n2_idx().map(node_ref),
            element.cp_idx().map(node_ref),
            element.cn_idx().map(node_ref),
        ]);
        self.options.push(element.options.clone());
        self.names.push(element.name());
        self.model_names.push(element.model_name.clone());
        self.ac_mode.push(None);
    }

    /// Appends the Newton stamps of every switch to the flat buffers: one
    /// evaluation per device (the control-voltage conductance law).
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
                // (node1, node2, ctrl_p, ctrl_n) variable indices.
                let [n1, n2, cp, cn] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let stamps = sw_stamps(options, [n1, n2], [cp, cn], x_vec);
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
                let [n1, n2, _, _] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let fallback = switch_conductance(options, Numeric::zero());
                let g = ac_mode.as_ref().map_or(fallback, |g| *g);
                let triplets = switch_conductance_triples([n1, n2], g);
                push_complex_triplets(out, triplets.as_slice());
            });
    }
}
