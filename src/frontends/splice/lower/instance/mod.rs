mod commands;
mod control;
mod passive;
pub(in crate::frontends::splice::lower) use commands::*;
pub(in crate::frontends::splice::lower) use control::*;
pub(in crate::frontends::splice::lower) use passive::*;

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
