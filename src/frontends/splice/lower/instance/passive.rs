use super::super::*;

pub(in crate::frontends::splice::lower) fn lower_resistor(
    ctx: &mut LCtx,
    inst: InstanceStmt,
) -> Result<(), FrontendError> {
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

pub(in crate::frontends::splice::lower) fn lower_capacitor(
    ctx: &mut LCtx,
    inst: InstanceStmt,
) -> Result<(), FrontendError> {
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

pub(in crate::frontends::splice::lower) fn lower_inductor(
    ctx: &mut LCtx,
    inst: InstanceStmt,
) -> Result<(), FrontendError> {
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
