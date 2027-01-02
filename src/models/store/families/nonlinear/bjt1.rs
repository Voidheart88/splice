use super::super::super::*;

impl Bjt1Family {
    /// Appends one BJT from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::Bjt1Bundle) {
        self.nodes.push([
            element.b_idx().map(node_ref),
            element.c_idx().map(node_ref),
            element.e_idx().map(node_ref),
        ]);
        self.options.push(element.options().clone());
        self.names.push(element.name());
        self.model_names.push(element.model_name().cloned());
        self.ac_mode.push(None);
        let reactive_free = bjt1_reactive_free(element.options());
        self.reactive_free.push(reactive_free);
        self.all_reactive_free = self.all_reactive_free && reactive_free;
        self.excess_phase_state.push([0.0; 3]);
    }

    pub(in crate::models::store) fn refresh_reactive_flags(&mut self) {
        self.reactive_free = self.options.iter().map(bjt1_reactive_free).collect();
        self.all_reactive_free = self.reactive_free.iter().all(|v| *v);
    }

    /// Commit TRAN excess-phase runtime state after an accepted timestep.
    pub(crate) fn commit_excess_phase(&mut self, x_vec: &[Numeric], vt: Numeric, dt: Numeric) {
        self.nodes
            .iter()
            .zip(&self.options)
            .zip(self.excess_phase_state.iter_mut())
            .for_each(|((&nodes, options), state)| {
                let terminals = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let commit = crate::models::bjt::bjt1::nonlinear::commit_excess_phase;
                commit(options, terminals, x_vec, vt, dt, state);
            });
    }

    /// Appends the Newton stamps of every BJT to the flat buffers: one
    /// evaluation per device (the Gummel-Poon transport core, the leakage
    /// diodes and, outside DC, the stated junction capacitances'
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
            .zip(self.excess_phase_state.iter())
            .for_each(|((&nodes, options), ep_state)| {
                let terms = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let stamps = bjt1_stamps(options, terms, x_vec, vt, coeffs, previous, ep_state);
                triplets.extend_from_slice(stamps.0.as_slice());
                pairs.extend_from_slice(stamps.1.as_slice());
            });
    }

    /// Appends the frequency-independent AC stamps (the hybrid-π
    /// conductances) of every resistance-free linearized BJT to `out`.
    /// Resistive devices stamp their full condensed real+reactive admittance
    /// per frequency in [`Self::ac_reactive_triplets`].
    pub(crate) fn ac_constant_triplets(&self, out: &mut Vec<(usize, usize, ComplexNumeric)>) {
        self.nodes
            .iter()
            .zip(&self.ac_mode)
            .for_each(|(&nodes, ac_mode)| {
                push_bjt1_ac_constant_triplets(nodes, ac_mode.as_ref(), out);
            });
    }

    /// Appends the frequency-dependent AC admittance of every linearized BJT
    /// to `out`: reactive susceptances (`jωC`) for resistance-free devices,
    /// or the full condensed `(I + Y_int·R_t)⁻¹·Y_int` for resistive ones.
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        if self.all_reactive_free
            && self
                .ac_mode
                .iter()
                .flatten()
                .all(|mode| !mode.has_resistances())
        {
            return;
        }
        self.nodes
            .iter()
            .zip(&self.ac_mode)
            .zip(&self.reactive_free)
            .for_each(|((&nodes, ac_mode), &reactive_free)| {
                push_bjt1_ac_triplets(nodes, ac_mode.as_ref(), reactive_free, freq, out);
            });
    }
}
