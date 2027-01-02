use super::*;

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
