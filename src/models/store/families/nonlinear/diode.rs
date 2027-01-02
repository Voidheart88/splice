use super::super::super::*;

impl DiodeFamily {
    /// Appends one diode from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::DiodeBundle) {
        self.nodes
            .push([element.a_idx().map(node_ref), element.c_idx().map(node_ref)]);
        self.options.push(element.options().clone());
        self.names.push(element.name());
        self.model_names.push(element.model_name().cloned());
        self.ac_mode.push(None);
    }

    /// Adds each diode's initial-guess contribution to `acc`: half the diode
    /// guess on the anode and its negation on the cathode (a fully grounded
    /// diode contributes nothing; a single grounded terminal takes the full
    /// guess).
    pub(crate) fn guess_contribution(&self, acc: &mut [Numeric]) {
        let half = DIO_GUESS / (Numeric::one() + Numeric::one());
        self.nodes
            .iter()
            .for_each(|&nodes| Self::guess_one(nodes, half, acc));
    }

    /// One diode's guess contribution to `acc`.
    pub(in crate::models::store) fn guess_one(
        nodes: [NodeRef; 2],
        half: Numeric,
        acc: &mut [Numeric],
    ) {
        let a = nodes[0].map(|n| n.get() as usize - 1);
        let c = nodes[1].map(|n| n.get() as usize - 1);
        match (a, c) {
            (None, Some(c_idx)) => acc[c_idx] += -half,
            (Some(a_idx), None) => acc[a_idx] += DIO_GUESS,
            (Some(a_idx), Some(c_idx)) => {
                acc[a_idx] += half;
                acc[c_idx] += -half;
            }
            _ => {}
        }
    }

    /// Appends the Newton stamps of every diode to the flat buffers: one
    /// evaluation per device (Shockley + recombination + breakdown + the
    /// junction-capacitance companion outside DC).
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
                let a = nodes[0].map(|node| node.get() as usize - 1);
                let c = nodes[1].map(|node| node.get() as usize - 1);
                let stamps = diode_nonlinear_stamps(a, c, options, x_vec, vt, coeffs, previous);
                triplets.extend_from_slice(stamps.0.as_slice());
                pairs.extend_from_slice(stamps.1.as_slice());
            });
    }

    /// Appends the frequency-independent AC conductance stamps of every
    /// linearized diode to `out`.
    pub(crate) fn ac_constant_triplets(&self, out: &mut Vec<(usize, usize, ComplexNumeric)>) {
        self.nodes
            .iter()
            .zip(&self.ac_mode)
            .filter_map(|(&nodes, ac_mode)| ac_mode.as_ref().map(|params| (nodes, params)))
            .for_each(|(nodes, params)| {
                let a = nodes[0].map(|node| node.get() as usize - 1);
                let c = nodes[1].map(|node| node.get() as usize - 1);
                let y = ComplexNumeric::new(params.g, Numeric::zero());
                let triplets = diode_ac_admittance_triplets(a, c, y);
                out.extend_from_slice(triplets.as_slice());
            });
    }

    /// Appends the frequency-dependent AC susceptance stamps (`jωC`) of
    /// every linearized diode to `out`.
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        let omega = Numeric::from(2.0) * Numeric::PI() * freq;
        self.nodes
            .iter()
            .zip(&self.ac_mode)
            .filter_map(|(&nodes, ac_mode)| ac_mode.as_ref().map(|params| (nodes, params)))
            .for_each(|(nodes, params)| {
                let a = nodes[0].map(|node| node.get() as usize - 1);
                let c = nodes[1].map(|node| node.get() as usize - 1);
                let y = ComplexNumeric::new(Numeric::zero(), omega * params.c);
                let triplets = diode_ac_admittance_triplets(a, c, y);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}
