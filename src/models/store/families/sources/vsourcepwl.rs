use super::super::super::*;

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
