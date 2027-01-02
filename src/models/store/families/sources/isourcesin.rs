use super::super::super::*;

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
