use super::*;

impl super::Elements {
    /// The total device count across all families - the element count the
    /// MCP/network layer reports and the empty-netlist check guards.
    pub(crate) const fn len(&self) -> usize {
        self.resistors.nodes.len()
            + self.diodes.nodes.len()
            + self.mosfets.nodes.len()
            + self.bjt0s.nodes.len()
            + self.bjt1s.nodes.len()
            + self.jfets.nodes.len()
            + self.sws.nodes.len()
            + self.csws.nodes.len()
            + self.vsource_sins.nodes.len()
            + self.vsource_steps.nodes.len()
            + self.vsource_pulses.nodes.len()
            + self.vsource_pwls.nodes.len()
            + self.vsources.nodes.len()
            + self.isources.nodes.len()
            + self.isource_sins.nodes.len()
            + self.isource_steps.nodes.len()
            + self.isource_pulses.nodes.len()
            + self.isource_pwls.nodes.len()
            + self.gains.nodes.len()
            + self.summers.output.len()
            + self.vcvss.nodes.len()
            + self.vccss.nodes.len()
            + self.cccss.nodes.len()
            + self.ccvss.nodes.len()
            + self.capacitors.nodes.len()
            + self.inductors.nodes.len()
            + self.coupled_inductors.nodes.len()
            + self.integrators.nodes.len()
    }

    /// Whether the store holds no devices at all.
    pub(crate) const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether any solution-dependent (nonlinear) family holds a device -
    /// the store-side twin of the `Element::is_nonlinear` walk.
    pub(crate) const fn has_nonlinear(&self) -> bool {
        !self.diodes.nodes.is_empty()
            || !self.mosfets.nodes.is_empty()
            || !self.bjt0s.nodes.is_empty()
            || !self.bjt1s.nodes.is_empty()
            || !self.jfets.nodes.is_empty()
            || !self.sws.nodes.is_empty()
            || !self.csws.nodes.is_empty()
            || !self.thermal_resistors.nodes.is_empty()
    }

    /// Pushes every family's sparsity-pattern positions into `out`.
    ///
    /// Pushes every family's pattern positions into `out`. The `include_bjt1`
    /// switch is retained for callers that want the legacy real-only subset;
    /// both the real and the complex solver patterns include Bjt1. The
    /// per-family logic mirrors each bundle's `stamp_indices`; the
    /// equivalence test pins the store positions against the AoS multisets.
    fn push_patterns(&self, out: &mut Vec<(usize, usize)>, include_bjt1: bool) {
        self.deck
            .iter()
            .filter(|&&(family, _)| include_bjt1 || family != PatternFamily::Bjt1)
            .for_each(|&(family, idx)| self.push_entry(out, family, idx));
    }

    /// Emits the pattern positions of the element `(family, idx)` into `out`,
    /// in the same declaration order the bundle's `stamp_indices` uses. The
    /// per-family logic mirrors each bundle's `stamp_indices`; the ordered
    /// equivalence test pins the store positions against the AoS dispatch.
    fn push_entry(&self, out: &mut Vec<(usize, usize)>, family: PatternFamily, i: usize) {
        match family {
            PatternFamily::Resistor => {
                let [n0, n1] = self.resistors.nodes[i].map(node_index);
                push_two_node(out, n0, n1);
            }
            PatternFamily::ThermalResistor => {
                let [n0, n1] = self.thermal_resistors.nodes[i].map(node_index);
                let t = self.thermal_resistors.thermal[i].map(|n| n.get() as usize - 1);
                push_thermal_resistor_pattern(out, n0, n1, t);
            }
            PatternFamily::Diode => {
                let [a, c] = self.diodes.nodes[i].map(node_index);
                push_two_node(out, a, c);
            }
            PatternFamily::Capacitor => {
                let [n0, n1] = self.capacitors.nodes[i].map(node_index);
                push_two_node(out, n0, n1);
            }
            PatternFamily::Inductor => {
                let [n0, n1] = self.inductors.nodes[i].map(node_index);
                push_two_node(out, n0, n1);
            }
            PatternFamily::Jfet => {
                let terminals = self.jfets.nodes[i].map(node_index);
                push_terminal_pairs(out, &terminals);
            }
            PatternFamily::Mos => {
                // The store keeps MOS nodes as `[g, d, s, b]`, but the bundle's
                // `stamp_indices` declares its terminal pairs in `[d, g, s, b]`
                // order. The pattern must reproduce that exact order (the
                // ordered equivalence test pins it), so reorder here.
                let nodes = self.mosfets.nodes[i];
                let terminals = [nodes[1], nodes[0], nodes[2], nodes[3]].map(node_index);
                push_terminal_pairs(out, &terminals);
            }
            PatternFamily::Bjt0 => {
                let [b, c, e] = self.bjt0s.nodes[i].map(node_index);
                push_bjt0(out, b, c, e);
            }
            PatternFamily::Bjt1 => {
                let terminals = self.bjt1s.nodes[i].map(node_index);
                push_terminal_pairs(out, &terminals);
            }
            PatternFamily::Sw => {
                let [n1, n2, _, _] = self.sws.nodes[i].map(node_index);
                push_switch(out, n1, n2);
            }
            PatternFamily::Csw => {
                let [n1, n2, _] = self.csws.nodes[i].map(node_index);
                push_switch(out, n1, n2);
            }
            PatternFamily::VSource => {
                let branch_idx = branch_index(self.vsources.branch[i]);
                let [n0, n1] = self.vsources.nodes[i].map(node_index);
                push_vsource_branch(out, branch_idx, n0, n1);
            }
            PatternFamily::VSourceSin => {
                let branch_idx = branch_index(self.vsource_sins.branch[i]);
                let [n0, n1] = self.vsource_sins.nodes[i].map(node_index);
                push_vsource_branch(out, branch_idx, n0, n1);
            }
            PatternFamily::VSourceStep => {
                let branch_idx = branch_index(self.vsource_steps.branch[i]);
                let [n0, n1] = self.vsource_steps.nodes[i].map(node_index);
                push_vsource_branch(out, branch_idx, n0, n1);
            }
            PatternFamily::VSourcePulse => {
                let branch_idx = branch_index(self.vsource_pulses.branch[i]);
                let [n0, n1] = self.vsource_pulses.nodes[i].map(node_index);
                push_vsource_branch(out, branch_idx, n0, n1);
            }
            PatternFamily::VSourcePwl => {
                let branch_idx = branch_index(self.vsource_pwls.branch[i]);
                let [n0, n1] = self.vsource_pwls.nodes[i].map(node_index);
                push_vsource_branch(out, branch_idx, n0, n1);
            }
            PatternFamily::Vccs => {
                let [pos, neg, cp, cn] = self.vccss.nodes[i].map(node_index);
                push_vccs(out, pos, neg, cp, cn);
            }
            PatternFamily::Cccs => {
                let [pos, neg, ctrl] = self.cccss.nodes[i].map(node_index);
                push_cccs(out, pos, neg, ctrl);
            }
            PatternFamily::Vcvs => {
                let branch_idx = branch_index(self.vcvss.branch[i]);
                let [pos, neg, cp, cn] = self.vcvss.nodes[i].map(node_index);
                push_vcvs(out, branch_idx, pos, neg, cp, cn);
            }
            PatternFamily::Ccvs => {
                let branch_idx = branch_index(self.ccvss.branch[i]);
                let [pos, neg, ctrl] = self.ccvss.nodes[i].map(node_index);
                push_ccvs(out, branch_idx, pos, neg, ctrl);
            }
            PatternFamily::Gain => {
                let [input, output] = self.gains.nodes[i].map(node_index);
                push_gain(out, input, output);
            }
            PatternFamily::Summer => {
                let output = self.summers.output[i];
                let inputs = &self.summers.inputs[i];
                push_summer(out, output, inputs);
            }
            PatternFamily::Integrator => {
                let [input, output] = self.integrators.nodes[i].map(node_index);
                push_integrator(out, input, output);
            }
            PatternFamily::Coupled => {
                let idxs = self.coupled_inductors.nodes[i].map(node_index);
                let inductances = self.coupled_inductors.inductances[i];
                let entries = coupled_stamp_entries(idxs, inductances, &CompanionCoeffs::dc());
                push_coupled_entries(out, &entries);
            }
        }
    }

    /// Computes the store's real and complex sparsity patterns.
    ///
    /// The complex pattern covers the same families as the real one: Bjt1
    /// has an AC path (hybrid-π plus, with series resistances, the condensed
    /// full 3x3 admittance), so pattern-based solvers must reserve its
    /// terminal cross product in the complex matrix too. Computed once per
    /// simulation - the store-side replacement for the AoS
    /// `get_stamp_indices` walk (slice 3b).
    pub(crate) fn stamp_patterns(
        &self,
        real: &mut Vec<(usize, usize)>,
        cplx: &mut Vec<(usize, usize)>,
    ) {
        self.push_patterns(real, true);
        self.push_patterns(cplx, true);
    }

    /// Resolves the model parameters of every model-carrying device from the
    /// registry - the store-side twin of the `resolve_models!` bundle pass
    /// (slice 1 of the AoS -> SoA producer migration). Each family calls the
    /// free resolution function its bundle method delegates to, so the store
    /// and the bundle resolve identically.
    pub fn resolve_models(&mut self, models: &HashMap<String, ModelParams>) {
        self.diodes
            .model_names
            .iter()
            .zip(self.diodes.options.iter_mut())
            .for_each(|(name, options)| {
                diode_resolve_model(name.as_deref(), models, options);
            });
        self.bjt0s
            .model_names
            .iter()
            .zip(self.bjt0s.options.iter_mut())
            .for_each(|(name, options)| {
                bjt0_resolve_model(name.as_deref(), models, options);
            });
        self.bjt1s
            .model_names
            .iter()
            .zip(self.bjt1s.options.iter_mut())
            .for_each(|(name, options)| {
                bjt1_resolve_model(name.as_deref(), models, options);
            });
        self.bjt1s.refresh_reactive_flags();
        self.jfets
            .model_names
            .iter()
            .zip(self.jfets.options.iter_mut())
            .zip(self.jfets.channels.iter_mut())
            .for_each(|((name, options), channel)| {
                jfet_resolve_model(name.as_deref(), models, options, channel);
            });
        self.jfets.refresh_reactive_free();
        self.mosfets
            .model_names
            .iter()
            .zip(self.mosfets.options.iter_mut())
            .for_each(|(name, options)| {
                mos0_resolve_model(name.as_deref(), models, options);
            });
        self.mosfets.refresh_reactive_free();
        self.sws
            .model_names
            .iter()
            .zip(self.sws.options.iter_mut())
            .for_each(|(name, options)| {
                sw_resolve_model(name.as_deref(), models, options);
            });
        self.csws
            .model_names
            .iter()
            .zip(self.csws.options.iter_mut())
            .for_each(|(name, options)| {
                csw_resolve_model(name.as_deref(), models, options);
            });
    }

    /// Applies the model-parameter temperature scaling to every diode and BJT1.
    /// The store-side twin of the bundle `apply_temperature`.
    pub fn apply_temperature(&mut self, temp: Numeric) {
        self.diodes
            .options
            .iter_mut()
            .for_each(|options| diode_apply_temperature(options, temp));
        self.bjt1s
            .options
            .iter_mut()
            .for_each(|options| crate::models::bjt::bjt1::bjt1_apply_temperature(options, temp));
    }

    /// Sets up the coupled inductors: resolves every K element's node
    /// references and inductances against the store's inductor family and
    /// marks the owned inductors (they stamp through their K element only).
    /// The store-side twin of the bundle setup - preparation dual-writes
    /// both, because the coupling is only known once every element is
    /// parsed.
    pub fn setup_coupled_inductors(&mut self) -> Vec<String> {
        let inductor_map = self.inductors.inductor_map();
        let (errors, owned) = self.coupled_inductors.resolve_against(&inductor_map);
        self.inductors.mark_owned(&owned);
        errors
    }

    /// Resolves the controlling voltage source of every current-controlled
    /// switch to its branch variable's MNA index - the store-side twin of
    /// the bundle setup (preparation dual-writes both). `branch_indices`
    /// maps variable names to indices.
    pub fn setup_switch_control_branches(&mut self, branch_indices: &HashMap<Arc<str>, usize>) {
        self.csws.resolve_control_branches(branch_indices);
    }

    /// Appends one parsed element to its family - the producer-facing entry
    /// point of the store (frontends push elements as they parse them).
    pub fn push_element(&mut self, element: &Element) {
        if let Some(slot) = self.pattern_slot(element) {
            self.deck.push(slot);
        }
        if let Element::Resistor(resistor) = element {
            if resistor.is_thermal() {
                self.thermal_resistors.push(resistor);
            } else {
                self.resistors.push(resistor);
            }
        }
        if let Element::Diode(diode) = element {
            self.diodes.push(diode);
        }
        if let Element::Mos0(mosfet) = element {
            self.mosfets.push(mosfet);
        }
        if let Element::Bjt0(bjt) = element {
            self.bjt0s.push(bjt);
        }
        if let Element::Bjt1(bjt) = element {
            self.bjt1s.push(bjt);
        }
        if let Element::Jfet0(jfet) = element {
            self.jfets.push(jfet);
        }
        if let Element::Sw(sw) = element {
            self.sws.push(sw);
        }
        if let Element::Csw(csw) = element {
            self.csws.push(csw);
        }
        if let Element::VSourceSin(source) = element {
            self.vsource_sins.push(source);
        }
        if let Element::VSourceStep(source) = element {
            self.vsource_steps.push(source);
        }
        if let Element::VSourcePulse(source) = element {
            self.vsource_pulses.push(source);
        }
        if let Element::VSourcePwl(source) = element {
            self.vsource_pwls.push(source);
        }
        if let Element::VSource(source) = element {
            self.vsources.push(source);
        }
        if let Element::ISource(source) = element {
            self.isources.push(source);
        }
        if let Element::ISourceSin(source) = element {
            self.isource_sins.push(source);
        }
        if let Element::ISourceStep(source) = element {
            self.isource_steps.push(source);
        }
        if let Element::ISourcePulse(source) = element {
            self.isource_pulses.push(source);
        }
        if let Element::ISourcePwl(source) = element {
            self.isource_pwls.push(source);
        }
        if let Element::Gain(block) = element {
            self.gains.push(block);
        }
        if let Element::Summer(block) = element {
            self.summers.push(block);
        }
        if let Element::VCVS(source) = element {
            self.vcvss.push(source);
        }
        if let Element::VCCS(source) = element {
            self.vccss.push(source);
        }
        if let Element::CCCS(source) = element {
            self.cccss.push(source);
        }
        if let Element::CCVS(source) = element {
            self.ccvss.push(source);
        }
        if let Element::Capacitor(capacitor) = element {
            self.capacitors.push(capacitor);
        }
        if let Element::Inductor(inductor) = element {
            self.inductors.push(inductor);
        }
        if let Element::CoupledInductors(coupled) = element {
            self.coupled_inductors.push(coupled);
        }
        if let Element::Integrator(integrator) = element {
            self.integrators.push(integrator);
        }
        if let Element::ThermalResistor(r) = element {
            let r2 = crate::models::ResistorBundle::new(
                r.name(),
                r.node0().cloned(),
                r.node1().cloned(),
                r.value(),
            );
            self.resistors.push(&r2);
        }
        if let Element::ThermalCapacitor(c) = element {
            let c2 = crate::models::CapacitorBundle::new(
                c.name(),
                c.node0().cloned(),
                c.node1().cloned(),
                c.value(),
            );
            self.capacitors.push(&c2);
        }
        if let Element::TempSource(ts) = element {
            let v = crate::models::VSourceBundle::new(
                ts.name(),
                ts.branch().clone(),
                ts.node0().cloned(),
                ts.node1().cloned(),
                ts.value(),
                None,
            );
            self.vsources.push(&v);
        }
    }

    /// The `(family, index)` deck slot an element will occupy, or `None` for
    /// the current-source families (they stamp only the right-hand side and
    /// never enter the sparsity pattern). Called before the family push so
    /// the index is the element's position within its family array.
    const fn pattern_slot(&self, element: &Element) -> Option<(PatternFamily, usize)> {
        match element {
            Element::Resistor(r) if r.is_thermal() => Some((
                PatternFamily::ThermalResistor,
                self.thermal_resistors.nodes.len(),
            )),
            Element::Resistor(_) => Some((PatternFamily::Resistor, self.resistors.nodes.len())),
            Element::ThermalResistor(_) => {
                Some((PatternFamily::Resistor, self.resistors.nodes.len()))
            }
            Element::Diode(_) => Some((PatternFamily::Diode, self.diodes.nodes.len())),
            Element::Capacitor(_) | Element::ThermalCapacitor(_) => {
                Some((PatternFamily::Capacitor, self.capacitors.nodes.len()))
            }
            Element::Inductor(_) => Some((PatternFamily::Inductor, self.inductors.nodes.len())),
            Element::Jfet0(_) => Some((PatternFamily::Jfet, self.jfets.nodes.len())),
            Element::Mos0(_) => Some((PatternFamily::Mos, self.mosfets.nodes.len())),
            Element::Bjt0(_) => Some((PatternFamily::Bjt0, self.bjt0s.nodes.len())),
            Element::Bjt1(_) => Some((PatternFamily::Bjt1, self.bjt1s.nodes.len())),
            Element::Sw(_) => Some((PatternFamily::Sw, self.sws.nodes.len())),
            Element::Csw(_) => Some((PatternFamily::Csw, self.csws.nodes.len())),
            Element::VSource(_) | Element::TempSource(_) => {
                Some((PatternFamily::VSource, self.vsources.nodes.len()))
            }
            Element::VSourceSin(_) => {
                Some((PatternFamily::VSourceSin, self.vsource_sins.nodes.len()))
            }
            Element::VSourceStep(_) => {
                Some((PatternFamily::VSourceStep, self.vsource_steps.nodes.len()))
            }
            Element::VSourcePulse(_) => {
                Some((PatternFamily::VSourcePulse, self.vsource_pulses.nodes.len()))
            }
            crate::models::Element::VSourcePwl(_) => {
                Some((PatternFamily::VSourcePwl, self.vsource_pwls.nodes.len()))
            }
            Element::VCCS(_) => Some((PatternFamily::Vccs, self.vccss.nodes.len())),
            Element::CCCS(_) => Some((PatternFamily::Cccs, self.cccss.nodes.len())),
            Element::VCVS(_) => Some((PatternFamily::Vcvs, self.vcvss.nodes.len())),
            Element::CCVS(_) => Some((PatternFamily::Ccvs, self.ccvss.nodes.len())),
            Element::Gain(_) => Some((PatternFamily::Gain, self.gains.nodes.len())),
            Element::Summer(_) => Some((PatternFamily::Summer, self.summers.output.len())),
            Element::Integrator(_) => {
                Some((PatternFamily::Integrator, self.integrators.nodes.len()))
            }
            Element::CoupledInductors(_) => {
                Some((PatternFamily::Coupled, self.coupled_inductors.nodes.len()))
            }
            Element::ISource(_)
            | Element::ISourceSin(_)
            | Element::ISourceStep(_)
            | Element::ISourcePulse(_)
            | Element::ISourcePwl(_) => None,
        }
    }
}

impl super::Elements {
    /// The names of every device in the store, in family-field order - the
    /// store-side twin of the element name walk (the frontend name
    /// validation and the fixture sweeps read it).
    pub(crate) fn all_names(&self) -> impl Iterator<Item = &Arc<str>> {
        self.resistors
            .names
            .iter()
            .chain(self.diodes.names.iter())
            .chain(self.mosfets.names.iter())
            .chain(self.bjt0s.names.iter())
            .chain(self.bjt1s.names.iter())
            .chain(self.jfets.names.iter())
            .chain(self.sws.names.iter())
            .chain(self.csws.names.iter())
            .chain(self.vsource_sins.names.iter())
            .chain(self.vsource_steps.names.iter())
            .chain(self.vsource_pulses.names.iter())
            .chain(self.vsource_pwls.names.iter())
            .chain(self.vsources.names.iter())
            .chain(self.isources.names.iter())
            .chain(self.isource_sins.names.iter())
            .chain(self.isource_steps.names.iter())
            .chain(self.isource_pulses.names.iter())
            .chain(self.isource_pwls.names.iter())
            .chain(self.gains.names.iter())
            .chain(self.summers.names.iter())
            .chain(self.vcvss.names.iter())
            .chain(self.vccss.names.iter())
            .chain(self.cccss.names.iter())
            .chain(self.ccvss.names.iter())
            .chain(self.capacitors.names.iter())
            .chain(self.inductors.names.iter())
            .chain(self.coupled_inductors.names.iter())
            .chain(self.integrators.names.iter())
    }

    /// Snapshots the setup-resolved K-element data (variable-index form) -
    /// the mutual-inductance resolution the regression tests pin.
    #[cfg(test)]
    pub(crate) fn setup_snapshot(&self) -> SetupSnapshot {
        SetupSnapshot {
            coupled: self
                .coupled_inductors
                .nodes
                .iter()
                .zip(&self.coupled_inductors.inductances)
                .map(|(nodes, inductances)| (nodes.map(node_index), *inductances))
                .collect(),
            inductor_coupled: self.inductors.coupled.clone(),
            csw_control: self
                .csws
                .nodes
                .iter()
                .map(|nodes| node_index(nodes[2]))
                .collect(),
        }
    }
}
