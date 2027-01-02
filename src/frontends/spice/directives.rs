impl SpiceFrontend {
    fn process_directive(
        &self,
        directive: Pair<Rule>,
        state: &mut SpiceState,
    ) -> Result<(), FrontendError> {
        directive
            .into_inner()
            .try_for_each(|inner| match inner.as_rule() {
                Rule::ELEMENT => self.process_element(inner, state),
                Rule::COMMAND => self.process_command(inner, state),
                Rule::DIRECTIVE_NODE_UNITS => self.process_node_units(inner, state),
                Rule::SUBCKT_DEF => self.process_subckt_def(inner, state),
                _ => Ok(()),
            })
    }

    fn process_command(
        &self,
        command: Pair<Rule>,
        state: &mut SpiceState,
    ) -> Result<(), FrontendError> {
        let command = command
            .into_inner()
            .nth(0)
            .ok_or_else(|| FrontendError::ParseError("Missing command in directive".into()))?;

        match command.as_rule() {
            Rule::CMD_OP => self.process_op(&mut state.commands),
            Rule::CMD_DC => self.process_dc(command, &mut state.commands)?,
            Rule::CMD_AC => self.process_ac(command, &mut state.commands)?,
            Rule::CMD_NOISE => self.process_noise(command, &mut state.commands)?,
            Rule::CMD_TRAN => self.process_tran(command, &mut state.commands)?,
            Rule::CMD_INCLUDE => self.process_include(command, state)?,
            Rule::CMD_OUT => self.process_out(command, &mut state.options)?,
            Rule::CMD_OPTIONS => self.process_options(command, &mut state.options)?,
            Rule::CMD_TEMP => self.process_temp(command, &mut state.options)?,
            Rule::CMD_STEP => Self::process_step(command, &mut state.steps)?,
            Rule::CMD_MODEL => self.process_model(command, &mut state.models)?,
            _ => {}
        }
        Ok(())
    }

    fn process_include(
        &self,
        command: Pair<Rule>,
        state: &mut SpiceState,
    ) -> Result<(), FrontendError> {
        let current_path = Path::new(&self.pth)
            .parent()
            .ok_or_else(|| FrontendError::IoError("Invalid file path".into()))?;

        let path = command.as_str().split(" ").nth(1).ok_or_else(|| {
            FrontendError::ParseError(format!(
                "Missing path in .include directive: '{}'",
                command.as_str()
            ))
        })?;

        let full_path = current_path.join(path);
        let mut circuit_string = String::new();

        let mut file = File::open(&full_path).map_err(|e| {
            FrontendError::IoError(format!(
                "Failed to open included file '{}': {}",
                full_path.display(),
                e
            ))
        })?;

        file.read_to_string(&mut circuit_string).map_err(|e| {
            FrontendError::IoError(format!(
                "Failed to read included file '{}': {}",
                full_path.display(),
                e
            ))
        })?;

        trace!("Parse Schematic!");
        let path_str = full_path.display();
        let empty_error = || {
            FrontendError::ParseError(format!("Empty parse result for included file '{path_str}'"))
        };
        let joined = Self::join_continuations(&circuit_string)?;
        let parse_result = SpiceParser::parse(Rule::SPICE, &joined)
            .map_err(|e| {
                FrontendError::ParseError(format!("Parse error in included file '{path_str}': {e}"))
            })?
            .next()
            .ok_or_else(empty_error)?;

        parse_result
            .into_inner()
            .filter(|pair| pair.as_rule() == Rule::DIRECTIVE)
            .try_for_each(|pair| self.process_directive(pair, state))?;
        Ok(())
    }

    fn process_op(&self, commands: &mut Vec<SimulationCommand>) {
        commands.push(SimulationCommand::Op)
    }

    fn parse_second_dc_source(
        src: Pair<Rule>,
    ) -> Result<(Arc<str>, Numeric, Numeric, Numeric), FrontendError> {
        let mut src2 = src.into_inner();

        let source2 = src2
            .next()
            .ok_or_else(|| {
                FrontendError::ParseError("Missing second source in .dc command".into())
            })?
            .as_str();

        let vstart2 = src2
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing vstart2 in .dc command".into()))?
            .as_str()
            .parse::<Numeric>()
            .map_err(|_| FrontendError::ParseError("Invalid vstart2 value".into()))?;

        let vend2 = src2
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing vend2 in .dc command".into()))?
            .as_str()
            .parse::<Numeric>()
            .map_err(|_| FrontendError::ParseError("Invalid vend2 value".into()))?;

        let vstep2 = src2
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing vstep2 in .dc command".into()))?
            .as_str()
            .parse::<Numeric>()
            .map_err(|_| FrontendError::ParseError("Invalid vstep2 value".into()))?;

        Ok((Arc::from(source2), vstart2, vend2, vstep2))
    }

    fn process_dc(
        &self,
        command: Pair<Rule>,
        commands: &mut Vec<SimulationCommand>,
    ) -> Result<(), FrontendError> {
        let mut inner = command.into_inner();

        let source = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing source in .dc command".into()))?
            .as_str();

        let vstart = parse_spice_value(
            inner
                .next()
                .ok_or_else(|| FrontendError::ParseError("Missing vstart in .dc command".into()))?
                .as_str(),
        )
        .ok_or_else(|| FrontendError::ParseError("Invalid vstart value".into()))?;

        let vend = parse_spice_value(
            inner
                .next()
                .ok_or_else(|| FrontendError::ParseError("Missing vend in .dc command".into()))?
                .as_str(),
        )
        .ok_or_else(|| FrontendError::ParseError("Invalid vend value".into()))?;

        let vstep = parse_spice_value(
            inner
                .next()
                .ok_or_else(|| FrontendError::ParseError("Missing vstep in .dc command".into()))?
                .as_str(),
        )
        .ok_or_else(|| FrontendError::ParseError("Invalid vstep value".into()))?;

        let second_source = inner.next().map(Self::parse_second_dc_source).transpose()?;

        commands.push(SimulationCommand::Dc(
            Arc::from(source),
            vstart,
            vend,
            vstep,
            second_source,
        ));
        Ok(())
    }

    fn process_ac(
        &self,
        command: Pair<Rule>,
        commands: &mut Vec<SimulationCommand>,
    ) -> Result<(), FrontendError> {
        let mut values = command.into_inner();

        // Two accepted orders: standard ngspice `.ac <lin|dec|oct> <points>
        // <fstart> <fend>` and the legacy `.ac <fstart> <fend> <steps>
        // [option]`. The first token decides: a mode keyword means the
        // standard order, a number the legacy order.
        let first = values
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing .ac arguments".into()))?;
        let first_str = first.as_str();
        let standard = ACMode::try_from(first_str).is_ok();

        let (fstart, fend, step, mode) = if standard {
            let mode = ACMode::try_from(first_str)
                .map_err(|_| FrontendError::ParseError("Invalid AC mode".into()))?;
            Self::ac_std_values(&mut values, mode)?
        } else {
            let fstart = parse_ac_value(first_str, "fstart")?;
            Self::ac_legacy_values(&mut values, fstart)?
        };

        commands.push(SimulationCommand::Ac(AcSweep::new(
            fstart, fend, step, mode,
        )));
        Ok(())
    }

    /// Parse `<points> <fstart> <fend>` after a leading AC mode keyword.
    fn ac_std_values(
        values: &mut pest::iterators::Pairs<'_, Rule>,
        mode: ACMode,
    ) -> Result<(Numeric, Numeric, usize, ACMode), FrontendError> {
        let step = Self::ac_steps(values)?;
        let fstart = Self::ac_value(values)?;
        let fend = Self::ac_value(values)?;
        Ok((fstart, fend, step, mode))
    }

    /// Parse `<fend> <steps> [option]` after a leading fstart value.
    fn ac_legacy_values(
        values: &mut pest::iterators::Pairs<'_, Rule>,
        fstart: Numeric,
    ) -> Result<(Numeric, Numeric, usize, ACMode), FrontendError> {
        let fend = Self::ac_value(values)?;
        let step = Self::ac_steps(values)?;
        let mode = values.next().map(ac_mode).transpose()?.unwrap_or_default();
        Ok((fstart, fend, step, mode))
    }

    /// Parse one `.ac` frequency value from the pair stream.
    fn ac_value(values: &mut pest::iterators::Pairs<'_, Rule>) -> Result<Numeric, FrontendError> {
        let pair = values
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing frequency in .ac command".into()))?;
        parse_ac_value(pair.as_str(), "frequency")
    }

    /// Parse the `.ac` point count from the pair stream.
    fn ac_steps(values: &mut pest::iterators::Pairs<'_, Rule>) -> Result<usize, FrontendError> {
        values
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing step in .ac command".into()))?
            .as_str()
            .parse::<usize>()
            .map_err(|_| {
                FrontendError::ParseError("Invalid step value - must be an integer".into())
            })
    }

    fn process_noise(
        &self,
        command: Pair<Rule>,
        commands: &mut Vec<SimulationCommand>,
    ) -> Result<(), FrontendError> {
        let mut inner = command.into_inner();
        let out = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing .noise output".into()))?;
        let (output_node, output_ref) = Self::parse_noise_output(out)?;
        let src = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing .noise source".into()))?
            .as_str()
            .trim()
            .to_string();
        let mode = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing .noise sweep mode".into()))?;
        let mode = ACMode::try_from(mode.as_str())
            .map_err(|_| FrontendError::ParseError("Invalid .noise sweep mode".into()))?;
        let points = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing .noise point count".into()))?
            .as_str()
            .parse::<usize>()
            .map_err(|_| {
                FrontendError::ParseError("Invalid .noise point count - must be an integer".into())
            })?;
        let fstart = parse_ac_value(
            inner
                .next()
                .ok_or_else(|| FrontendError::ParseError("Missing .noise fstart".into()))?
                .as_str(),
            "fstart",
        )?;
        let fend = parse_ac_value(
            inner
                .next()
                .ok_or_else(|| FrontendError::ParseError("Missing .noise fstop".into()))?
                .as_str(),
            "fstop",
        )?;
        // Optional ptspersum is accepted for ngspice compatibility and ignored.
        let _ = inner.next();

        commands.push(SimulationCommand::Noise(NoiseSpec::new(
            Arc::from(output_node),
            output_ref.map(Arc::from),
            Arc::from(src),
            AcSweep::new(fstart, fend, points, mode),
        )));
        Ok(())
    }

    fn parse_noise_output(pair: Pair<Rule>) -> Result<(String, Option<String>), FrontendError> {
        let mut nodes = pair
            .into_inner()
            .filter(|p| p.as_rule() == Rule::CMD_NOISE_NODE)
            .map(|p| p.as_str().trim().to_string());
        let out = nodes
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing .noise output node".into()))?;
        let reference = nodes.next();
        Ok((out, reference))
    }

    fn process_tran(
        &self,
        command: Pair<Rule>,
        commands: &mut Vec<SimulationCommand>,
    ) -> Result<(), FrontendError> {
        let raw = command.as_str().to_string();
        let mut inner = command.into_inner();

        let tstep = parse_spice_value(
            inner
                .next()
                .ok_or_else(|| FrontendError::ParseError("Missing tstep in .tran command".into()))?
                .as_str(),
        )
        .ok_or_else(|| FrontendError::ParseError("Invalid tstep value".into()))?;

        let tstop = parse_spice_value(
            inner
                .next()
                .ok_or_else(|| FrontendError::ParseError("Missing tstop in .tran command".into()))?
                .as_str(),
        )
        .ok_or_else(|| FrontendError::ParseError("Invalid tstop value".into()))?;

        let uic = raw
            .split_whitespace()
            .any(|t| t.eq_ignore_ascii_case("uic"));
        commands.push(SimulationCommand::Tran(tstep, tstop, uic));
        Ok(())
    }

    fn process_out(
        &self,
        option: Pair<Rule>,
        options: &mut Vec<SimulationOption>,
    ) -> Result<(), FrontendError> {
        let nodes: Vec<Arc<str>> = option
            .into_inner()
            .map(|inner| Arc::from(out_target_node(inner.as_str())))
            .collect();

        if nodes.is_empty() {
            return Err(FrontendError::ParseError(
                "Empty .out directive - no nodes specified".into(),
            ));
        }

        options.push(SimulationOption::Out(nodes));
        Ok(())
    }

    fn process_temp(
        &self,
        command: Pair<Rule>,
        options: &mut Vec<SimulationOption>,
    ) -> Result<(), FrontendError> {
        let value = command
            .into_inner()
            .find(|pair| pair.as_rule() == Rule::VALUE)
            .ok_or_else(|| FrontendError::ParseError("Invalid .temp command format".to_string()))?
            .as_str()
            .parse::<Numeric>()
            .map_err(|e| FrontendError::ParseError(format!("Invalid .temp value: {e}")))?;
        options.push(SimulationOption::Temp(value));
        Ok(())
    }

    fn process_step(
        command: pest::iterators::Pair<'_, Rule>,
        steps: &mut Vec<crate::sim::commands::StepSpec>,
    ) -> Result<(), FrontendError> {
        let mut inner = command.into_inner();
        let name = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing .step target".into()))?
            .as_str()
            .trim()
            .to_string();
        let kind = inner
            .next()
            .ok_or_else(|| FrontendError::ParseError("Missing .step range/list".into()))?;
        let values = match kind.as_rule() {
            Rule::CMD_STEP_LIST => kind
                .into_inner()
                .map(|v| parse_step_list_value(v.as_str()))
                .collect::<Result<Vec<_>, _>>()?,
            Rule::CMD_STEP_RANGE => {
                let vals: Vec<String> = kind.into_inner().map(|v| v.as_str().to_string()).collect();
                let start = parse_required_step_value(&vals, 0, "start")?;
                let stop = parse_required_step_value(&vals, 1, "stop")?;
                let step = parse_required_step_value(&vals, 2, "step")?;
                sweep_values_inclusive(start, stop, step)?
            }
            _ => return Err(FrontendError::ParseError("Invalid .step syntax".into())),
        };
        if values.is_empty() {
            return Err(FrontendError::ParseError(".step produced no values".into()));
        }
        let target = if name.eq_ignore_ascii_case("temp") {
            crate::sim::commands::StepTarget::Temp
        } else {
            crate::sim::commands::StepTarget::Source(Arc::from(name))
        };
        steps.push(crate::sim::commands::StepSpec::new(target, values));
        Ok(())
    }

    fn process_options(
        &self,
        command: Pair<Rule>,
        options: &mut Vec<SimulationOption>,
    ) -> Result<(), FrontendError> {
        // Parse .options gmin=<value> rshunt=<value> temp=<value>
        // CMD_OPTIONS wraps its assignments in the CMD_OPTIONS_PARAMS
        // container - one `key=value` string per CMD_OPTIONS_PARAM child.
        // Processing the container's whole text would apply only the first
        // key (process_option takes the first prefix match), silently
        // dropping the rest.
        Self::option_assignments(command)
            .into_iter()
            .try_for_each(|param| Self::process_option(param.as_str(), options))?;
        Ok(())
    }

    /// Flattens the parsed `.options` command into its individual
    /// `key=value` assignment pairs.
    fn option_assignments<'a>(command: Pair<'a, Rule>) -> Vec<Pair<'a, Rule>> {
        command
            .into_inner()
            .flat_map(|pair| match pair.as_rule() {
                Rule::CMD_OPTIONS_PARAMS => pair.into_inner().collect::<Vec<_>>(),
                Rule::CMD_OPTIONS_PARAM => vec![pair],
                _ => Vec::new(),
            })
            .collect()
    }

    /// Parse a single `.options` entry and push it when recognized.
    fn process_option(
        param_str: &str,
        options: &mut Vec<SimulationOption>,
    ) -> Result<(), FrontendError> {
        let gmin = Self::parse_option_value(param_str, "gmin", "GMIN", SimulationOption::GMin)?;
        let rshunt =
            Self::parse_option_value(param_str, "rshunt", "RSHUNT", SimulationOption::RShunt)?;
        let temp = Self::parse_option_value(param_str, "temp", "TEMP", SimulationOption::Temp)?;
        let autotune = param_str
            .trim()
            .strip_prefix("autotune")
            .map(|rest| SimulationOption::autotune_from_flag(rest.strip_prefix('=')));
        if let Some(option) = gmin.or(rshunt).or(temp).or(autotune) {
            options.push(option);
        }
        Ok(())
    }

    /// Parse a `<prefix>=<value>` option, returning `None` if it does not match.
    fn parse_option_value(
        param_str: &str,
        prefix: &str,
        label: &str,
        wrap: impl Fn(Numeric) -> SimulationOption,
    ) -> Result<Option<SimulationOption>, FrontendError> {
        if !param_str.starts_with(prefix) {
            return Ok(None);
        }
        let Some(eq_pos) = param_str.find('=') else {
            return Ok(None);
        };
        let value_str = param_str[eq_pos + 1..].trim();
        let value = parse_spice_value(value_str).ok_or_else(|| {
            FrontendError::ParseError(format!("Invalid {label} value: {value_str}"))
        })?;
        Ok(Some(wrap(value)))
    }

}
