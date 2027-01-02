use super::*;

pub(super) fn lower_instance(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let base = inst.name.rsplit("__").next().unwrap_or(&inst.name);
    let prefix = base.chars().next().unwrap_or('R');
    match prefix {
        'R' => lower_resistor(ctx, inst),
        'C' => lower_capacitor(ctx, inst),
        'L' => lower_inductor(ctx, inst),
        'V' => lower_vsource(ctx, inst),
        'I' => lower_isource(ctx, inst),
        'E' => lower_vcvs(ctx, inst),
        'G' => lower_vccs(ctx, inst),
        'F' => lower_cccs(ctx, inst),
        'H' => lower_ccvs(ctx, inst),
        'D' => lower_diode(ctx, inst),
        'Q' => lower_bjt(ctx, inst),
        'M' => lower_mosfet(ctx, inst),
        'J' => lower_jfet(ctx, inst),
        'K' => lower_coupling(ctx, inst),
        'X' => lower_subckt_instance(ctx, inst),
        _ => Err(FrontendError::ParseError(format!(
            "unsupported device '{}' at line {} (not implemented in this slice)",
            inst.name, inst.line
        ))),
    }
}

pub(super) fn lower_resistor(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["p", "n"], &["th"], inst.line)?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T {
        let r = param_primary(ctx, &inst.params, "r", inst.line)?;
        let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::T)?;
        let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::T)?;
        ctx.store
            .push_element(&Element::Resistor(ResistorBundle::new(
                Arc::from(inst.name.as_str()),
                np,
                nn,
                r,
            )));
        return Ok(());
    }
    let r = param_primary(ctx, &inst.params, "r", inst.line)?;
    let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::E)?;
    let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::E)?;
    if let Some(thn) = ports.get("th") {
        let tc1 = param_num_opt(ctx, &inst.params, "tc1", inst.line)?.unwrap_or(0.0);
        let tc2 = param_num_opt(ctx, &inst.params, "tc2", inst.line)?.unwrap_or(0.0);
        let thv = resolve_node(ctx, thn, Dom::T)?;
        ctx.store
            .push_element(&Element::Resistor(ResistorBundle::new_thermal(
                Arc::from(inst.name.as_str()),
                np,
                nn,
                r,
                thv,
                tc1,
                tc2,
            )));
    } else {
        ctx.store
            .push_element(&Element::Resistor(ResistorBundle::new(
                Arc::from(inst.name.as_str()),
                np,
                nn,
                r,
            )));
    }
    Ok(())
}

pub(super) fn lower_capacitor(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["p", "n"], &["th"], inst.line)?;
    if ports.contains_key("th") {
        return Err(FrontendError::ParseError(format!(
            "th not supported for capacitor yet at line {}",
            inst.line
        )));
    }
    let dom = parse_dom(&inst.params, inst.line)?;
    let c = param_primary(ctx, &inst.params, "c", inst.line)?;
    let n0 = ports.get("p").unwrap().clone();
    let n1 = ports.get("n").unwrap().clone();
    if let Some(icv) = get_param(&inst.params, "ic") {
        let v = ctx.num(icv, inst.line)?;
        if n1 == "0" {
            ctx.ics
                .push(crate::frontends::InitialCondition::node(n0.as_str(), v));
        } else if n0 == "0" {
            ctx.ics
                .push(crate::frontends::InitialCondition::node(n1.as_str(), -v));
        } else {
            return Err(FrontendError::ParseError(format!(
                "capacitor {}: IC requires one node to be ground (4B1) at line {}",
                inst.name, inst.line
            )));
        }
    }
    let np = resolve_node(ctx, &n0, dom)?;
    let nn = resolve_node(ctx, &n1, dom)?;
    ctx.store
        .push_element(&Element::Capacitor(CapacitorBundle::new(
            Arc::from(inst.name.as_str()),
            np,
            nn,
            c,
        )));
    Ok(())
}

pub(super) fn lower_inductor(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["p", "n"], &["th"], inst.line)?;
    if ports.contains_key("th") {
        return Err(FrontendError::ParseError(format!(
            "th not supported for inductor yet at line {}",
            inst.line
        )));
    }
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T {
        return Err(FrontendError::ParseError(format!(
            "dom:t is forbidden for inductor at line {}",
            inst.line
        )));
    }
    let l = param_primary(ctx, &inst.params, "l", inst.line)?;
    let ic = get_param(&inst.params, "ic")
        .map(|icv| ctx.num(icv, inst.line))
        .transpose()?;
    let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::E)?;
    let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::E)?;
    let mut ind = InductorBundle::new(Arc::from(inst.name.as_str()), np, nn, l);
    if let Some(v) = ic {
        ind.previous_current = v;
    }
    ctx.store.push_element(&Element::Inductor(ind));
    Ok(())
}
pub(super) fn params_first_positional(
    ctx: &LCtx,
    params: &[ParamArg],
    line: usize,
) -> Result<Option<f64>, FrontendError> {
    match params.first() {
        Some(p) if p.key.is_none() => Ok(Some(ctx.num(&p.value, line)?)),
        _ => Ok(None),
    }
}

pub(super) fn call_arg<'a>(
    args: &'a [(Option<String>, Expr)],
    name: &str,
    pos: usize,
) -> Option<&'a Expr> {
    if let Some((_, e)) = args.iter().find(|(k, _)| k.as_deref() == Some(name)) {
        return Some(e);
    }
    args.get(pos)
        .and_then(|(k, e)| if k.is_none() { Some(e) } else { None })
}

pub(super) fn lower_v_pulse(
    ctx: &LCtx,
    name: &str,
    branch: crate::models::Variable,
    np: Option<crate::models::Variable>,
    nn: Option<crate::models::Variable>,
    args: &[(Option<String>, Expr)],
    line: usize,
) -> Result<Element, FrontendError> {
    let v1 = call_arg(args, "v1", 0)
        .ok_or_else(|| FrontendError::ParseError(format!("pulse missing v1 at line {line}")))?;
    let v2 = call_arg(args, "v2", 1)
        .ok_or_else(|| FrontendError::ParseError(format!("pulse missing v2 at line {line}")))?;
    let td = call_arg(args, "td", 2)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let tr = call_arg(args, "tr", 3)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let tf = call_arg(args, "tf", 4)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let pw = call_arg(args, "pw", 5)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let per = call_arg(args, "per", 6)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let b = VSourcePulseBundle::builder(Arc::from(name), branch)
        .nodes(np, nn)
        .initial_value(ctx.num(v1, line)?)
        .pulsed_value(ctx.num(v2, line)?)
        .delay_time(td)
        .rise_time(tr)
        .fall_time(tf)
        .pulse_width(pw)
        .period(per)
        .build();
    Ok(Element::VSourcePulse(b))
}

pub(super) fn lower_v_sin(
    ctx: &LCtx,
    name: &str,
    branch: crate::models::Variable,
    np: Option<crate::models::Variable>,
    nn: Option<crate::models::Variable>,
    args: &[(Option<String>, Expr)],
    line: usize,
) -> Result<Element, FrontendError> {
    let offset = call_arg(args, "offset", 0)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let amplitude = call_arg(args, "amplitude", 1)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let freq = call_arg(args, "freq", 2)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let delay = call_arg(args, "delay", 3)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let damping = call_arg(args, "damping", 4)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    if delay != 0.0 || damping != 0.0 {
        return Err(FrontendError::ParseError(format!(
            "sin delay/damping not supported by existing IR at line {line}"
        )));
    }
    let phase = call_arg(args, "phase", 5)
        .map(|e| ctx.num(e, line))
        .transpose()?
        .unwrap_or(0.0);
    let b = VSourceSinBundle::builder(Arc::from(name), branch)
        .nodes(np, nn)
        .dc_offset(offset)
        .amplitude(amplitude)
        .frequency(freq)
        .phase(phase)
        .build();
    Ok(Element::VSourceSin(b))
}

pub(super) fn pwl_point(ctx: &LCtx, it: &Expr, line: usize) -> Result<(f64, f64), FrontendError> {
    let Expr::Array(v) = it else {
        let msg = format!("pwl pair must be a tuple [t,v] at line {line}");
        return Err(FrontendError::ParseError(msg));
    };
    if v.len() != 2 {
        let msg = format!("pwl pair must have 2 values at line {line}");
        return Err(FrontendError::ParseError(msg));
    }
    Ok((ctx.num(&v[0], line)?, ctx.num(&v[1], line)?))
}

pub(super) fn pwl_points(
    ctx: &LCtx,
    args: &[(Option<String>, Expr)],
    line: usize,
) -> Result<Vec<(f64, f64)>, FrontendError> {
    let pairs = call_arg(args, "pairs", 0)
        .ok_or_else(|| FrontendError::ParseError(format!("pwl missing pairs at line {line}")))?;
    let items = match pairs {
        Expr::Array(v) => v,
        _ => {
            let msg = format!("pwl pairs must be an array at line {line}");
            return Err(FrontendError::ParseError(msg));
        }
    };
    if items.is_empty() {
        let msg = format!("pwl pairs must not be empty at line {line}");
        return Err(FrontendError::ParseError(msg));
    }
    items.iter().map(|it| pwl_point(ctx, it, line)).collect()
}

pub(super) fn lower_v_pwl(
    ctx: &LCtx,
    name: &str,
    branch: crate::models::Variable,
    np: Option<crate::models::Variable>,
    nn: Option<crate::models::Variable>,
    args: &[(Option<String>, Expr)],
    line: usize,
) -> Result<Element, FrontendError> {
    let points = pwl_points(ctx, args, line)?;
    Ok(Element::VSourcePwl(
        crate::models::VSourcePwlBundle::builder(Arc::from(name), branch)
            .nodes(np, nn)
            .points(points)
            .build(),
    ))
}

pub(super) fn lower_v_tran(
    ctx: &LCtx,
    name: &str,
    branch: crate::models::Variable,
    np: Option<crate::models::Variable>,
    nn: Option<crate::models::Variable>,
    expr: &Expr,
    line: usize,
) -> Result<Option<Element>, FrontendError> {
    let Expr::Call { name: fname, args } = expr else {
        return Ok(None);
    };
    match fname.as_str() {
        "pulse" => Ok(Some(lower_v_pulse(ctx, name, branch, np, nn, args, line)?)),
        "sin" => Ok(Some(lower_v_sin(ctx, name, branch, np, nn, args, line)?)),
        "pwl" => Ok(Some(lower_v_pwl(ctx, name, branch, np, nn, args, line)?)),
        _ => Err(FrontendError::ParseError(format!(
            "unknown waveform '{fname}' at line {line}"
        ))),
    }
}

pub(super) fn lower_vsource(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["p", "n"], &[], inst.line)?;
    let dom = parse_dom(&inst.params, inst.line)?;
    let name_arc = Arc::from(inst.name.as_str());
    if dom == Dom::T {
        if has_param(&inst.params, "dc")
            || has_param(&inst.params, "ac")
            || has_param(&inst.params, "tran")
        {
            return Err(FrontendError::ParseError(format!(
                "electrical source params not allowed with dom:t at line {}",
                inst.line
            )));
        }
        let temp = param_primary(ctx, &inst.params, "temp", inst.line)?;
        let idx = ctx.variables.len();
        let branch = VariableBuilder::with_index(idx).create_branch(
            &inst.name,
            Unit::Ampere,
            &mut ctx.var_map,
            &mut ctx.variables,
        );
        let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::T)?;
        let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::T)?;
        ctx.store
            .push_element(&Element::TempSource(TempSourceBundle::new(
                name_arc, branch, np, nn, temp,
            )));
        return Ok(());
    }
    let pos = params_first_positional(ctx, &inst.params, inst.line)
        .ok()
        .flatten();
    let dc = param_num_opt(ctx, &inst.params, "dc", inst.line)?
        .or(pos)
        .unwrap_or(0.0);
    let ac = param_num_opt(ctx, &inst.params, "ac", inst.line)?.unwrap_or(0.0);
    let idx = ctx.variables.len();
    let branch = VariableBuilder::with_index(idx).create_branch(
        &inst.name,
        Unit::Ampere,
        &mut ctx.var_map,
        &mut ctx.variables,
    );
    let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::E)?;
    let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::E)?;
    if let Some(tran) = get_param(&inst.params, "tran")
        && let Some(elem) = lower_v_tran(
            ctx,
            &inst.name,
            branch.clone(),
            np.clone(),
            nn.clone(),
            tran,
            inst.line,
        )?
    {
        ctx.store.push_element(&elem);
        return Ok(());
    }
    let acv = if ac == 0.0 { None } else { Some(ac) };
    ctx.store.push_element(&Element::VSource(VSourceBundle::new(
        name_arc, branch, np, nn, dc, acv,
    )));
    Ok(())
}

#[rustfmt::skip]
pub(super) fn lower_i_pulse(ctx: &LCtx, name: &str, np: Option<crate::models::Variable>, nn: Option<crate::models::Variable>, args: &[(Option<String>, Expr)], line: usize) -> Result<Element, FrontendError> {
    let v1 = call_arg(args, "v1", 0).ok_or_else(|| FrontendError::ParseError(format!("pulse missing v1 at line {line}")))?;
    let v2 = call_arg(args, "v2", 1).ok_or_else(|| FrontendError::ParseError(format!("pulse missing v2 at line {line}")))?;
    let td = call_arg(args, "td", 2).map(|e| ctx.num(e, line)).transpose()?.unwrap_or(0.0);
    let tr = call_arg(args, "tr", 3).map(|e| ctx.num(e, line)).transpose()?.unwrap_or(0.0);
    let tf = call_arg(args, "tf", 4).map(|e| ctx.num(e, line)).transpose()?.unwrap_or(0.0);
    let pw = call_arg(args, "pw", 5).map(|e| ctx.num(e, line)).transpose()?.unwrap_or(0.0);
    let per = call_arg(args, "per", 6).map(|e| ctx.num(e, line)).transpose()?.unwrap_or(0.0);
    let b = ISourcePulseBundle::builder(Arc::from(name)).nodes(np, nn).initial_value(ctx.num(v1, line)?).pulsed_value(ctx.num(v2, line)?).delay_time(td).rise_time(tr).fall_time(tf).pulse_width(pw).period(per).build();
    Ok(Element::ISourcePulse(b))
}
#[rustfmt::skip]
pub(super) fn lower_i_sin(ctx: &LCtx, name: &str, np: Option<crate::models::Variable>, nn: Option<crate::models::Variable>, args: &[(Option<String>, Expr)], line: usize) -> Result<Element, FrontendError> {
    let offset = call_arg(args, "offset", 0).map(|e| ctx.num(e, line)).transpose()?.unwrap_or(0.0);
    let amplitude = call_arg(args, "amplitude", 1).map(|e| ctx.num(e, line)).transpose()?.unwrap_or(0.0);
    let freq = call_arg(args, "freq", 2).map(|e| ctx.num(e, line)).transpose()?.unwrap_or(0.0);
    let phase = call_arg(args, "phase", 5).map(|e| ctx.num(e, line)).transpose()?.unwrap_or(0.0);
    let b = ISourceSinBundle::builder(Arc::from(name)).nodes(np, nn).dc_offset(offset).amplitude(amplitude).frequency(freq).phase(phase).build();
    Ok(Element::ISourceSin(b))
}
#[rustfmt::skip]
pub(super) fn lower_i_pwl(ctx: &LCtx, name: &str, np: Option<crate::models::Variable>, nn: Option<crate::models::Variable>, args: &[(Option<String>, Expr)], line: usize) -> Result<Element, FrontendError> {
    let points = pwl_points(ctx, args, line)?;
    Ok(Element::ISourcePwl(crate::models::ISourcePwlBundle::builder(Arc::from(name)).nodes(np, nn).points(points).build()))
}
#[rustfmt::skip]
pub(super) fn lower_i_tran(ctx: &LCtx, name: &str, np: Option<crate::models::Variable>, nn: Option<crate::models::Variable>, expr: &Expr, line: usize) -> Result<Option<Element>, FrontendError> {
    let Expr::Call { name: fname, args } = expr else { return Ok(None); };
    match fname.as_str() {
        "pulse" => Ok(Some(lower_i_pulse(ctx, name, np, nn, args, line)?)),
        "sin" => Ok(Some(lower_i_sin(ctx, name, np, nn, args, line)?)),
        "pwl" => Ok(Some(lower_i_pwl(ctx, name, np, nn, args, line)?)),
        _ => Err(FrontendError::ParseError(format!("unknown waveform '{fname}' at line {line}"))),
    }
}
#[rustfmt::skip]
pub(super) fn lower_isource(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["p", "n"], &[], inst.line)?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T {
        let pos = params_first_positional(ctx, &inst.params, inst.line).ok().flatten();
        let pwr = param_num_opt(ctx, &inst.params, "p", inst.line)?.or(pos)
            .ok_or_else(|| FrontendError::ParseError(format!("missing param 'p' at line {}", inst.line)))?;
        let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::T)?;
        let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::T)?;
        ctx.store.push_element(&Element::ISource(ISourceBundle::new(Arc::from(inst.name.as_str()), np, nn, pwr)));
        return Ok(());
    }
    let pos = params_first_positional(ctx, &inst.params, inst.line).ok().flatten();
    let dc = param_num_opt(ctx, &inst.params, "dc", inst.line)?.or(pos).unwrap_or(0.0);
    let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::E)?;
    let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::E)?;
    if let Some(tran) = get_param(&inst.params, "tran")
        && let Some(elem) = lower_i_tran(ctx, &inst.name, np.clone(), nn.clone(), tran, inst.line)?
    {
        ctx.store.push_element(&elem);
        return Ok(());
    }
    ctx.store.push_element(&Element::ISource(ISourceBundle::new(Arc::from(inst.name.as_str()), np, nn, dc)));
    Ok(())
}

#[rustfmt::skip]
pub(super) fn lower_vcvs(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["p","n","cp","cn"], &[], inst.line)?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T { return Err(FrontendError::ParseError(format!("dom:t is forbidden for VCVS at line {}", inst.line))); }
    let gain = param_primary(ctx, &inst.params, "gain", inst.line)?;
    let idx = ctx.variables.len();
    let branch = VariableBuilder::with_index(idx).create_branch(&inst.name, Unit::Ampere, &mut ctx.var_map, &mut ctx.variables);
    let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::E)?;
    let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::E)?;
    let cp = resolve_node(ctx, ports.get("cp").unwrap(), Dom::E)?;
    let cn = resolve_node(ctx, ports.get("cn").unwrap(), Dom::E)?;
    ctx.store.push_element(&Element::VCVS(VCVSBundle::new(Arc::from(inst.name.as_str()), branch, np, nn, cp, cn, Some(VCVSOptions { gain }))));
    Ok(())
}

#[rustfmt::skip]
pub(super) fn lower_vccs(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["p","n","cp","cn"], &[], inst.line)?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T { return Err(FrontendError::ParseError(format!("dom:t is forbidden for VCCS at line {}", inst.line))); }
    let gm = param_primary(ctx, &inst.params, "gm", inst.line)?;
    let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::E)?;
    let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::E)?;
    let cp = resolve_node(ctx, ports.get("cp").unwrap(), Dom::E)?;
    let cn = resolve_node(ctx, ports.get("cn").unwrap(), Dom::E)?;
    ctx.store.push_element(&Element::VCCS(VCCSBundle::new(Arc::from(inst.name.as_str()), np, nn, cp, cn, Some(VCCSOptions { transconductance: gm }))));
    Ok(())
}

#[rustfmt::skip]
pub(super) fn find_branch_var(ctx: &LCtx, ctrl: &str, line: usize) -> Result<crate::models::Variable, FrontendError> {
    let key = format!("{ctrl}#branch");
    ctx.var_map.get(key.as_str()).map(|idx| ctx.variables[*idx].clone())
        .ok_or_else(|| FrontendError::ParseError(format!("unknown controlling source '{ctrl}' at line {line}")))
}

#[rustfmt::skip]
pub(super) fn lower_cccs(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["p","n"], &[], inst.line)?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T { return Err(FrontendError::ParseError(format!("dom:t is forbidden for CCCS at line {}", inst.line))); }
    let ctrl = get_param(&inst.params, "ctrl").ok_or_else(|| FrontendError::ParseError(format!("missing ctrl at line {}", inst.line))).and_then(|e| expr_as_ident(e, inst.line))?;
    let gain = param_primary(ctx, &inst.params, "gain", inst.line)?;
    let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::E)?;
    let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::E)?;
    let cb = find_branch_var(ctx, &ctrl, inst.line)?;
    ctx.store.push_element(&Element::CCCS(CCCSBundle::new(Arc::from(inst.name.as_str()), np, nn, Some(cb), Some(CCCSOptions { gain }))));
    Ok(())
}

#[rustfmt::skip]
pub(super) fn lower_ccvs(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["p","n"], &[], inst.line)?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T { return Err(FrontendError::ParseError(format!("dom:t is forbidden for CCVS at line {}", inst.line))); }
    let ctrl = get_param(&inst.params, "ctrl").ok_or_else(|| FrontendError::ParseError(format!("missing ctrl at line {}", inst.line))).and_then(|e| expr_as_ident(e, inst.line))?;
    let gain = param_primary(ctx, &inst.params, "gain", inst.line)?;
    let idx = ctx.variables.len();
    let branch = VariableBuilder::with_index(idx).create_branch(&inst.name, Unit::Ampere, &mut ctx.var_map, &mut ctx.variables);
    let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::E)?;
    let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::E)?;
    let cb = find_branch_var(ctx, &ctrl, inst.line)?;
    ctx.store.push_element(&Element::CCVS(CCVSBundle::new(Arc::from(inst.name.as_str()), branch, np, nn, Some(cb), Some(CCVSOptions { gain }))));
    Ok(())
}

pub(super) fn reject_primary_sugar(inst: &InstanceStmt, kind: &str) -> Result<(), FrontendError> {
    if inst.params.first().is_some_and(|p| p.key.is_none()) {
        return Err(FrontendError::ParseError(format!(
            "primary sugar not allowed for {kind} at line {}",
            inst.line
        )));
    }
    Ok(())
}

pub(super) fn lower_bjt(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["c", "b", "e"], &["s", "th"], inst.line)?;
    let allowed = [
        "model", "is", "bf", "nf", "br", "nr", "vaf", "var", "rb", "re", "rc", "cje", "cjc", "dom",
    ];
    let bad = inst
        .params
        .iter()
        .find_map(|p| p.key.as_ref().filter(|k| !allowed.iter().any(|a| a == *k)));
    if let Some(k) = bad {
        return Err(FrontendError::ParseError(format!(
            "unknown BJT parameter '{k}' at line {}",
            inst.line
        )));
    }
    if ports.contains_key("th") {
        return Err(FrontendError::ParseError(format!(
            "th not supported for BJT yet at line {}",
            inst.line
        )));
    }
    if ports.contains_key("s") {
        return Err(FrontendError::ParseError(format!(
            "substrate port not supported for BJT yet at line {}",
            inst.line
        )));
    }
    reject_primary_sugar(&inst, "BJT")?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T {
        return Err(FrontendError::ParseError(format!(
            "dom:t is forbidden for BJT at line {}",
            inst.line
        )));
    }
    let nc = resolve_node(ctx, ports.get("c").unwrap(), Dom::E)?;
    let nb = resolve_node(ctx, ports.get("b").unwrap(), Dom::E)?;
    let ne = resolve_node(ctx, ports.get("e").unwrap(), Dom::E)?;
    let model_name_str = get_param(&inst.params, "model")
        .map(|e| expr_as_ident(e, inst.line))
        .transpose()?;
    let model_params = model_name_str.as_ref().and_then(|n| ctx.models.get(n));
    if let Some(n) = &model_name_str
        && model_params.is_none()
    {
        let msg = format!("unknown model '{n}' at line {}", inst.line);
        return Err(FrontendError::ParseError(msg));
    }
    if let Some(mp) = model_params
        && !matches!(mp.model_type, ModelType::Npn | ModelType::Pnp)
    {
        return Err(FrontendError::ParseError(format!(
            "model kind mismatch for BJT at line {}",
            inst.line
        )));
    }
    if let Some(n) = &model_name_str
        && model_params.is_none()
    {
        let msg = format!("unknown model '{n}' at line {}", inst.line);
        return Err(FrontendError::ParseError(msg));
    }
    let model_name = model_name_str.map(|s| Arc::from(s.as_str()));
    let mut opts = crate::models::bjt::bjt0::Bjt0Options::default();
    if let Some(v) = model_params.and_then(|m| m.get("is")) {
        opts.is = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("bf")) {
        opts.beta = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("nf")) {
        opts.n = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("br")) {
        opts.br = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("nr")) {
        opts.nr = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("vaf")) {
        opts.early_voltage = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("var")) {
        opts.var = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("rb")) {
        opts.rb = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.get("re")) {
        opts.re = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.get("rc")) {
        opts.rc = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.get("cje")) {
        opts.cje = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.get("cjc")) {
        opts.cjc = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "is", inst.line)? {
        opts.is = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "bf", inst.line)? {
        opts.beta = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "nf", inst.line)? {
        opts.n = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "br", inst.line)? {
        opts.br = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "nr", inst.line)? {
        opts.nr = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "vaf", inst.line)? {
        opts.early_voltage = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "var", inst.line)? {
        opts.var = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "rb", inst.line)? {
        opts.rb = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "re", inst.line)? {
        opts.re = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "rc", inst.line)? {
        opts.rc = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "cje", inst.line)? {
        opts.cje = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "cjc", inst.line)? {
        opts.cjc = Some(v);
    }
    ctx.store.push_element(&Element::Bjt0(Bjt0Bundle::new(
        Arc::from(inst.name.as_str()),
        nb,
        nc,
        ne,
        Some(opts),
        model_name,
    )));
    Ok(())
}

pub(super) fn lower_mosfet(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["d", "g", "s", "b"], &["th"], inst.line)?;
    let allowed = [
        "model", "w", "l", "vto", "kp", "lambda", "gamma", "phi", "dom",
    ];
    let bad = inst
        .params
        .iter()
        .find_map(|p| p.key.as_ref().filter(|k| !allowed.iter().any(|a| a == *k)));
    if let Some(k) = bad {
        return Err(FrontendError::ParseError(format!(
            "unknown MOSFET parameter '{k}' at line {}",
            inst.line
        )));
    }
    if ports.contains_key("th") {
        return Err(FrontendError::ParseError(format!(
            "th not supported for MOSFET yet at line {}",
            inst.line
        )));
    }
    reject_primary_sugar(&inst, "MOSFET")?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T {
        return Err(FrontendError::ParseError(format!(
            "dom:t is forbidden for MOSFET at line {}",
            inst.line
        )));
    }
    let nd = resolve_node(ctx, ports.get("d").unwrap(), Dom::E)?;
    let ng = resolve_node(ctx, ports.get("g").unwrap(), Dom::E)?;
    let ns = resolve_node(ctx, ports.get("s").unwrap(), Dom::E)?;
    let nb = resolve_node(ctx, ports.get("b").unwrap(), Dom::E)?;
    let model_name = get_param(&inst.params, "model")
        .map(|e| expr_as_ident(e, inst.line))
        .transpose()?;
    let model_params = model_name.as_ref().and_then(|n| ctx.models.get(n));
    let mut opts = crate::models::mosfet::mos0::Mos0Options::default();
    if let Some(n) = &model_name
        && model_params.is_none()
    {
        let msg = format!("unknown model '{n}' at line {}", inst.line);
        return Err(FrontendError::ParseError(msg));
    }
    if let Some(mp) = model_params
        && !matches!(mp.model_type, ModelType::Nmos | ModelType::Pmos)
    {
        return Err(FrontendError::ParseError(format!(
            "model kind mismatch for MOSFET at line {}",
            inst.line
        )));
    }

    if let Some(v) = model_params.and_then(|m| m.get("w")) {
        opts.width = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("l")) {
        opts.length = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("kp")) {
        opts.kp = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("vto")) {
        opts.vt0 = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("lambda")) {
        opts.lambda = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.get("gamma")) {
        opts.gamma = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.get("phi")) {
        opts.phi = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "w", inst.line)? {
        opts.width = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "l", inst.line)? {
        opts.length = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "kp", inst.line)? {
        opts.kp = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "vto", inst.line)? {
        opts.vt0 = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "lambda", inst.line)? {
        opts.lambda = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "gamma", inst.line)? {
        opts.gamma = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "phi", inst.line)? {
        opts.phi = v;
    }
    let mut m = Mos0Bundle::new(Arc::from(inst.name.as_str()), ng, nd, ns, nb, Some(opts));
    m.set_model_name(model_name.map(|s| Arc::from(s.as_str())));
    ctx.store.push_element(&Element::Mos0(m));
    Ok(())
}

pub(super) fn lower_jfet(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["d", "g", "s"], &["th"], inst.line)?;
    let allowed = ["model", "beta", "vto", "lambda", "kf", "af", "dom"];
    let bad = inst
        .params
        .iter()
        .find_map(|p| p.key.as_ref().filter(|k| !allowed.iter().any(|a| a == *k)));
    if let Some(k) = bad {
        return Err(FrontendError::ParseError(format!(
            "unknown JFET parameter '{k}' at line {}",
            inst.line
        )));
    }
    if ports.contains_key("th") {
        return Err(FrontendError::ParseError(format!(
            "th not supported for JFET yet at line {}",
            inst.line
        )));
    }
    reject_primary_sugar(&inst, "JFET")?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T {
        return Err(FrontendError::ParseError(format!(
            "dom:t is forbidden for JFET at line {}",
            inst.line
        )));
    }
    let nd = resolve_node(ctx, ports.get("d").unwrap(), Dom::E)?;
    let ng = resolve_node(ctx, ports.get("g").unwrap(), Dom::E)?;
    let ns = resolve_node(ctx, ports.get("s").unwrap(), Dom::E)?;
    let model_name = get_param(&inst.params, "model")
        .map(|e| expr_as_ident(e, inst.line))
        .transpose()?;
    let model_params = model_name.as_ref().and_then(|n| ctx.models.get(n));
    let mut opts = JfetOptions::default();
    if let Some(n) = &model_name
        && model_params.is_none()
    {
        let msg = format!("unknown model '{n}' at line {}", inst.line);
        return Err(FrontendError::ParseError(msg));
    }
    if let Some(mp) = model_params
        && !matches!(mp.model_type, ModelType::Nfet | ModelType::Pfet)
    {
        return Err(FrontendError::ParseError(format!(
            "model kind mismatch for JFET at line {}",
            inst.line
        )));
    }

    if let Some(v) = model_params.and_then(|m| m.get("beta")) {
        opts.beta = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("vto")) {
        opts.vto = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("lambda")) {
        opts.lambda = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("is")) {
        opts.is = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("n")) {
        opts.n = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("cgd")) {
        opts.cgd = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("cgs")) {
        opts.cgs = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "beta", inst.line)? {
        opts.beta = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "vto", inst.line)? {
        opts.vto = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "lambda", inst.line)? {
        opts.lambda = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "is", inst.line)? {
        opts.is = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "n", inst.line)? {
        opts.n = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "cgd", inst.line)? {
        opts.cgd = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "cgs", inst.line)? {
        opts.cgs = v;
    }
    ctx.store
        .push_element(&Element::Jfet0(Jfet0Bundle::with_indices(
            Arc::from(inst.name.as_str()),
            nd,
            ng,
            ns,
            ChannelType::NChannel,
            opts,
            model_name.map(|s| Arc::from(s.as_str())),
        )));
    Ok(())
}

pub(super) fn lower_diode(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["a", "c"], &["th"], inst.line)?;
    let allowed = [
        "model", "is", "n", "rs", "bv", "ibv", "cjo", "vj", "m", "tt", "eg", "xti", "tnom", "ikf",
        "isr", "nr", "kf", "af", "dom",
    ];
    let bad = inst
        .params
        .iter()
        .find_map(|p| p.key.as_ref().filter(|k| !allowed.iter().any(|a| a == *k)));
    if let Some(k) = bad {
        return Err(FrontendError::ParseError(format!(
            "unknown diode parameter '{k}' at line {}",
            inst.line
        )));
    }
    if ports.contains_key("th") {
        return Err(FrontendError::ParseError(format!(
            "th not supported for diode yet at line {}",
            inst.line
        )));
    }
    reject_primary_sugar(&inst, "diode")?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T {
        return Err(FrontendError::ParseError(format!(
            "dom:t is forbidden for diode at line {}",
            inst.line
        )));
    }
    let na = resolve_node(ctx, ports.get("a").unwrap(), Dom::E)?;
    let nc = resolve_node(ctx, ports.get("c").unwrap(), Dom::E)?;
    let model_name = get_param(&inst.params, "model")
        .map(|e| expr_as_ident(e, inst.line))
        .transpose()?;
    let model_params = model_name.as_ref().and_then(|n| ctx.models.get(n));
    if let Some(n) = &model_name
        && model_params.is_none()
    {
        let msg = format!("unknown model '{n}' at line {}", inst.line);
        return Err(FrontendError::ParseError(msg));
    }
    if let Some(mp) = model_params
        && mp.model_type != ModelType::Diode
    {
        let msg = format!("model kind mismatch for diode at line {}", inst.line);
        return Err(FrontendError::ParseError(msg));
    }
    let mut opts = crate::models::diode::DiodeOptions::default();
    if let Some(v) = model_params.and_then(|m| m.get("is")) {
        opts.is = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("n")) {
        opts.n = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("rs")) {
        opts.rs = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.get("bv")) {
        opts.bv = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.get("ibv")) {
        opts.ibv = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.get("cjo")) {
        opts.cjo = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("vj")) {
        opts.vj = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("m")) {
        opts.m = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("tt")) {
        opts.tt = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("eg")) {
        opts.eg = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("xti")) {
        opts.xti = v;
    }
    if let Some(v) = model_params.and_then(|m| m.get("kf")) {
        opts.kf = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.get("af")) {
        opts.af = Some(v);
    }
    if let Some(v) = model_params.and_then(|m| m.get("tnom")) {
        opts.tnom = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "is", inst.line)? {
        opts.is = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "n", inst.line)? {
        opts.n = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "rs", inst.line)? {
        opts.rs = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "bv", inst.line)? {
        opts.bv = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "ibv", inst.line)? {
        opts.ibv = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "cjo", inst.line)? {
        opts.cjo = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "vj", inst.line)? {
        opts.vj = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "m", inst.line)? {
        opts.m = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "tt", inst.line)? {
        opts.tt = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "tnom", inst.line)? {
        opts.tnom = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "eg", inst.line)? {
        opts.eg = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "xti", inst.line)? {
        opts.xti = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "tnom", inst.line)? {
        opts.tnom = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "ikf", inst.line)? {
        opts.ikf = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "isr", inst.line)? {
        opts.isr = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "nr", inst.line)? {
        opts.nr = v;
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "kf", inst.line)? {
        opts.kf = Some(v);
    }
    if let Some(v) = param_num_opt(ctx, &inst.params, "af", inst.line)? {
        opts.af = Some(v);
    }
    ctx.store.push_element(&Element::Diode(DiodeBundle::new(
        Arc::from(inst.name.as_str()),
        na,
        nc,
        Some(opts),
        model_name.map(|s| Arc::from(s.as_str())),
    )));
    Ok(())
}

#[rustfmt::skip]
pub(super) fn lower_subckt_instance(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let subckt_name = get_param(&inst.params, "subckt")
        .ok_or_else(|| FrontendError::ParseError(format!("missing subckt param at line {}", inst.line)))
        .and_then(|e| expr_as_ident(e, inst.line))?;
    let def = ctx.subckt_defs.get(&subckt_name).cloned()
        .ok_or_else(|| FrontendError::ParseError(format!("unknown subckt '{subckt_name}' at line {}", inst.line)))?;
    let sig: Vec<&str> = def.ports.iter().map(|s| s.as_str()).collect();
    let mut bound: HashMap<String, String> = HashMap::new();
    let mut seen_named = false;
    let mut pos = 0usize;
    inst.ports.iter().try_for_each(|p| -> Result<(), FrontendError> {
        if let Some(name) = &p.name {
            seen_named = true;
            if !sig.iter().any(|s| s == name) { return Err(FrontendError::ParseError(format!("unknown subckt port '{name}' at line {}", p.line))); }
            if bound.contains_key(name) { return Err(FrontendError::ParseError(format!("duplicate subckt port '{name}' at line {}", p.line))); }
            bound.insert(name.clone(), p.value.clone());
            return Ok(());
        }
        if seen_named { return Err(FrontendError::ParseError(format!("positional port after named port at line {}", p.line))); }
        if pos >= sig.len() { return Err(FrontendError::ParseError(format!("too many ports at line {}", p.line))); }
        bound.insert(sig[pos].to_string(), p.value.clone());
        pos += 1;
        Ok(())
    })?;
    sig.iter().try_for_each(|req| {
        if bound.contains_key(*req) { Ok(()) } else { Err(FrontendError::ParseError(format!("missing port '{req}' at line {}", inst.line))) }
    })?;
    let mut node_map = HashMap::new();
    node_map.insert("0".to_string(), "0".to_string());
    bound.into_iter().try_for_each(|(k, v)| -> Result<(), FrontendError> { node_map.insert(k, v); Ok(()) })?;
    let mut local_scope = ctx.scope.clone();
    collect_subckt_defaults(&def, &mut local_scope, &inst.line)?;
    apply_subckt_overrides(ctx, &inst, &mut local_scope)?;
    let saved_scope = ctx.scope.clone();
    ctx.scope = local_scope;
    let mut model_map: HashMap<String, String> = HashMap::new();
    let mut subckt_map: HashMap<String, String> = HashMap::new();
    let res = def.body.iter().cloned().try_for_each(|stmt| {
        lower_subckt_stmt(ctx, &inst.name, &node_map, &mut model_map, &mut subckt_map, stmt)
    });
    ctx.scope = saved_scope;
    res
}
pub(super) fn collect_subckt_defaults(
    def: &SubcktStmt,
    scope: &mut HashMap<String, f64>,
    line: &usize,
) -> Result<(), FrontendError> {
    let base = if def.line == 0 { *line } else { def.line };
    def.body.iter().try_for_each(|s| {
        if let Stmt::Param {
            key,
            value,
            line: pline,
        } = s
        {
            let use_line = if *pline == 0 { base } else { *pline };
            let v = eval_expr(value, scope, use_line)?;
            scope.insert(key.clone(), v);
        }
        Ok(())
    })
}

pub(super) fn apply_subckt_overrides(
    ctx: &LCtx,
    inst: &InstanceStmt,
    scope: &mut HashMap<String, f64>,
) -> Result<(), FrontendError> {
    inst.params
        .iter()
        .try_for_each(|p| -> Result<(), FrontendError> {
            let Some(key) = p.key.as_ref() else {
                return Ok(());
            };
            if key == "subckt" {
                return Ok(());
            }
            let v = ctx.num(&p.value, inst.line)?;
            scope.insert(key.clone(), v);
            Ok(())
        })
}

pub(super) fn map_node(name: &str, inst_name: &str, node_map: &HashMap<String, String>) -> String {
    if name == "0" {
        return "0".to_string();
    }
    if let Some(mapped) = node_map.get(name) {
        return mapped.clone();
    }
    format!("{inst_name}__{name}")
}

pub(super) fn rewrite_inst(
    inst: &InstanceStmt,
    inst_name: &str,
    node_map: &HashMap<String, String>,
) -> InstanceStmt {
    let mut out = inst.clone();
    out.name = format!("{inst_name}__{}", inst.name);
    out.ports = inst
        .ports
        .iter()
        .map(|p| PortArg {
            name: p.name.clone(),
            value: map_node(&p.value, inst_name, node_map),
            line: p.line,
        })
        .collect();
    out
}

pub(super) fn rewrite_model_ref(
    inst: &InstanceStmt,
    model_map: &HashMap<String, String>,
) -> InstanceStmt {
    let mut out = inst.clone();
    out.params = out
        .params
        .into_iter()
        .map(|mut p| {
            if p.key.as_deref() == Some("model")
                && let Expr::Ident(name) = &p.value
                && let Some(mapped) = model_map.get(name)
            {
                p.value = Expr::Ident(mapped.clone());
            }
            p
        })
        .collect();
    out
}

pub(super) fn rewrite_subckt_ref(
    inst: &InstanceStmt,
    subckt_map: &HashMap<String, String>,
) -> InstanceStmt {
    let mut out = inst.clone();
    out.params = out
        .params
        .into_iter()
        .map(|mut p| {
            if p.key.as_deref() == Some("subckt")
                && let Expr::Ident(name) = &p.value
                && let Some(mapped) = subckt_map.get(name)
            {
                p.value = Expr::Ident(mapped.clone());
            }
            p
        })
        .collect();
    out
}

pub(super) fn lower_subckt_stmt(
    ctx: &mut LCtx,
    inst_name: &str,
    node_map: &HashMap<String, String>,
    model_map: &mut HashMap<String, String>,
    subckt_map: &mut HashMap<String, String>,
    stmt: Stmt,
) -> Result<(), FrontendError> {
    match stmt {
        Stmt::Param { .. } => Ok(()),
        Stmt::Model(mut m) => {
            let local = m.name.clone();
            let renamed = format!("{inst_name}__{}", m.name);
            m.name = renamed.clone();
            model_map.insert(local, renamed);
            lower_model(ctx, m)
        }
        Stmt::Instance(inst) => {
            let rewritten = rewrite_inst(
                &rewrite_subckt_ref(&rewrite_model_ref(&inst, model_map), subckt_map),
                inst_name,
                node_map,
            );
            lower_instance(ctx, rewritten)
        }
        Stmt::Subckt(mut sc) => {
            let local = sc.name.clone();
            let renamed = format!("{inst_name}__{}", sc.name);
            sc.name = renamed.clone();
            subckt_map.insert(local, renamed.clone());
            ctx.subckt_defs.insert(renamed, sc);
            Ok(())
        }
        Stmt::Option { .. } | Stmt::Sim(_) | Stmt::Step(_) | Stmt::Ic { .. } => Err(
            FrontendError::ParseError("sim/step/ic/option not allowed inside subckt".into()),
        ),
    }
}

pub(super) fn lower_coupling(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T {
        return Err(FrontendError::ParseError(format!(
            "dom:t is forbidden for K at line {}",
            inst.line
        )));
    }
    if !inst.ports.is_empty() {
        return Err(FrontendError::ParseError(format!(
            "K must not have ports at line {}",
            inst.line
        )));
    }
    let l1 = get_param(&inst.params, "l1")
        .ok_or_else(|| FrontendError::ParseError(format!("missing l1 at line {}", inst.line)))
        .and_then(|e| expr_as_ident(e, inst.line))?;
    let l2 = get_param(&inst.params, "l2")
        .ok_or_else(|| FrontendError::ParseError(format!("missing l2 at line {}", inst.line)))
        .and_then(|e| expr_as_ident(e, inst.line))?;
    let k = param_num(ctx, &inst.params, "k", inst.line)?;
    ctx.store
        .push_element(&Element::CoupledInductors(CoupledInductorsBundle::new(
            Arc::from(inst.name.as_str()),
            Arc::from(l1.as_str()),
            Arc::from(l2.as_str()),
            k,
        )));
    Ok(())
}
pub(super) fn lower_sim(ctx: &mut LCtx, sim: SimStmt) -> Result<(), FrontendError> {
    match sim.kind.as_str() {
        "op" => {
            ctx.commands.push(SimulationCommand::Op);
            Ok(())
        }
        "tran" => lower_sim_tran(ctx, &sim),
        "dc" => lower_sim_dc(ctx, &sim),
        "ac" => lower_sim_ac(ctx, &sim),
        "noise" => lower_sim_noise(ctx, &sim),
        _ => Err(FrontendError::ParseError(format!(
            "unknown sim kind '{}' at line {}",
            sim.kind, sim.line
        ))),
    }
}

#[rustfmt::skip]
pub(super) fn lower_sim_tran(ctx: &mut LCtx, sim: &SimStmt) -> Result<(), FrontendError> {
    let mut tstep = None;
    let mut tstop = None;
    sim.params.iter().try_for_each(|p| -> Result<(), FrontendError> {
        let k = p.key.clone().ok_or_else(|| FrontendError::ParseError(format!("tran params must be named at line {}", sim.line)))?;
        match k.as_str() {
            "tstep" => { tstep = Some(ctx.num(&p.value, sim.line)?); Ok(()) }
            "tstop" => { tstop = Some(ctx.num(&p.value, sim.line)?); Ok(()) }
            "uic" | "tstart" | "maxstep" => { let _ = ctx.num(&p.value, sim.line).ok(); Ok(()) }
            _ => Err(FrontendError::ParseError(format!("unknown tran param '{k}' at line {}", sim.line))),
        }
    })?;
    let tstep = tstep.ok_or_else(|| FrontendError::ParseError(format!("missing tstep at line {}", sim.line)))?;
    let tstop = tstop.ok_or_else(|| FrontendError::ParseError(format!("missing tstop at line {}", sim.line)))?;
    ctx.commands.push(SimulationCommand::Tran(tstep, tstop, false));
    Ok(())
}

#[rustfmt::skip]
pub(super) fn lower_sim_dc(ctx: &mut LCtx, sim: &SimStmt) -> Result<(), FrontendError> {
    let mut src=None; let mut start=None; let mut stop=None; let mut step=None;
    let mut src2=None; let mut start2=None; let mut stop2=None; let mut step2=None;
    sim.params.iter().try_for_each(|p| -> Result<(), FrontendError> {
        let k = p.key.clone().ok_or_else(|| FrontendError::ParseError(format!("dc params must be named at line {}", sim.line)))?;
        match k.as_str() {
            "src" => { src = Some(expr_as_ident(&p.value, sim.line)?); Ok(()) }
            "start" => { start = Some(ctx.num(&p.value, sim.line)?); Ok(()) }
            "stop" => { stop = Some(ctx.num(&p.value, sim.line)?); Ok(()) }
            "step" => { step = Some(ctx.num(&p.value, sim.line)?); Ok(()) }
            "src2" => { src2 = Some(expr_as_ident(&p.value, sim.line)?); Ok(()) }
            "start2" => { start2 = Some(ctx.num(&p.value, sim.line)?); Ok(()) }
            "stop2" => { stop2 = Some(ctx.num(&p.value, sim.line)?); Ok(()) }
            "step2" => { step2 = Some(ctx.num(&p.value, sim.line)?); Ok(()) }
            _ => Err(FrontendError::ParseError(format!("unknown dc param '{k}' at line {}", sim.line))),
        }
    })?;
    let second = match (src2, start2, stop2, step2) {
        (None,None,None,None) => None,
        (Some(s2), Some(a2), Some(b2), Some(c2)) => Some((Arc::from(s2.as_str()), a2, b2, c2)),
        _ => return Err(FrontendError::ParseError(format!("incomplete src2 sweep at line {}", sim.line))),
    };
    let src = Arc::from(src.ok_or_else(|| FrontendError::ParseError("missing dc src".into()))?.as_str());
    ctx.commands.push(SimulationCommand::Dc(src, start.unwrap_or(0.0), stop.unwrap_or(0.0), step.unwrap_or(1.0), second));
    Ok(())
}

#[rustfmt::skip]
pub(super) fn parse_mode(mode: &str) -> Result<ACMode, FrontendError> {
    match mode {
        "dec" => Ok(ACMode::Dec),
        "lin" => Ok(ACMode::Lin),
        "oct" => Ok(ACMode::Oct),
        _ => Err(FrontendError::ParseError(format!("unknown ac mode '{mode}'"))),
    }
}

#[rustfmt::skip]
pub(super) fn lower_sim_ac(ctx: &mut LCtx, sim: &SimStmt) -> Result<(), FrontendError> {
    let mut mode="dec".to_string(); let mut points=10.0; let mut fstart=1.0; let mut fstop=1.0;
    sim.params.iter().try_for_each(|p| -> Result<(), FrontendError> {
        let k = p.key.clone().ok_or_else(|| FrontendError::ParseError(format!("ac params must be named at line {}", sim.line)))?;
        match k.as_str() {
            "mode" => { mode = expr_as_ident(&p.value, sim.line)?; Ok(()) }
            "points" => { points = ctx.num(&p.value, sim.line)?; Ok(()) }
            "fstart" => { fstart = ctx.num(&p.value, sim.line)?; Ok(()) }
            "fstop" => { fstop = ctx.num(&p.value, sim.line)?; Ok(()) }
            _ => Err(FrontendError::ParseError(format!("unknown ac param '{k}' at line {}", sim.line))),
        }
    })?;
    let sweep = AcSweep { fstart, fend: fstop, steps: points as usize, mode: parse_mode(&mode)? };
    ctx.commands.push(SimulationCommand::Ac(sweep));
    Ok(())
}

#[rustfmt::skip]
pub(super) fn lower_sim_noise(ctx: &mut LCtx, sim: &SimStmt) -> Result<(), FrontendError> {
    let mut out=None; let mut src=None; let mut mode="dec".to_string(); let mut points=10.0; let mut fstart=1.0; let mut fstop=1.0;
    sim.params.iter().try_for_each(|p| -> Result<(), FrontendError> {
        let k = p.key.clone().ok_or_else(|| FrontendError::ParseError(format!("noise params must be named at line {}", sim.line)))?;
        match k.as_str() {
            "out" => { out = Some(expr_as_ident(&p.value, sim.line)?); Ok(()) }
            "ref" => { let _ = expr_as_ident(&p.value, sim.line)?; Ok(()) }
            "src" => { src = Some(expr_as_ident(&p.value, sim.line)?); Ok(()) }
            "mode" => { mode = expr_as_ident(&p.value, sim.line)?; Ok(()) }
            "points" => { points = ctx.num(&p.value, sim.line)?; Ok(()) }
            "fstart" => { fstart = ctx.num(&p.value, sim.line)?; Ok(()) }
            "fstop" => { fstop = ctx.num(&p.value, sim.line)?; Ok(()) }
            "ptspersum" => { let _ = ctx.num(&p.value, sim.line)?; Ok(()) }
            _ => Err(FrontendError::ParseError(format!("unknown noise param '{k}' at line {}", sim.line))),
        }
    })?;
    let src = Arc::from(src.ok_or_else(|| FrontendError::ParseError("missing noise src".into()))?.as_str());
    let out_name = out.ok_or_else(|| FrontendError::ParseError("missing noise out".into()))?;
    let out_spec = if out_name.starts_with('V') || out_name.starts_with('v') { out_name } else { format!("V({out_name})") };
    let sweep = AcSweep { fstart, fend: fstop, steps: points as usize, mode: parse_mode(&mode)? };
    ctx.commands.push(SimulationCommand::Noise(NoiseSpec::new(Arc::from(out_spec.as_str()), None, src, sweep)));
    Ok(())
}

pub(super) fn lower_step(ctx: &mut LCtx, step: StepStmt) -> Result<(), FrontendError> {
    let target = step_target_of(&step.target, step.line)?;
    let values = step_values(ctx, &step)?;
    ctx.steps.push(StepSpec::new(target, values));
    Ok(())
}

pub(super) fn step_target_of(target: &str, line: usize) -> Result<StepTarget, FrontendError> {
    if target == "temp" || target == "option.temp" {
        return Ok(StepTarget::Temp);
    }
    if let Some((name, param)) = target.split_once('.') {
        if param == "dc" {
            return Ok(StepTarget::Source(Arc::from(name)));
        }
        return Err(FrontendError::ParseError(format!(
            "unsupported step target '{target}' at line {line}"
        )));
    }
    Ok(StepTarget::Source(Arc::from(target)))
}

pub(super) fn step_values(ctx: &LCtx, step: &StepStmt) -> Result<Vec<f64>, FrontendError> {
    let list = step
        .params
        .iter()
        .find(|p| p.key.as_deref() == Some("list"));
    if let Some(p) = list {
        return step_values_from_list(ctx, &p.value, step.line);
    }
    step_values_from_range(ctx, step)
}

pub(super) fn step_values_from_list(
    ctx: &LCtx,
    expr: &Expr,
    line: usize,
) -> Result<Vec<f64>, FrontendError> {
    match expr {
        Expr::Array(items) => items.iter().map(|it| ctx.num(it, line)).collect(),
        _ => Err(FrontendError::ParseError(format!(
            "step list must be array at line {line}"
        ))),
    }
}

pub(super) fn step_values_from_range(
    ctx: &LCtx,
    step: &StepStmt,
) -> Result<Vec<f64>, FrontendError> {
    let start = param_num(ctx, &step.params, "start", step.line)?;
    let stop = param_num(ctx, &step.params, "stop", step.line)?;
    let st = param_num(ctx, &step.params, "step", step.line)?;
    if st == 0.0 {
        return Err(FrontendError::ParseError(
            "step step must not be zero".into(),
        ));
    }
    let mut v = start;
    let mut out = Vec::new();
    let cont = |v: f64, stop: f64, st: f64| {
        if st > 0.0 {
            v <= st.abs().mul_add(1e-9, stop)
        } else {
            v >= st.abs().mul_add(-1e-9, stop)
        }
    };
    while cont(v, stop, st) {
        out.push(v);
        v += st;
    }
    Ok(out)
}
