use super::super::*;

pub(in crate::frontends::splice::lower) fn lower_coupling(
    ctx: &mut LCtx,
    inst: InstanceStmt,
) -> Result<(), FrontendError> {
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
pub(in crate::frontends::splice::lower) fn lower_sim(
    ctx: &mut LCtx,
    sim: SimStmt,
) -> Result<(), FrontendError> {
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
pub(in crate::frontends::splice::lower) fn lower_sim_tran(ctx: &mut LCtx, sim: &SimStmt) -> Result<(), FrontendError> {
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
pub(in crate::frontends::splice::lower) fn lower_sim_dc(ctx: &mut LCtx, sim: &SimStmt) -> Result<(), FrontendError> {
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
pub(in crate::frontends::splice::lower) fn parse_mode(mode: &str) -> Result<ACMode, FrontendError> {
    match mode {
        "dec" => Ok(ACMode::Dec),
        "lin" => Ok(ACMode::Lin),
        "oct" => Ok(ACMode::Oct),
        _ => Err(FrontendError::ParseError(format!("unknown ac mode '{mode}'"))),
    }
}

#[rustfmt::skip]
pub(in crate::frontends::splice::lower) fn lower_sim_ac(ctx: &mut LCtx, sim: &SimStmt) -> Result<(), FrontendError> {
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
pub(in crate::frontends::splice::lower) fn lower_sim_noise(ctx: &mut LCtx, sim: &SimStmt) -> Result<(), FrontendError> {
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

pub(in crate::frontends::splice::lower) fn lower_step(
    ctx: &mut LCtx,
    step: StepStmt,
) -> Result<(), FrontendError> {
    let target = step_target_of(&step.target, step.line)?;
    let values = step_values(ctx, &step)?;
    ctx.steps.push(StepSpec::new(target, values));
    Ok(())
}

pub(in crate::frontends::splice::lower) fn step_target_of(
    target: &str,
    line: usize,
) -> Result<StepTarget, FrontendError> {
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

pub(in crate::frontends::splice::lower) fn step_values(
    ctx: &LCtx,
    step: &StepStmt,
) -> Result<Vec<f64>, FrontendError> {
    let list = step
        .params
        .iter()
        .find(|p| p.key.as_deref() == Some("list"));
    if let Some(p) = list {
        return step_values_from_list(ctx, &p.value, step.line);
    }
    step_values_from_range(ctx, step)
}

pub(in crate::frontends::splice::lower) fn step_values_from_list(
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

pub(in crate::frontends::splice::lower) fn step_values_from_range(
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
