use super::super::super::*;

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
