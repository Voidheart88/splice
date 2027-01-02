use super::super::*;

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

impl CswFamily {
    /// Appends one switch from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::CswBundle) {
        self.nodes.push([
            element.n1_idx().map(node_ref),
            element.n2_idx().map(node_ref),
            element.control_branch_idx.map(node_ref),
        ]);
        self.options.push(element.options.clone());
        self.names.push(element.name());
        self.model_names.push(element.model_name.clone());
        self.control_vsources.push(element.control_vsource.clone());
        self.ac_mode.push(None);
    }

    /// Resolves every switch's control branch index from the controlling
    /// voltage source's branch variable - the store-side twin of the
    /// bundle setup (preparation dual-writes both). `branch_indices` maps
    /// variable names to MNA indices.
    pub(in crate::models::store) fn resolve_control_branches(
        &mut self,
        branch_indices: &HashMap<Arc<str>, usize>,
    ) {
        self.control_vsources
            .iter()
            .zip(&mut self.nodes)
            .for_each(|(source, nodes)| {
                nodes[2] = control_branch_index(source.as_ref(), branch_indices).map(node_ref);
            });
    }

    /// Appends the Newton stamps of every switch to the flat buffers: one
    /// evaluation per device (the control-current conductance law).
    pub(crate) fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.options)
            .for_each(|(&nodes, options)| {
                // (node1, node2, control_branch) variable indices.
                let [n1, n2, control] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let stamps = csw_stamps(options, [n1, n2], control, x_vec);
                triplets.extend_from_slice(stamps.0.as_slice());
                pairs.extend_from_slice(stamps.1.as_slice());
            });
    }

    /// Appends the frequency-independent AC conductance stamps of every
    /// switch to `out`; an unlinearized switch falls back to its
    /// zero-control conductance, mirroring the bundle's AC mode fallback.
    pub(crate) fn ac_constant_triplets(&self, out: &mut Vec<(usize, usize, ComplexNumeric)>) {
        self.nodes
            .iter()
            .zip(&self.options)
            .zip(&self.ac_mode)
            .for_each(|((&nodes, options), ac_mode)| {
                // (node1, node2) variable indices.
                let [n1, n2, _] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let fallback = switch_conductance(options, Numeric::zero());
                let g = ac_mode.as_ref().map_or(fallback, |g| *g);
                let triplets = switch_conductance_triples([n1, n2], g);
                push_complex_triplets(out, triplets.as_slice());
            });
    }
}

impl SwFamily {
    /// Appends one switch from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::SwBundle) {
        self.nodes.push([
            element.n1_idx().map(node_ref),
            element.n2_idx().map(node_ref),
            element.cp_idx().map(node_ref),
            element.cn_idx().map(node_ref),
        ]);
        self.options.push(element.options.clone());
        self.names.push(element.name());
        self.model_names.push(element.model_name.clone());
        self.ac_mode.push(None);
    }

    /// Appends the Newton stamps of every switch to the flat buffers: one
    /// evaluation per device (the control-voltage conductance law).
    pub(crate) fn nonlinear_stamps(
        &self,
        x_vec: &[Numeric],
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.options)
            .for_each(|(&nodes, options)| {
                // (node1, node2, ctrl_p, ctrl_n) variable indices.
                let [n1, n2, cp, cn] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let stamps = sw_stamps(options, [n1, n2], [cp, cn], x_vec);
                triplets.extend_from_slice(stamps.0.as_slice());
                pairs.extend_from_slice(stamps.1.as_slice());
            });
    }

    /// Appends the frequency-independent AC conductance stamps of every
    /// switch to `out`; an unlinearized switch falls back to its
    /// zero-control conductance, mirroring the bundle's AC mode fallback.
    pub(crate) fn ac_constant_triplets(&self, out: &mut Vec<(usize, usize, ComplexNumeric)>) {
        self.nodes
            .iter()
            .zip(&self.options)
            .zip(&self.ac_mode)
            .for_each(|((&nodes, options), ac_mode)| {
                // (node1, node2) variable indices.
                let [n1, n2, _, _] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let fallback = switch_conductance(options, Numeric::zero());
                let g = ac_mode.as_ref().map_or(fallback, |g| *g);
                let triplets = switch_conductance_triples([n1, n2], g);
                push_complex_triplets(out, triplets.as_slice());
            });
    }
}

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
