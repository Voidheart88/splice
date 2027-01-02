use super::super::super::*;

impl ISourceFamily {
    /// Appends one source from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::ISourceBundle) {
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.values.push(element.value());
        self.names.push(element.name());
    }

    /// The family index of the source with `name`.
    pub(crate) fn index_of_name(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|stored| stored.as_ref() == name)
    }

    /// Case-insensitive name lookup (for .step).
    pub(crate) fn index_of_name_ignore_case(&self, name: &str) -> Option<usize> {
        self.names
            .iter()
            .position(|stored| stored.as_ref().eq_ignore_ascii_case(name))
    }

    /// Writes the source value at `device`.
    pub(crate) fn set_value(&mut self, device: usize, value: Numeric) {
        self.values[device] = value;
    }

    /// The source value at `device`.
    pub(crate) fn value(&self, device: usize) -> Numeric {
        self.values[device]
    }

    /// Node indices for source `device`.
    pub(crate) fn node_indices(&self, device: usize) -> (Option<usize>, Option<usize>) {
        let [p, n] = self.nodes[device];
        (
            p.map(|n| n.get() as usize - 1),
            n.map(|n| n.get() as usize - 1),
        )
    }

    /// Appends the constant pairs of every source to `out`: the node
    /// injection of the source value.
    pub(crate) fn constant_pairs(&self, out: &mut Vec<(usize, Numeric)>) {
        self.nodes
            .iter()
            .zip(&self.values)
            .for_each(|(&nodes, &value)| {
                let [node0, node1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let pairs = isource_pairs([node0, node1], value);
                out.extend_from_slice(pairs.as_slice());
            });
    }
}
