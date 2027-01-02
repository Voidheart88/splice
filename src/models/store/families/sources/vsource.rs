use super::super::super::*;

impl VSourceFamily {
    /// Appends one source from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::VSourceBundle) {
        self.branch.push(Some(node_ref(element.branch_idx())));
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.values.push(element.value());
        self.names.push(element.name());
        self.ac_values.push(element.ac_value());
    }

    /// The family index of the source with `name` - the element names are
    /// unique per circuit, so the sweep finds its store slot by name.
    pub(crate) fn index_of_name(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|stored| stored.as_ref() == name)
    }

    /// Case-insensitive name lookup (for .step).
    pub(crate) fn index_of_name_ignore_case(&self, name: &str) -> Option<usize> {
        self.names
            .iter()
            .position(|stored| stored.as_ref().eq_ignore_ascii_case(name))
    }

    /// Writes the source value at `device` - the DC sweep's per-point write
    /// (the bundle keeps a synced copy during the adapter era).
    pub(crate) fn set_value(&mut self, device: usize, value: Numeric) {
        self.values[device] = value;
    }

    /// The current source value at `device` - the sweep-written copy the
    /// stamp path and the initial guess read.
    pub(crate) fn value(&self, device: usize) -> Numeric {
        self.values[device]
    }

    /// Branch variable index for source `device`.
    pub(crate) fn branch_index(&self, device: usize) -> usize {
        self.branch[device]
            .map(|n| n.get() as usize - 1)
            .expect("branch present")
    }

    /// Adds each source's initial-guess contribution to `acc`: the value on
    /// node0 and its negation on node1 (a grounded node contributes nothing).
    pub(crate) fn guess_contribution(&self, acc: &mut [Numeric]) {
        self.nodes
            .iter()
            .zip(&self.values)
            .for_each(|(&nodes, &value)| Self::guess_one(nodes, value, acc));
    }

    /// One source's guess contribution to `acc`.
    pub(in crate::models::store) fn guess_one(
        nodes: [NodeRef; 2],
        value: Numeric,
        acc: &mut [Numeric],
    ) {
        let node0 = nodes[0].map(|n| n.get() as usize - 1);
        let node1 = nodes[1].map(|n| n.get() as usize - 1);
        if let Some(idx) = node0 {
            acc[idx] += value;
        }
        if let Some(idx) = node1 {
            acc[idx] += -value;
        }
    }

    /// Appends the constant branch-row triplets of every source to `out`:
    /// the polarized voltage-source MNA stamp.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.branch
            .iter()
            .zip(&self.nodes)
            .for_each(|(&branch, &nodes)| {
                let branch_ref = branch.map(|n| n.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                let [node0, node1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = vsource_triples(branch_idx, node0, node1);
                out.extend_from_slice(triplets.as_slice());
            });
    }

    /// Appends the constant value pairs of every source to `out`: the
    /// source value on its branch row, read from the current (sweep-written)
    /// value.
    pub(crate) fn constant_pairs(&self, out: &mut Vec<(usize, Numeric)>) {
        self.branch
            .iter()
            .zip(&self.values)
            .for_each(|(&branch, &value)| {
                let branch_ref = branch.map(|n| n.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                let pairs = vsource_value_pair(branch_idx, value);
                out.extend_from_slice(pairs.as_slice());
            });
    }

    /// Appends the AC excitation pairs of every source to `out`: the AC
    /// value on the branch row (`None` sources contribute nothing).
    pub(crate) fn ac_pairs(&self, out: &mut Vec<(usize, ComplexNumeric)>) {
        self.branch
            .iter()
            .zip(&self.ac_values)
            .filter_map(|(&branch, &ac_value)| ac_value.map(|ac| (branch, ac)))
            .for_each(|(branch, ac)| {
                let branch_ref = branch.map(|n| n.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                out.push((branch_idx, ComplexNumeric::new(ac, Numeric::zero())));
            });
    }
}
