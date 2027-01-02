use super::super::super::*;

impl Bjt0Family {
    /// Appends one BJT from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::Bjt0Bundle) {
        self.nodes.push([
            element.b_idx().map(node_ref),
            element.c_idx().map(node_ref),
            element.e_idx().map(node_ref),
        ]);
        self.options.push(element.options().clone());
        self.names.push(element.name());
        self.model_names.push(element.model_name().cloned());
        self.ac_mode.push(None);
    }

    /// Adds each BJT's initial-guess contribution to `acc`: the diode guess
    /// on the base when the emitter is present or grounded, else its negation
    /// on the emitter (base grounded). The collector never contributes.
    pub(crate) fn guess_contribution(&self, acc: &mut [Numeric]) {
        self.nodes.iter().for_each(|&nodes| {
            let b = nodes[0].map(|n| n.get() as usize - 1);
            let e = nodes[2].map(|n| n.get() as usize - 1);
            match (b, e) {
                (Some(b_idx), _) => acc[b_idx] += DIO_GUESS,
                (None, Some(e_idx)) => acc[e_idx] += -DIO_GUESS,
                _ => {}
            }
        });
    }

    /// Appends the Newton stamps of every BJT to the flat buffers: one
    /// evaluation per device (the Ebers-Moll junctions, the leakage diodes
    /// and, outside DC, the stated junction capacitances' companions).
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
            .for_each(|(&nodes, options)| {
                // (base, collector, emitter) variable indices.
                let terminals = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let stamps = bjt0_stamps(options, terminals, x_vec, vt, coeffs, previous);
                triplets.extend_from_slice(stamps.0.as_slice());
                pairs.extend_from_slice(stamps.1.as_slice());
            });
    }

    /// Appends the frequency-independent AC stamps (the hybrid-π
    /// conductances) of every linearized BJT to `out`.
    pub(crate) fn ac_constant_triplets(&self, out: &mut Vec<(usize, usize, ComplexNumeric)>) {
        self.nodes
            .iter()
            .zip(&self.ac_mode)
            .filter_map(|(&nodes, ac_mode)| ac_mode.as_ref().map(|params| (nodes, params)))
            .for_each(|(nodes, params)| {
                // (base, collector, emitter) variable indices.
                let [b, c, e] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = hybrid_pi_triples(b, c, e, params);
                push_complex_triplets(out, triplets.as_slice());
            });
    }

    /// Appends the frequency-dependent AC susceptance stamps (`jωC` of the
    /// junction capacitances) of every linearized BJT to `out`.
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.ac_mode)
            .filter_map(|(&nodes, ac_mode)| ac_mode.as_ref().map(|params| (nodes, params)))
            .for_each(|(nodes, params)| {
                // (base, collector, emitter) variable indices.
                let [b, c, e] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = bjt0_ac_reactive_triplets(b, c, e, params, freq);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}
