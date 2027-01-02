use super::super::super::*;

impl Jfet0Family {
    /// Appends one JFET from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::Jfet0Bundle) {
        self.nodes.push([
            element.d_idx().map(node_ref),
            element.g_idx().map(node_ref),
            element.s_idx().map(node_ref),
        ]);
        self.options.push(element.options.clone());
        self.channels.push(element.channel);
        self.names.push(element.name());
        self.model_names.push(element.model_name.clone());
        self.ac_mode.push(None);
        let reactive_free = jfet0_reactive_free(&element.options);
        self.reactive_free.push(reactive_free);
        self.all_reactive_free = self.all_reactive_free && reactive_free;
    }

    /// Recomputes the reactive-free flags - the model resolution replaced
    /// the options, and the flags derive from the final parameters.
    pub(in crate::models::store) fn refresh_reactive_free(&mut self) {
        self.reactive_free = self.options.iter().map(jfet0_reactive_free).collect();
        self.all_reactive_free = self.reactive_free.iter().all(|&free| free);
    }

    /// Appends the Newton stamps of every JFET to the flat buffers: one
    /// evaluation per device (the Shichman-Hodges channel, the gate
    /// junction diodes and, outside DC, the stated gate capacitances'
    /// companions).
    pub(crate) fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        vt: Numeric,
        coeffs: &CompanionCoeffs,
        previous: &[Numeric],
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.options)
            .zip(&self.channels)
            .for_each(|((&nodes, options), &channel)| {
                // (drain, gate, source) variable indices.
                let terminals = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let stamps = jfet_stamps(options, channel, terminals, x_vec, vt, coeffs, previous);
                triplets.extend_from_slice(stamps.0.as_slice());
                pairs.extend_from_slice(stamps.1.as_slice());
            });
    }

    /// Appends the frequency-independent AC stamps (channel transconductance
    /// and gate junctions) of every JFET to `out`; an unlinearized device
    /// stamps its unbiased default, mirroring the bundle's AC mode fallback.
    pub(crate) fn ac_constant_triplets(&self, out: &mut Vec<(usize, usize, ComplexNumeric)>) {
        let default = JFETACParams::default();
        self.nodes
            .iter()
            .zip(&self.ac_mode)
            .for_each(|(&nodes, ac_mode)| {
                // (drain, gate, source) variable indices.
                let [d, g, s] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let params = ac_mode.as_ref().map_or(&default, |params| params);
                let triplets = jfet0_ac_triples(d, g, s, params);
                out.extend_from_slice(triplets.as_slice());
            });
    }

    /// Appends the frequency-dependent AC susceptance stamps (`jωC` of the
    /// gate junctions) of every JFET to `out`. A reactive-free family skips
    /// outright, and a mixed family skips its reactive-free devices: with
    /// no gate capacitance stated the susceptances are exactly zero, so the
    /// stamped entries are dead compute (compute-savings plan O1).
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        if self.all_reactive_free {
            return;
        }
        let default = JFETACParams::default();
        let devices = self
            .nodes
            .iter()
            .zip(&self.ac_mode)
            .zip(&self.reactive_free)
            .filter(|&((_, _), &reactive_free)| !reactive_free);
        devices.for_each(|((&nodes, ac_mode), _)| {
            // (drain, gate, source) variable indices.
            let [d, g, s] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
            let params = ac_mode.as_ref().map_or(&default, |params| params);
            let triplets = jfet0_ac_reactive_triplets(d, g, s, params, freq);
            out.extend_from_slice(triplets.as_slice());
        });
    }
}
