use super::super::*;

impl ISourcePulseFamily {
    /// Appends one source from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::ISourcePulseBundle) {
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.parameters.push([
            element.initial_value(),
            element.pulsed_value(),
            element.delay_time(),
            element.rise_time(),
            element.fall_time(),
            element.pulse_width(),
            element.period(),
        ]);
        self.names.push(element.name());
    }

    /// Appends the time-variant pairs of every source to `out`: the
    /// waveform value at `time` (the initial value without one) injected at
    /// the nodes.
    pub(crate) fn time_variant_pairs(
        &self,
        time: Option<&Numeric>,
        out: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.parameters)
            .for_each(|(&nodes, parameters)| {
                let [node0, node1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let value = pulse_current_value(*parameters, time);
                let pairs = isource_pairs([node0, node1], value);
                out.extend_from_slice(pairs.as_slice());
            });
    }
}

impl ISourcePwlFamily {
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::ISourcePwlBundle) {
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.points.push(element.points().to_vec());
        self.names.push(element.name());
    }

    pub(crate) fn time_variant_pairs(
        &self,
        time: Option<&Numeric>,
        out: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.points)
            .for_each(|(&nodes, points)| {
                let [node0, node1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let value = crate::models::isource_pwl::reactive::pwl_value(points, time);
                out.extend_from_slice(isource_pairs([node0, node1], value).as_slice());
            });
    }
}

impl ISourceStepFamily {
    /// Appends one source from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::ISourceStepBundle) {
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.parameters.push([
            element.initial_value(),
            element.final_value(),
            element.delay_time(),
        ]);
        self.names.push(element.name());
    }

    /// Appends the time-variant pairs of every source to `out`: the
    /// waveform value at `time` (the initial value without one) injected at
    /// the nodes.
    pub(crate) fn time_variant_pairs(
        &self,
        time: Option<&Numeric>,
        out: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.parameters)
            .for_each(|(&nodes, parameters)| {
                let [node0, node1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let [initial_value, final_value, delay_time] = *parameters;
                let value = step_current_value(initial_value, final_value, delay_time, time);
                let pairs = isource_pairs([node0, node1], value);
                out.extend_from_slice(pairs.as_slice());
            });
    }
}

impl ISourceSinFamily {
    /// Appends one source from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::ISourceSinBundle) {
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

    /// Appends the AC pairs of every source to `out`: the AC excitation (or
    /// the amplitude/phase phasor) injected at the nodes.
    pub(crate) fn ac_pairs(&self, out: &mut Vec<(usize, ComplexNumeric)>) {
        self.nodes
            .iter()
            .zip(&self.parameters)
            .zip(&self.ac_values)
            .for_each(|((&nodes, parameters), &ac_value)| {
                let [node0, node1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let [_, amplitude, _, phase] = *parameters;
                let pairs = isource_sin_ac_pairs([node0, node1], ac_value, amplitude, phase);
                out.extend_from_slice(pairs.as_slice());
            });
    }

    /// Appends the time-variant pairs of every source to `out`: the
    /// waveform value at `time` (the DC offset without one) injected at the
    /// nodes.
    pub(crate) fn time_variant_pairs(
        &self,
        time: Option<&Numeric>,
        out: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.parameters)
            .for_each(|(&nodes, parameters)| {
                let [node0, node1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let [dc_offset, amplitude, frequency, phase] = *parameters;
                let value = sine_current_value(dc_offset, amplitude, frequency, phase, time);
                let pairs = isource_pairs([node0, node1], value);
                out.extend_from_slice(pairs.as_slice());
            });
    }
}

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

impl VSourcePulseFamily {
    /// Appends one source from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::VSourcePulseBundle) {
        self.branch.push(Some(node_ref(element.branch_idx())));
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.parameters.push([
            element.initial_value(),
            element.pulsed_value(),
            element.delay_time(),
            element.rise_time(),
            element.fall_time(),
            element.pulse_width(),
            element.period(),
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
    /// waveform value at `time` (the initial value without one) on the
    /// branch row.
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
                out.push((branch_idx, pulse_value(*parameters, time)));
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

impl VSourcePwlFamily {
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::VSourcePwlBundle) {
        self.branch.push(Some(node_ref(element.branch_idx())));
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.points.push(element.points().to_vec());
        self.names.push(element.name());
        self.ac_values.push(None);
    }

    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.branch
            .iter()
            .zip(&self.nodes)
            .for_each(|(&branch, &nodes)| {
                let b = branch_index(branch);
                let [n0, n1] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                out.extend_from_slice(vsource_branch_triples(b, n0, n1).as_slice());
            });
    }

    pub(crate) fn time_variant_pairs(
        &self,
        time: Option<&Numeric>,
        out: &mut Vec<(usize, Numeric)>,
    ) {
        self.branch
            .iter()
            .zip(&self.points)
            .for_each(|(&branch, points)| {
                let value = crate::models::vsource_pwl::reactive::pwl_value(points, time);
                out.push((branch_index(branch), value));
            });
    }

    #[rustfmt::skip]
    pub(crate) fn ac_pairs(&self, out: &mut Vec<(usize, ComplexNumeric)>) {
        self.branch.iter().zip(&self.ac_values).filter_map(|(&branch, &ac_value)| ac_value.map(|ac| (branch, ac))).for_each(|(branch, ac)| {
            out.push((branch_index(branch), ComplexNumeric::new(ac, Numeric::zero())));
        });
    }
}

impl VSourceStepFamily {
    /// Appends one source from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::VSourceStepBundle) {
        self.branch.push(Some(node_ref(element.branch_idx())));
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.parameters.push([
            element.initial_value(),
            element.final_value(),
            element.step_time(),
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
    /// waveform value at `time` (the initial value without one) on the
    /// branch row.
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
                let [initial_value, final_value, step_time] = *parameters;
                let value = step_value(initial_value, final_value, step_time, time);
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
