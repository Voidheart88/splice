impl SpiceFrontend {
    fn process_subckt_def(
        &self,
        subckt_def: Pair<Rule>,
        state: &mut SpiceState,
    ) -> Result<(), FrontendError> {
        // Parse from the matched text so each element line stays intact
        // ("R1 1 2 1k") instead of relying on the grammar's token stream.
        let text = subckt_def.as_str();
        let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());

        let header = lines
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing subcircuit header".into()))?;
        let mut header_tokens = header.split_whitespace();
        header_tokens.next(); // skip the ".subckt" keyword
        let subckt_name = header_tokens
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing subcircuit name".into()))?
            .to_string();
        let nodes: Vec<Arc<str>> = header_tokens.map(Arc::from).collect();

        let elements: Vec<SubCircuitElement> = lines
            .filter(|line| {
                !line.starts_with('*') && !line.to_ascii_lowercase().starts_with(".ends")
            })
            .filter_map(Self::parse_subckt_element_line)
            .collect();

        state.subcircuits.push(SubCircuit {
            name: subckt_name,
            nodes,
            elements,
        });
        Ok(())
    }

    /// Parse one element line inside a `.subckt` block, e.g. `R1 1 2 1k` or `Q1 1 2 3 MOD`.
    fn parse_subckt_element_line(line: &str) -> Option<SubCircuitElement> {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let (name, rest) = tokens.split_first()?;
        let elem_type: Arc<str> = Arc::from(
            name.chars()
                .take_while(|c| c.is_alphabetic())
                .collect::<String>()
                .to_ascii_uppercase(),
        );
        if !SUBCKT_ELEMENT_TYPES.contains(&elem_type.as_ref()) {
            return None;
        }
        let [node_pos, node_neg, tail @ ..] = rest else {
            return None;
        };
        let (value, params) = tail.split_first().map_or(("", &[][..]), |(v, p)| (*v, p));
        Some(SubCircuitElement {
            elem_type,
            name: Arc::from(*name),
            node_pos: Arc::from(*node_pos),
            node_neg: Arc::from(*node_neg),
            value: Arc::from(value),
            params: params.iter().map(|p| Arc::from(*p)).collect(),
        })
    }

    /// Parse a SPICE value with SI suffix.
    ///
    /// Delegates to [`crate::models::spice_utils::parse_spice_value`]; an
    /// unparseable value falls back to 1.0 (historical behavior).
    fn parse_spice_value(val_str: &str) -> Numeric {
        if val_str.is_empty() {
            return 1.0;
        }
        parse_spice_value(val_str.trim()).unwrap_or(1.0)
    }

    /// Joins `+` continuation lines into their previous statement before
    /// the pest parse (classic SPICE multi-line element and `.model` cards,
    /// e.g. the vendor model libraries).
    ///
    /// ngspice semantics: the text after the `+` (leading whitespace
    /// stripped) is appended to the previous non-blank statement with a
    /// single space; a continuation of a comment line is ignored, and a
    /// continuation without a previous statement is a parse error.
    fn join_continuations(deck: &str) -> Result<String, FrontendError> {
        let mut joined: Vec<String> = Vec::new();
        let mut last_was_comment = false;
        deck.lines().try_for_each(|line| {
            join_continuation_line(line, &mut joined, &mut last_was_comment)
        })?;
        Ok(joined.join("\n"))
    }

    /// Create (or fetch) the branch current variable of a voltage source.
    fn create_branch_variable(&self, name: &str, state: &mut SpiceState) -> Variable {
        let name_arc = Arc::from(name);

        if let Some(&index) = state.var_map.get(&name_arc) {
            return state.variables[index].clone();
        }

        let new_variable = Variable::new(name_arc.clone(), Unit::Ampere, state.variables.len());
        state.var_map.insert(name_arc, state.variables.len());
        state.variables.push(new_variable.clone());

        new_variable
    }

    /// Instantiate the deferred X instances once the whole deck is read.
    ///
    /// Subcircuits may therefore be defined after their first use (or in an
    /// included file).
    fn instantiate_pending_x(&self, state: &mut SpiceState) -> Result<(), FrontendError> {
        let pending = std::mem::take(&mut state.pending_x);
        pending
            .iter()
            .try_for_each(|line| self.instantiate_x_line(line, state))
    }

    /// Instantiate one `X<name> <nodes...> <subckt_name>` line.
    fn instantiate_x_line(&self, line: &str, state: &mut SpiceState) -> Result<(), FrontendError> {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let Some((inst_name, rest)) = tokens.split_first() else {
            return Ok(());
        };
        if !inst_name.to_ascii_lowercase().starts_with('x') {
            return Ok(());
        }
        let Some((subckt_name, conn_nodes)) = rest.split_last() else {
            return Err(FrontendError::ParseError(format!(
                "Missing subcircuit name in '{line}'"
            )));
        };

        let (pins, elements) = state
            .subcircuits
            .iter()
            .find(|s| s.name == *subckt_name)
            .map(|s| (s.nodes.clone(), s.elements.clone()))
            .ok_or_else(|| {
                FrontendError::ParseError(format!("Subcircuit '{subckt_name}' not found"))
            })?;

        let map_node =
            |node: &str| -> String { Self::map_subckt_node(&pins, conn_nodes, node, inst_name) };

        let instantiated = elements
            .iter()
            .map(|elem| self.build_subckt_element(elem, inst_name, &map_node, state))
            .collect::<Result<Vec<_>, _>>()?;
        instantiated
            .into_iter()
            .for_each(|element| state.store.push_element(&element));
        Ok(())
    }

    /// Build a single `Element` from a stored subcircuit element.
    fn build_subckt_element(
        &self,
        elem: &SubCircuitElement,
        inst_name: &str,
        map_node: &impl Fn(&str) -> String,
        state: &mut SpiceState,
    ) -> Result<Element, FrontendError> {
        let uname = format!("X{}_{}", inst_name, elem.name);
        let uname_arc: Arc<str> = Arc::from(uname.as_str());
        let n_pos_var = Self::node_var(state, &map_node(&elem.node_pos));
        let n_neg_var = Self::node_var(state, &map_node(&elem.node_neg));
        // Parse SPICE value with suffix (k, M, m, u, n, p, etc.)
        let val: Numeric = Self::parse_spice_value(&elem.value);

        let element = match elem.elem_type.as_ref() {
            "R" => Element::Resistor(ResistorBundle::new(uname_arc, n_pos_var, n_neg_var, val)),
            "C" => Element::Capacitor(CapacitorBundle::new(uname_arc, n_pos_var, n_neg_var, val)),
            "L" => Element::Inductor(InductorBundle::new(uname_arc, n_pos_var, n_neg_var, val)),
            "V" => {
                let branch_var = self.create_branch_variable(&uname, state);
                Self::vsource_element(uname_arc, branch_var, n_pos_var, n_neg_var, val)
            }
            "I" => Element::ISource(ISourceBundle::new(uname_arc, n_pos_var, n_neg_var, val)),
            "D" => Self::diode_element(uname_arc, n_pos_var, n_neg_var),
            "Q" => {
                let emitter_var = Self::node_var(state, &map_node(&elem.value));
                Self::bjt1_element(uname_arc, n_pos_var, n_neg_var, emitter_var)
            }
            "M" => {
                let source_var = Self::node_var(state, &map_node(&elem.value));
                Self::mos0_element(uname_arc, n_pos_var, n_neg_var, source_var)
            }
            // Controlled sources need control nodes/branches; approximate as resistors.
            _ => Element::Resistor(ResistorBundle::new(uname_arc, n_pos_var, n_neg_var, val)),
        };
        Ok(element)
    }

    /// Fetch (or create) the MNA variable for a node name; `None` for ground.
    fn node_var(state: &mut SpiceState, node: &str) -> Option<Variable> {
        get_variable(node, Unit::Volt, &mut state.variables, &mut state.var_map)
    }

    const fn vsource_element(
        uname: Arc<str>,
        branch: Variable,
        n_pos: Option<Variable>,
        n_neg: Option<Variable>,
        val: Numeric,
    ) -> Element {
        Element::VSource(VSourceBundle::new(uname, branch, n_pos, n_neg, val, None))
    }

    fn diode_element(uname: Arc<str>, n_pos: Option<Variable>, n_neg: Option<Variable>) -> Element {
        Element::Diode(DiodeBundle::new(uname, n_pos, n_neg, None, None))
    }

    fn bjt1_element(
        uname: Arc<str>,
        n_pos: Option<Variable>,
        n_neg: Option<Variable>,
        emitter: Option<Variable>,
    ) -> Element {
        Element::Bjt1(Bjt1Bundle::new(uname, n_pos, n_neg, emitter, None, None))
    }

    fn mos0_element(
        uname: Arc<str>,
        n_pos: Option<Variable>,
        n_neg: Option<Variable>,
        source: Option<Variable>,
    ) -> Element {
        Element::Mos0(Mos0Bundle::new(uname, n_pos, n_neg, source, None, None))
    }

    /// Map a node of a subcircuit body onto the instantiated circuit.
    ///
    /// External pins resolve to the connected nodes, ground stays ground and
    /// any other node becomes instance-local (`X1_internal`).
    fn map_subckt_node(
        pins: &[Arc<str>],
        conn_nodes: &[&str],
        node: &str,
        inst_name: &str,
    ) -> String {
        if node == "0" {
            return "0".to_string();
        }
        pins.iter()
            .position(|pin| pin.as_ref() == node)
            .and_then(|pos| conn_nodes.get(pos))
            .map_or_else(|| format!("{inst_name}_{node}"), |conn| (*conn).to_string())
    }

    fn parse_tempsource_element(
        element: pest::iterators::Pair<Rule>,
        state: &mut SpiceState,
    ) -> Result<Element, FrontendError> {
        let ele = element.as_str();
        let offset = element.as_span().start();
        let mut inner = element.into_inner();
        let name_pair = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("missing temp source name".into()))?;
        let name_end = name_pair.as_span().end() - offset;
        let name = ele[0..name_end].to_string();
        let n0 = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("missing temp source node+".into()))?
            .as_str()
            .to_string();
        let n1 = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("missing temp source node-".into()))?
            .as_str()
            .to_string();
        let v = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("missing temp source value".into()))?
            .as_str()
            .to_string();
        let value = crate::models::spice_utils::parse_spice_value(&v)
            .ok_or_else(|| FrontendError::ParseError(format!("invalid temp source value {v}")))?;
        let name_arc: Arc<str> = Arc::from(name.as_str());
        let idx = state.variables.len();
        let branch = crate::models::variable_utils::VariableBuilder::with_index(idx).create_branch(
            &name,
            crate::models::Unit::Ampere,
            &mut state.var_map,
            &mut state.variables,
        );
        let node0 = crate::frontends::get_variable_checked(
            &n0,
            crate::models::Unit::Kelvin,
            &mut state.variables,
            &mut state.var_map,
        )?;
        let node1 = crate::frontends::get_variable_checked(
            &n1,
            crate::models::Unit::Kelvin,
            &mut state.variables,
            &mut state.var_map,
        )?;
        Ok(Element::TempSource(crate::models::TempSourceBundle::new(
            name_arc, branch, node0, node1, value,
        )))
    }
    fn process_element(
        &self,
        element: Pair<Rule>,
        state: &mut SpiceState,
    ) -> Result<(), FrontendError> {
        let element = element
            .into_inner()
            .nth(0)
            .ok_or_else(|| FrontendError::ParseError("Missing element in directive".into()))?;

        let created_element = match element.as_rule() {
            Rule::ELE_VSOURCE_SIN => {
                VSourceSinBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_VSOURCE_STEP => {
                VSourceStepBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_VSOURCE_PULSE => {
                VSourcePulseBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_VSOURCE => {
                VSourceBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_ISOURCE => {
                ISourceBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_ISOURCE_STEP => {
                ISourceStepBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_ISOURCE_PULSE => {
                ISourcePulseBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_ISOURCE_SIN => {
                ISourceSinBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_TEMPSOURCE => Self::parse_tempsource_element(element, state)?,
            Rule::ELE_RESISTOR => {
                ResistorBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_CAPACITOR => self.process_capacitor_element(element, state)?,
            Rule::ELE_INDUCTOR => self.process_inductor_element(element, state)?,
            Rule::ELE_COUPLED_INDUCTORS => {
                CoupledInductorsBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_DIODE => {
                DiodeBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_MOSFET => {
                Mos0Bundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_BJT => {
                Bjt1Bundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_JFET => {
                Jfet0Bundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_SWITCH => {
                SwBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_CSWITCH => {
                CswBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_GAIN => {
                GainBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_VCVS => {
                VCVSBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_VCCS => {
                VCCSBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_CCCS => {
                CCCSBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_CCVS => {
                CCVSBundle::process(element, &mut state.variables, &mut state.var_map)?
            }
            Rule::ELE_XINSTANCE => {
                // Deferred: the subcircuit may be defined after the instance.
                state.pending_x.push(element.as_str().to_string());
                return Ok(());
            }
            _ => return Ok(()),
        };
        state.store.push_element(&created_element);
        Ok(())
    }
}
