use super::super::*;

impl IntegratorFamily {
    /// Appends one block from its bundle.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::IntegratorBundle) {
        self.nodes.push([
            element.input_idx().map(node_ref),
            element.output_idx().map(node_ref),
        ]);
        self.gains.push(element.gain());
        self.names.push(element.name());
    }

    /// Appends the BDF companion triplets of every block to `out`.
    pub(crate) fn time_variant_triplets(
        &self,
        coeffs: &CompanionCoeffs,
        out: &mut Vec<(usize, usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.gains)
            .for_each(|(&nodes, &gain)| {
                let [input, output] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = integrator_triples(input, output, gain, coeffs);
                out.extend_from_slice(triplets.as_slice());
            });
    }

    /// Appends the frequency-dependent AC stamps (`H(jω) = gain/(jω)`) of
    /// every integrator to `out`.
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.gains)
            .for_each(|(&nodes, &gain)| {
                let [input, output] = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = integrator_ac_triples(input, output, gain, freq);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

impl CoupledInductorsFamily {
    /// Appends one K element from its bundle, copying its current state.
    pub(in crate::models::store) fn push(
        &mut self,
        element: &crate::models::CoupledInductorsBundle,
    ) {
        self.nodes
            .push(element.node_indices().map(|idx| idx.map(node_ref)));
        self.inductances.push(element.inductances());
        self.inductor1.push(element.inductor1());
        self.inductor2.push(element.inductor2());
        self.coupling_factor.push(element.coupling_factor());
        self.names.push(element.name());
        let (v1, v2) = element.previous_voltages();
        self.previous_voltage1.push(v1);
        self.previous_voltage2.push(v2);
        self.current_history1
            .push(element.current_history1().to_vec());
        self.current_history2
            .push(element.current_history2().to_vec());
    }

    /// Resolves every K element against the store's inductor map - the
    /// store-side twin of the bundle setup (preparation dual-writes both;
    /// the shared validation core keeps the paths identical). Returns the
    /// validation errors and the names of the inductors owned by a valid
    /// coupling (the caller marks them in the inductor family).
    pub(in crate::models::store) fn resolve_against(
        &mut self,
        inductor_map: &InductorRefMap,
    ) -> (Vec<String>, Vec<Arc<str>>) {
        resolve_coupled_against(
            &self.names,
            &self.inductor1,
            &self.inductor2,
            &self.coupling_factor,
            &mut self.nodes,
            &mut self.inductances,
            inductor_map,
        )
    }

    /// Records the previous terminal voltages at `device` - the dual-write
    /// twin of the bundle's `update_previous_voltages`.
    pub(crate) fn update_state_voltages(
        &mut self,
        device: usize,
        voltage1: Numeric,
        voltage2: Numeric,
    ) {
        self.previous_voltage1[device] = voltage1;
        self.previous_voltage2[device] = voltage2;
    }

    /// Records the branch currents at `device` for the next timestep - the
    /// dual-write twin of the bundle's `update_previous_currents` (the
    /// bundle's previous-current copies are not mirrored; the histories
    /// carry them).
    pub(crate) fn update_state_currents(
        &mut self,
        device: usize,
        current1: Numeric,
        current2: Numeric,
    ) {
        self.current_history1[device].insert(0, current1);
        self.current_history1[device].truncate(COMPANION_MAX_ORDER);
        self.current_history2[device].insert(0, current2);
        self.current_history2[device].truncate(COMPANION_MAX_ORDER);
    }

    /// Appends the time-variant companion stamps of every K element to the
    /// flat buffers: one evaluation per device at the given coefficients.
    pub(crate) fn time_variant_stamps(
        &self,
        coeffs: &CompanionCoeffs,
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.inductances)
            .zip(&self.previous_voltage1)
            .zip(&self.previous_voltage2)
            .zip(&self.current_history1)
            .zip(&self.current_history2)
            .for_each(|item| {
                let (((((nodes, inductances), &v1), &v2), h1), h2) = item;
                // (node0_idx1, node1_idx1, node0_idx2, node1_idx2).
                let idxs = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let (i1, i2) = coupled_history_currents(*inductances, h1, h2, v1, v2, coeffs);
                let entries = coupled_stamp_entries(idxs, *inductances, coeffs);
                triplets.extend_from_slice(entries.as_slice());
                let history = coupled_history_pairs(idxs, i1, i2);
                pairs.extend_from_slice(history.as_slice());
            });
    }

    /// Appends the frequency-dependent AC admittance stamps of every coupled
    /// inductor to `out`.
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.inductances)
            .for_each(|(&nodes, &inductances)| {
                let idxs = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = coupled_ac_triples(idxs, inductances, freq);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

impl InductorFamily {
    pub(in crate::models::store) fn has_named(&self, name: &str) -> bool {
        self.names
            .iter()
            .any(|n| n.as_ref().eq_ignore_ascii_case(name))
    }

    /// Appends one inductor from its bundle, copying its current state.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::InductorBundle) {
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.values.push(element.value);
        self.coupled.push(element.coupled);
        self.names.push(element.name());
        self.previous_currents.push(element.previous_current);
        self.previous_voltages.push(element.previous_voltage);
        self.current_histories
            .push(element.current_history().to_vec());
    }

    /// The store-side inductor map for the coupled-inductor setup: element
    /// names to node references and inductance.
    pub(in crate::models::store) fn inductor_map(&self) -> InductorRefMap {
        self.names
            .iter()
            .zip(&self.nodes)
            .zip(&self.values)
            .map(|((name, nodes), value)| (name.clone(), (nodes[0], nodes[1], *value)))
            .collect()
    }

    /// Marks the inductors owned by a valid coupling (they stamp through
    /// their K element only) - the store-side twin of the bundle setup's
    /// owned pass.
    pub(in crate::models::store) fn mark_owned(&mut self, owned: &[Arc<str>]) {
        self.coupled = self
            .names
            .iter()
            .map(|name| owned.iter().any(|owned_name| owned_name == name))
            .collect();
    }

    /// Records the solved state at `device` for the next timestep - the
    /// dual-write twin of the bundle's `set_previous_voltage` +
    /// `update_previous_current`.
    pub(crate) fn update_state(&mut self, device: usize, voltage: Numeric, current: Numeric) {
        self.previous_voltages[device] = voltage;
        self.previous_currents[device] = current;
        self.current_histories[device].insert(0, current);
        self.current_histories[device].truncate(COMPANION_MAX_ORDER);
    }

    /// Appends the time-variant companion stamps of every inductor to the
    /// flat buffers: one evaluation per device at the given coefficients.
    pub(crate) fn time_variant_stamps(
        &self,
        coeffs: &CompanionCoeffs,
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.values)
            .zip(&self.coupled)
            .zip(&self.previous_voltages)
            .zip(&self.current_histories)
            .for_each(|item| {
                let ((((&nodes, &value), &coupled), &previous_voltage), history) = item;
                let idxs = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let t = inductor_triples(idxs, value, coupled, coeffs);
                let p = inductor_pairs(idxs, value, coupled, history, previous_voltage, coeffs);
                triplets.extend_from_slice(t.as_slice());
                pairs.extend_from_slice(p.as_slice());
            });
    }

    /// Appends the frequency-dependent AC admittance stamps (`-j/(ωL)`) of
    /// every uncoupled inductor to `out`.
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.values)
            .zip(&self.coupled)
            .for_each(|((&nodes, &value), &coupled)| {
                let idxs = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = inductor_ac_triples(idxs, value, coupled, freq);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}

impl CapacitorFamily {
    /// Appends one capacitor from its bundle, copying its current state.
    pub(in crate::models::store) fn push(&mut self, element: &crate::models::CapacitorBundle) {
        self.nodes.push([
            element.node0_idx().map(node_ref),
            element.node1_idx().map(node_ref),
        ]);
        self.values.push(element.value);
        self.names.push(element.name());
        self.previous_currents.push(element.previous_current);
        self.voltage_histories
            .push(element.voltage_history().to_vec());
    }

    /// Records the solved state at `device` for the next timestep - the
    /// dual-write twin of the bundle's `update_state`.
    pub(crate) fn update_state(&mut self, device: usize, voltage: Numeric, current: Numeric) {
        self.previous_currents[device] = current;
        self.voltage_histories[device].insert(0, voltage);
        self.voltage_histories[device].truncate(COMPANION_MAX_ORDER);
    }

    /// Appends the time-variant companion stamps of every capacitor to the
    /// flat buffers: one evaluation per device at the given coefficients.
    pub(crate) fn time_variant_stamps(
        &self,
        coeffs: &CompanionCoeffs,
        triplets: &mut Vec<(usize, usize, Numeric)>,
        pairs: &mut Vec<(usize, Numeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.values)
            .zip(&self.previous_currents)
            .zip(&self.voltage_histories)
            .for_each(|(((&nodes, &value), &previous_current), history)| {
                let idxs = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let t = capacitor_triples(idxs, value, coeffs);
                let p = capacitor_pairs(idxs, value, history, previous_current, coeffs);
                triplets.extend_from_slice(t.as_slice());
                pairs.extend_from_slice(p.as_slice());
            });
    }

    /// Appends the frequency-dependent AC admittance stamps (`jωC`) of
    /// every capacitor to `out`.
    pub(crate) fn ac_reactive_triplets(
        &self,
        freq: Numeric,
        out: &mut Vec<(usize, usize, ComplexNumeric)>,
    ) {
        self.nodes
            .iter()
            .zip(&self.values)
            .for_each(|(&nodes, &value)| {
                let idxs = nodes.map(|node| node.map(|n| n.get() as usize - 1));
                let triplets = capacitor_ac_triples(idxs, value, freq);
                out.extend_from_slice(triplets.as_slice());
            });
    }
}
