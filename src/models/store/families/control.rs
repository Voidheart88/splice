use super::super::*;

impl CCVSFamily {
    /// Appends one source from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::CCVSBundle) {
        self.branch.push(Some(node_ref(element.branch_idx())));
        self.nodes.push([
            element.positive().map(|v| v.idx()).map(node_ref),
            element.negative().map(|v| v.idx()).map(node_ref),
            element.controlling_branch().map(|v| v.idx()).map(node_ref),
        ]);
        self.gains.push(element.options().gain);
        self.names.push(element.name());
    }

    /// Appends the constant triplets of every source to `out`.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.branch
            .iter()
            .zip(&self.nodes)
            .zip(&self.gains)
            .for_each(|((&branch, &nodes), &gain)| {
                let branch_ref = branch.map(|node| node.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                let [pos, neg, ctrl] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = ccvs_triples(branch_idx, pos, neg, ctrl, gain);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

impl CCCSFamily {
    /// Appends one source from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::CCCSBundle) {
        self.nodes.push([
            element.positive().map(|v| v.idx()).map(node_ref),
            element.negative().map(|v| v.idx()).map(node_ref),
            element.controlling_branch().map(|v| v.idx()).map(node_ref),
        ]);
        self.gains.push(element.options().gain);
        self.names.push(element.name());
    }

    /// Appends the constant triplets of every source to `out`.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.nodes
            .iter()
            .zip(&self.gains)
            .for_each(|(&nodes, &gain)| {
                let [pos, neg, ctrl] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = cccs_triples(pos, neg, ctrl, gain);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

impl VCCSFamily {
    /// Appends one source from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::VCCSBundle) {
        let (positive, negative, ctrl_pos, ctrl_neg) = element.node_indices();
        self.nodes.push([
            positive.map(node_ref),
            negative.map(node_ref),
            ctrl_pos.map(node_ref),
            ctrl_neg.map(node_ref),
        ]);
        self.transconductances
            .push(element.options().transconductance);
        self.names.push(element.name());
    }

    /// Appends the constant triplets of every source to `out`.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.nodes
            .iter()
            .zip(&self.transconductances)
            .for_each(|(&nodes, &gm)| {
                let [pos, neg, cp, cn] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = vccs_triples(pos, neg, cp, cn, gm);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

impl VCVSFamily {
    /// Appends one source from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::VCVSBundle) {
        self.branch.push(Some(node_ref(element.branch_idx())));
        let (positive, negative, ctrl_pos, ctrl_neg) = element.node_indices();
        self.nodes.push([
            positive.map(node_ref),
            negative.map(node_ref),
            ctrl_pos.map(node_ref),
            ctrl_neg.map(node_ref),
        ]);
        self.gains.push(element.options().gain);
        self.names.push(element.name());
    }

    /// Appends the constant triplets of every source to `out`.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.branch
            .iter()
            .zip(&self.nodes)
            .zip(&self.gains)
            .for_each(|((&branch, &nodes), &gain)| {
                let branch_ref = branch.map(|node| node.get() as usize - 1);
                let branch_idx = branch_ref.expect("branch variable is always present");
                let [pos, neg, cp, cn] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = vcvs_triples(branch_idx, pos, neg, cp, cn, gain);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

impl SummerFamily {
    /// Appends one block from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::SummerBundle) {
        self.output.push(element.output_idx().map(node_ref));
        self.inputs.push(
            element
                .input_indices()
                .into_iter()
                .zip(element.gains().iter())
                .map(|(idx, &gain)| (Some(node_ref(idx)), gain))
                .collect(),
        );
        self.names.push(element.name());
    }

    /// The `(node index, gain)` pairs of one block's inputs - the inputs
    /// are always connected; the filter keeps the shape total.
    pub(in crate::models::store) fn input_pairs(
        inputs: &[(NodeRef, Numeric)],
    ) -> Vec<(usize, Numeric)> {
        inputs
            .iter()
            .map(|&(node, gain)| (node.map(|n| n.get() as usize - 1), gain))
            .filter_map(|(node, gain)| Some((node?, gain)))
            .collect()
    }

    /// Appends the constant triplets of every block to `out`.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.output
            .iter()
            .zip(&self.inputs)
            .for_each(|(&output, inputs)| {
                let output_idx = output.map(|node| node.get() as usize - 1);
                let idx_inputs = Self::input_pairs(inputs);
                let triplets = summer_triples(output_idx, &idx_inputs);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

impl GainFamily {
    /// Appends one block from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::GainBundle) {
        self.nodes.push([
            element.input_idx().map(node_ref),
            element.output_idx().map(node_ref),
        ]);
        self.values.push(element.value());
        self.names.push(element.name());
    }

    /// Appends the constant triplets of every block to `out`.
    pub(crate) fn constant_triplets(&self, out: &mut Vec<(usize, usize, Numeric)>) {
        self.nodes
            .iter()
            .zip(&self.values)
            .for_each(|(&nodes, &value)| {
                let [input, output] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = gain_triples(input, output, value);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}
