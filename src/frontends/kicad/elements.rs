use super::types::*;
use super::*;

impl KicadFrontend {
    pub(super) fn get_node_name(
        ref_name: &str,
        pin: &str,
        net_map: &HashMap<String, String>,
    ) -> String {
        let key = format!("{ref_name}.{pin}");
        net_map
            .get(&key)
            .cloned()
            .unwrap_or_else(|| format!("N_{ref_name}_{pin}"))
    }

    /// Check if a component pin is marked as no-connect.
    pub(super) fn is_no_connect(
        component_ref: &str,
        pin: &str,
        no_connects: &HashSet<KicadNoConnect>,
    ) -> bool {
        no_connects.contains(&KicadNoConnect {
            component_ref: component_ref.to_string(),
            pin: pin.to_string(),
        })
    }

    /// Process a single component, updating state mutably
    /// This is called from the functional fold in `simulation()`
    pub(super) fn process_component(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        no_connects: &HashSet<KicadNoConnect>,
        elements: &mut Elements,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        let prefix = comp.reference.chars().next().unwrap_or('X');

        match prefix {
            'R' => Self::process_resistor(
                comp,
                net_map,
                no_connects,
                elements,
                variables,
                var_map,
                node_idx,
            ),
            'C' => Self::process_capacitor(
                comp,
                net_map,
                no_connects,
                elements,
                variables,
                var_map,
                node_idx,
            ),
            'L' => Self::process_inductor(
                comp,
                net_map,
                no_connects,
                elements,
                variables,
                var_map,
                node_idx,
            ),
            'V' => Self::process_vsource(comp, net_map, elements, variables, var_map, node_idx),
            'I' => Self::process_isource(comp, net_map, elements, variables, var_map, node_idx),
            'Q' => Self::process_bjt(comp, net_map, elements, variables, var_map, node_idx),
            'M' => Self::process_mosfet(comp, net_map, elements, variables, var_map, node_idx),
            'E' => Self::process_vcvs(comp, net_map, elements, variables, var_map, node_idx),
            'G' => Self::process_vccs(comp, net_map, elements, variables, var_map, node_idx),
            'F' => Self::process_cccs(comp, net_map, elements, variables, var_map, node_idx),
            'H' => Self::process_ccvs(comp, net_map, elements, variables, var_map, node_idx),
            '#' => {
                let reference = comp.reference.clone();
                let value = comp.value.clone();
                trace!("Recognized power symbol: {} (value: {})", reference, value);
                Ok(())
            }
            _ => {
                trace!("Skipping unsupported component: {}", comp.reference);
                Ok(())
            }
        }
    }

    pub(super) fn process_resistor(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        no_connects: &HashSet<KicadNoConnect>,
        elements: &mut Elements,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        if Self::is_no_connect(&comp.reference, "1", no_connects)
            && Self::is_no_connect(&comp.reference, "2", no_connects)
        {
            trace!(
                "Skipping resistor {} with all pins no-connect",
                comp.reference
            );
            return Ok(());
        }

        let node_plus_name = Self::get_node_name(&comp.reference, "1", net_map);
        let node_minus_name = Self::get_node_name(&comp.reference, "2", net_map);
        let resistance = Self::parse_value(&comp.value)?;

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (node_plus, node_minus) = builder.get_or_create_pair(
            &node_plus_name,
            &node_minus_name,
            Unit::Volt,
            var_map,
            variables,
        );
        *node_idx = builder.next_index();

        elements.push_element(&Element::Resistor(ResistorBundle::new(
            comp.reference.clone().into(),
            node_plus,
            node_minus,
            resistance,
        )));
        Ok(())
    }

    pub(super) fn process_capacitor(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        no_connects: &HashSet<KicadNoConnect>,
        elements: &mut Elements,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        if Self::is_no_connect(&comp.reference, "1", no_connects)
            && Self::is_no_connect(&comp.reference, "2", no_connects)
        {
            trace!(
                "Skipping capacitor {} with all pins no-connect",
                comp.reference
            );
            return Ok(());
        }

        let node_plus_name = Self::get_node_name(&comp.reference, "1", net_map);
        let node_minus_name = Self::get_node_name(&comp.reference, "2", net_map);
        let capacitance = Self::parse_value(&comp.value)?;

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (node_plus, node_minus) = builder.get_or_create_pair(
            &node_plus_name,
            &node_minus_name,
            Unit::Volt,
            var_map,
            variables,
        );
        *node_idx = builder.next_index();

        elements.push_element(&Element::Capacitor(CapacitorBundle::new(
            comp.reference.clone().into(),
            node_plus,
            node_minus,
            capacitance,
        )));
        Ok(())
    }

    pub(super) fn process_inductor(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        no_connects: &HashSet<KicadNoConnect>,
        elements: &mut Elements,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        if Self::is_no_connect(&comp.reference, "1", no_connects)
            && Self::is_no_connect(&comp.reference, "2", no_connects)
        {
            trace!(
                "Skipping inductor {} with all pins no-connect",
                comp.reference
            );
            return Ok(());
        }

        let node_plus_name = Self::get_node_name(&comp.reference, "1", net_map);
        let node_minus_name = Self::get_node_name(&comp.reference, "2", net_map);
        let inductance = Self::parse_value(&comp.value)?;

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (node_plus, node_minus) = builder.get_or_create_pair(
            &node_plus_name,
            &node_minus_name,
            Unit::Volt,
            var_map,
            variables,
        );
        *node_idx = builder.next_index();

        elements.push_element(&Element::Inductor(InductorBundle::new(
            comp.reference.clone().into(),
            node_plus,
            node_minus,
            inductance,
        )));
        Ok(())
    }

    pub(super) fn process_vsource(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        elements: &mut Elements,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        let node_plus_name = Self::get_node_name(&comp.reference, "1", net_map);
        let node_minus_name = Self::get_node_name(&comp.reference, "2", net_map);
        let voltage = Self::parse_value(&comp.value)?;

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (node_plus, node_minus) = builder.get_or_create_pair(
            &node_plus_name,
            &node_minus_name,
            Unit::Volt,
            var_map,
            variables,
        );
        let branch_var = builder.create_branch(&comp.reference, Unit::Ampere, var_map, variables);
        *node_idx = builder.next_index();

        elements.push_element(&Element::VSource(VSourceBundle::new(
            comp.reference.clone().into(),
            branch_var,
            node_plus,
            node_minus,
            voltage,
            None,
        )));
        Ok(())
    }

    pub(super) fn process_isource(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        elements: &mut Elements,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        let node_plus_name = Self::get_node_name(&comp.reference, "1", net_map);
        let node_minus_name = Self::get_node_name(&comp.reference, "2", net_map);
        let current = Self::parse_value(&comp.value)?;

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (node_plus, node_minus) = builder.get_or_create_pair(
            &node_plus_name,
            &node_minus_name,
            Unit::Volt,
            var_map,
            variables,
        );
        *node_idx = builder.next_index();

        elements.push_element(&Element::ISource(ISourceBundle::new(
            comp.reference.clone().into(),
            node_plus,
            node_minus,
            current,
        )));
        Ok(())
    }

    pub(super) fn process_bjt(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        elements: &mut Elements,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        let collector_name = Self::get_node_name(&comp.reference, "1", net_map);
        let base_name = Self::get_node_name(&comp.reference, "2", net_map);
        let emitter_name = Self::get_node_name(&comp.reference, "3", net_map);

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (collector, base, emitter) = builder.get_or_create_triple(
            &collector_name,
            &base_name,
            &emitter_name,
            Unit::Volt,
            var_map,
            variables,
        );
        *node_idx = builder.next_index();

        let bjt_options = Self::parse_bjt_model(&comp.value);

        elements.push_element(&Element::Bjt0(Bjt0Bundle::new(
            comp.reference.clone().into(),
            base,
            collector,
            emitter,
            Some(bjt_options),
            None,
        )));
        Ok(())
    }

    pub(super) fn process_mosfet(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        elements: &mut Elements,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        let drain_name = Self::get_node_name(&comp.reference, "1", net_map);
        let gate_name = Self::get_node_name(&comp.reference, "2", net_map);
        let source_name = Self::get_node_name(&comp.reference, "3", net_map);

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (drain, gate, source) = builder.get_or_create_triple(
            &drain_name,
            &gate_name,
            &source_name,
            Unit::Volt,
            var_map,
            variables,
        );
        *node_idx = builder.next_index();

        let mosfet_options = Self::parse_mosfet_model(&comp.value);

        elements.push_element(&Element::Mos0(Mos0Bundle::new(
            comp.reference.clone().into(),
            gate,
            drain,
            source,
            None,
            Some(mosfet_options),
        )));
        Ok(())
    }

    pub(super) fn process_vcvs(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        elements: &mut Elements,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        let out_plus_name = Self::get_node_name(&comp.reference, "1", net_map);
        let out_minus_name = Self::get_node_name(&comp.reference, "2", net_map);
        let ctrl_plus_name = Self::get_node_name(&comp.reference, "3", net_map);
        let ctrl_minus_name = Self::get_node_name(&comp.reference, "4", net_map);

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (out_plus, out_minus, ctrl_plus, ctrl_minus) = builder.get_or_create_quad(
            [
                &out_plus_name,
                &out_minus_name,
                &ctrl_plus_name,
                &ctrl_minus_name,
            ],
            Unit::Volt,
            var_map,
            variables,
        );
        *node_idx = builder.next_index();

        let gain = Self::parse_value(&comp.value).unwrap_or(1.0);

        let branch_var = builder.create_branch(&comp.reference, Unit::Ampere, var_map, variables);
        *node_idx = builder.next_index();
        elements.push_element(&Element::VCVS(VCVSBundle::new(
            comp.reference.clone().into(),
            branch_var,
            out_plus,
            out_minus,
            ctrl_plus,
            ctrl_minus,
            Some(VCVSOptions { gain }),
        )));
        Ok(())
    }

    pub(super) fn process_vccs(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        elements: &mut Elements,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        let out_plus_name = Self::get_node_name(&comp.reference, "1", net_map);
        let out_minus_name = Self::get_node_name(&comp.reference, "2", net_map);
        let ctrl_plus_name = Self::get_node_name(&comp.reference, "3", net_map);
        let ctrl_minus_name = Self::get_node_name(&comp.reference, "4", net_map);

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (out_plus, out_minus, ctrl_plus, ctrl_minus) = builder.get_or_create_quad(
            [
                &out_plus_name,
                &out_minus_name,
                &ctrl_plus_name,
                &ctrl_minus_name,
            ],
            Unit::Volt,
            var_map,
            variables,
        );
        *node_idx = builder.next_index();

        let transconductance = Self::parse_value(&comp.value).unwrap_or(1.0);

        elements.push_element(&Element::VCCS(VCCSBundle::new(
            comp.reference.clone().into(),
            out_plus,
            out_minus,
            ctrl_plus,
            ctrl_minus,
            Some(VCCSOptions { transconductance }),
        )));
        Ok(())
    }

    pub(super) fn process_cccs(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        elements: &mut Elements,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        let out_plus_name = Self::get_node_name(&comp.reference, "1", net_map);
        let out_minus_name = Self::get_node_name(&comp.reference, "2", net_map);

        let ctrl_source_ref = comp
            .pins
            .get("3")
            .cloned()
            .unwrap_or_else(|| format!("N-ctrl-{}", comp.reference));

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (out_plus, out_minus, controlling_branch) = builder.get_or_create_controlled_source(
            &out_plus_name,
            &out_minus_name,
            &ctrl_source_ref,
            var_map,
            variables,
        );
        *node_idx = builder.next_index();

        let gain = Self::parse_value(&comp.value).unwrap_or(1.0);

        elements.push_element(&Element::CCCS(CCCSBundle::new(
            comp.reference.clone().into(),
            out_plus,
            out_minus,
            Some(controlling_branch),
            Some(CCCSOptions { gain }),
        )));
        Ok(())
    }

    pub(super) fn process_ccvs(
        comp: &KicadComponent,
        net_map: &HashMap<String, String>,
        elements: &mut Elements,
        variables: &mut Vec<Variable>,
        var_map: &mut HashMap<Arc<str>, usize>,
        node_idx: &mut usize,
    ) -> Result<(), FrontendError> {
        let out_plus_name = Self::get_node_name(&comp.reference, "1", net_map);
        let out_minus_name = Self::get_node_name(&comp.reference, "2", net_map);

        let ctrl_source_ref = comp
            .pins
            .get("3")
            .cloned()
            .unwrap_or_else(|| format!("N-ctrl-{}", comp.reference));

        let mut builder = VariableBuilder::with_index(*node_idx);
        let (out_plus, out_minus) = builder.get_or_create_pair(
            &out_plus_name,
            &out_minus_name,
            Unit::Volt,
            var_map,
            variables,
        );
        let ccvs_branch = builder.create_branch(&comp.reference, Unit::Ampere, var_map, variables);
        let controlling_branch =
            builder.create_branch(&ctrl_source_ref, Unit::Ampere, var_map, variables);
        *node_idx = builder.next_index();

        let gain = Self::parse_value(&comp.value).unwrap_or(1.0);

        elements.push_element(&Element::CCVS(CCVSBundle::new(
            comp.reference.clone().into(),
            ccvs_branch,
            out_plus,
            out_minus,
            Some(controlling_branch),
            Some(CCVSOptions { gain }),
        )));

        Ok(())
    }
}
