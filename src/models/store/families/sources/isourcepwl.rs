use super::super::super::*;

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
