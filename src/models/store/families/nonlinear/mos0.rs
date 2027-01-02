use super::super::super::*;

impl Mos0Family {
    /// Appends one MOSFET from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::Mos0Bundle) {
        self.nodes.push([
            element.g_idx().map(node_ref),
            element.d_idx().map(node_ref),
            element.s_idx().map(node_ref),
            element.b_idx().map(node_ref),
        ]);
        self.options.push(element.options().clone());
        self.names.push(element.name());
        self.model_names.push(element.model_name().cloned());
        self.ac_mode.push(None);
        let reactive_free = mos0_reactive_free(element.options());
        self.reactive_free.push(reactive_free);
        self.all_reactive_free = self.all_reactive_free && reactive_free;
    }

    /// Recomputes the reactive-free flags - the model resolution replaced
    /// the options, and the flags derive from the final parameters.
    pub(in crate::models::store) fn refresh_reactive_free(&mut self) {
        self.reactive_free = self.options.iter().map(mos0_reactive_free).collect();
        self.all_reactive_free = self.reactive_free.iter().all(|&free| free);
    }

    /// Appends the Newton stamps of every MOSFET to the flat buffers: one
    /// evaluation per device (the LEVEL-dependent channel plus the body
    /// junctions and the capacitance companions outside DC).
    pub(crate) fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        vt: Numeric,
        coeffs: &CompanionCoeffs,
        previous: &[Numeric],
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        let devices = self
            .nodes
            .iter()
            .zip(&self.options)
            .zip(&self.reactive_free);
        devices.for_each(|((&nodes, options), &reactive_free)| {
            // (gate, drain, source, bulk) variable indices.
            let terminals = nodes.map(|node| node.map(|n| n.get() as usize - 1));
            let stamps = mos_stamps(
                options,
                terminals,
                x_vec,
                vt,
                coeffs,
                previous,
                reactive_free,
            );
            triplets.extend_from_slice(stamps.0.as_slice());
            pairs.extend_from_slice(stamps.1.as_slice());
        });
    }

    /// Appends the frequency-independent AC stamps (gds, gm) of every
    /// MOSFET to `out`; an unlinearized device stamps its unbiased
    /// fallback, mirroring the bundle's AC mode fallback.
    pub(crate) fn ac_constant_triplets(&self, out: &mut Vec<(usize, usize, ComplexNumeric)>) {
        let fallback = MOSFETACParams {
            gm: 1e-6,
            gds: 1e-6,
            gmb: 1e-6,
            ..MOSFETACParams::default()
        };
        self.nodes
            .iter()
            .zip(&self.ac_mode)
            .for_each(|(&nodes, ac_mode)| {
                let [g, d, s, _] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let params = ac_mode.as_ref().map_or(&fallback, |params| params);
                let triplets = mos0_ac_triples(g, d, s, params);
                out.extend_from_slice(triplets.as_slice());
            });
    }

    /// Appends the frequency-dependent AC susceptance stamps (`jωC`) of
    /// every MOSFET to `out`. A reactive-free family skips outright, and a
    /// mixed family skips its reactive-free devices: with no capacitance
    /// parameter stated the susceptances are exactly zero, so the stamped
    /// entries are dead compute (compute-savings plan O1).
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        if self.all_reactive_free {
            return;
        }
        let default = MOSFETACParams::default();
        let devices = self
            .nodes
            .iter()
            .zip(&self.ac_mode)
            .zip(&self.reactive_free)
            .filter(|&((_, _), &reactive_free)| !reactive_free);
        devices.for_each(|((&nodes, ac_mode), _)| {
            let [g, d, s, b] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
            let params = ac_mode.as_ref().map_or(&default, |params| params);
            let triplets = mos0_ac_reactive_triplets(b, d, g, s, params, freq);
            out.extend_from_slice(triplets.as_slice());
        });
    }
}
