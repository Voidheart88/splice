use super::super::super::*;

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
