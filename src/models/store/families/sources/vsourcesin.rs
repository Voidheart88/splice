use super::super::super::*;

impl VSourceSinFamily {
    /// Appends one source from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::VSourceSinBundle) {
        self.branch.push(Some(node_ref(element.branch_idx())));
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.parameters.push([
            element.dc_offset(),
            element.amplitude(),
            element.frequency(),
            element.phase(),
        ]);
        self.names.push(element.name());
        self.ac_values.push(element.ac_value());
    }

    /// Appends the constant branch-row triplets of every source to `out`:
    /// the shared voltage-source MNA stamp.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.branch
            .iter()
            .zip(&self.nodes)
            .for_each(|(&branch, &nodes)| {
                let branch_ref = branch.map(|n| n.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                let [node0, node1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = vsource_branch_triples(branch_idx, node0, node1);
                out.extend_from_slice(triplets.as_slice());
            });
    }

    /// Appends the time-variant pairs of every source to `out`: the
    /// waveform value at `time` (the DC offset without one) on the branch
    /// row.
    pub(crate) fn time_variant_pairs(
        &self,
        time: Option<&Numeric>,
        out: &mut Vec<(usize, Numeric)>,
    ) {
        self.branch
            .iter()
            .zip(&self.parameters)
            .for_each(|(&branch, parameters)| {
                let branch_ref = branch.map(|n| n.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                let [dc_offset, amplitude, frequency, phase] = *parameters;
                let value = sine_value(dc_offset, amplitude, frequency, phase, time);
                out.push((branch_idx, value));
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
