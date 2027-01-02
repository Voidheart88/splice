impl SpiceFrontend {
    /// Parse `.model <name> D (IS=<val> N=<val> BV=<val> IBV=<val> RS=<val> CJO=<val> VJ=<val> M=<val> TT=<val>)` directive.
    fn process_model(
        &self,
        command: Pair<Rule>,
        models: &mut HashMap<String, ModelParams>,
    ) -> Result<(), FrontendError> {
        let mut inner = command.into_inner();

        // Get model name
        let model_name = inner
            .next()
            .ok_or_else(|| {
                FrontendError::ParseError("Missing model name in .model directive".into())
            })?
            .as_str()
            .to_string();

        // Get model type (D, NPN, PNP, NMOS, PMOS, NJF, PJF, SW, CSW)
        let model_type_str = inner
            .next()
            .ok_or_else(|| {
                FrontendError::ParseError("Missing model type in .model directive".into())
            })?
            .as_str()
            .to_string();
        let model_type = ModelType::from_spice(&model_type_str).ok_or_else(|| {
            FrontendError::ParseError(format!("Unknown model type: {model_type_str}"))
        })?;

        // Parse parameters from remaining tokens
        let mut params = HashMap::new();

        inner.for_each(|param| {
            self.parse_spice_model_param(param, &mut params);
        });

        let mut mp = ModelParams::new(model_type);
        params.into_iter().for_each(|(k, v)| mp.insert(k, v));
        models.insert(model_name, mp);
        Ok(())
    }

    fn process_node_units(
        &self,
        command: Pair<Rule>,
        state: &mut SpiceState,
    ) -> Result<(), FrontendError> {
        // Get the full text of the directive and parse it manually
        let directive_text = command.as_str();

        // Remove the ".node_units" keyword
        let assignments_text = directive_text
            .strip_prefix(".node_units")
            .or_else(|| directive_text.strip_prefix(".NODE_UNITS"))
            .or_else(|| directive_text.strip_prefix(".Node_Units"))
            .ok_or_else(|| FrontendError::ParseError("Invalid .node_units directive".into()))?
            .trim();

        if assignments_text.is_empty() {
            return Err(FrontendError::ParseError(
                "No assignments in .node_units directive".into(),
            ));
        }

        // Split by whitespace to get individual assignments (node=unit)
        assignments_text
            .split_whitespace()
            .try_for_each(|assignment| Self::apply_node_unit(state, assignment))?;

        Ok(())
    }

    /// Parse a single SPICE model parameter into the parameter bag.
    fn process_capacitor_element(
        &self,
        element: Pair<Rule>,
        state: &mut SpiceState,
    ) -> Result<Element, FrontendError> {
        let mut parser = crate::frontends::spice_parser_helpers::SpiceElementParser::new(element);
        let name = parser.parse_name("capacitor")?;
        let node0 = parser.parse_node("capacitor", name, "node0")?;
        let node1 = parser.parse_node("capacitor", name, "node1")?;
        let value = parser.parse_value("capacitor", name, "value")?;
        let ic = parser.try_parse_value();

        let n0_is_kelvin = state
            .var_map
            .get(node0)
            .and_then(|&i| state.variables.get(i))
            .is_some_and(|v| v.unit() == Unit::Kelvin);
        let n1_is_kelvin = state
            .var_map
            .get(node1)
            .and_then(|&i| state.variables.get(i))
            .is_some_and(|v| v.unit() == Unit::Kelvin);
        let n0_is_volt = state
            .var_map
            .get(node0)
            .and_then(|&i| state.variables.get(i))
            .is_some_and(|v| v.unit() == Unit::Volt);
        let n1_is_volt = state
            .var_map
            .get(node1)
            .and_then(|&i| state.variables.get(i))
            .is_some_and(|v| v.unit() == Unit::Volt);
        if (n0_is_kelvin && n1_is_volt) || (n0_is_volt && n1_is_kelvin) {
            return Err(FrontendError::ParseError(format!(
                "capacitor {name}: mixed electrical/thermal nodes"
            )));
        }
        let is_thermal = n0_is_kelvin || n1_is_kelvin;
        if is_thermal {
            let n0 = crate::frontends::get_variable_checked(
                node0,
                Unit::Kelvin,
                &mut state.variables,
                &mut state.var_map,
            )?;
            let n1 = crate::frontends::get_variable_checked(
                node1,
                Unit::Kelvin,
                &mut state.variables,
                &mut state.var_map,
            )?;
            let cap = crate::models::ThermalCapacitorBundle::new(Arc::from(name), n0, n1, value);
            return Ok(Element::ThermalCapacitor(cap));
        }

        let node0_var = crate::frontends::get_variable(
            node0,
            Unit::Volt,
            &mut state.variables,
            &mut state.var_map,
        );
        let node1_var = crate::frontends::get_variable(
            node1,
            Unit::Volt,
            &mut state.variables,
            &mut state.var_map,
        );
        if let Some(icv) = ic {
            let (target, value) = if node1 == "0" || node1.eq_ignore_ascii_case("gnd") {
                (Arc::from(node0), icv)
            } else if node0 == "0" || node0.eq_ignore_ascii_case("gnd") {
                (Arc::from(node1), -icv)
            } else {
                let msg = format!("capacitor {name}: IC requires one node to be ground (4B1)");
                return Err(FrontendError::ParseError(msg));
            };
            let ic = crate::frontends::InitialCondition {
                name: target,
                value,
                kind: crate::frontends::IcTargetKind::Node,
            };
            state.initial_conditions.push(ic);
        }
        Ok(Element::Capacitor(CapacitorBundle::new(
            Arc::from(name),
            node0_var,
            node1_var,
            value,
        )))
    }

    fn process_inductor_element(
        &self,
        element: Pair<Rule>,
        state: &mut SpiceState,
    ) -> Result<Element, FrontendError> {
        let mut parser = crate::frontends::spice_parser_helpers::SpiceElementParser::new(element);
        let name = parser.parse_name("inductor")?;
        let node0 = parser.parse_node("inductor", name, "node0")?;
        let node1 = parser.parse_node("inductor", name, "node1")?;
        let value = parser.parse_value("inductor", name, "value")?;
        let ic = parser.try_parse_value();
        let mut ind = InductorBundle::new(
            Arc::from(name),
            crate::frontends::get_variable(
                node0,
                Unit::Volt,
                &mut state.variables,
                &mut state.var_map,
            ),
            crate::frontends::get_variable(
                node1,
                Unit::Volt,
                &mut state.variables,
                &mut state.var_map,
            ),
            value,
        );
        if let Some(icv) = ic {
            ind.previous_current = icv;
        }
        Ok(Element::Inductor(ind))
    }

    fn parse_spice_model_param(&self, param: Pair<Rule>, params: &mut HashMap<String, Numeric>) {
        let param_str = param.as_str();

        if let Some(eq_pos) = param_str.find('=') {
            let param_name = param_str[..eq_pos].trim().to_lowercase();
            // `CJ0` (digit zero) is the same parameter as `CJO`.
            let param_name = match param_name.as_str() {
                "cj0" => String::from("cjo"),
                _ => param_name,
            };
            let value_str = param_str[eq_pos + 1..].trim();
            if let Some(value) = parse_spice_value(value_str) {
                params.insert(param_name, value);
            }
        }
    }

    /// Apply a `node=unit` assignment from a `.node_units` directive.
    fn apply_node_unit(state: &mut SpiceState, assignment: &str) -> Result<(), FrontendError> {
        let parts: Vec<&str> = assignment.split('=').collect();
        if parts.len() != 2 {
            return Err(FrontendError::ParseError(format!(
                "Invalid assignment format '{assignment}'. Expected 'node=unit'"
            )));
        }

        let node_name = parts[0].trim();
        let unit = Self::parse_unit(parts[1].trim())?;

        // Check if node exists
        let node_arc = Arc::from(node_name);
        let node_idx = state.var_map.get(&node_arc).copied().ok_or_else(|| {
            FrontendError::ParseError(format!(
                "Node '{node_name}' in .node_units does not exist in the circuit"
            ))
        })?;

        // Update the variable's unit
        let old_var = &state.variables[node_idx];
        let new_var = old_var.with_unit(unit);
        state.variables[node_idx] = new_var;
        Ok(())
    }

    /// Map a `.node_units` unit suffix to a [`Unit`].
    fn parse_unit(unit_str: &str) -> Result<Unit, FrontendError> {
        match unit_str {
            "V" => Ok(Unit::Volt),
            "A" => Ok(Unit::Ampere),
            _ => Err(FrontendError::ParseError(format!(
                "Unknown unit '{unit_str}' in .node_units. Supported units: V, A"
            ))),
        }
    }

}
