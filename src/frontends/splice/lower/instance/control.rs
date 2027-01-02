use super::super::*;
use crate::models::controlled_sources::{CCCSOptions, CCVSOptions, VCCSOptions, VCVSOptions};

pub(in crate::frontends::splice::lower) fn lower_vcvs(
    ctx: &mut LCtx,
    inst: InstanceStmt,
) -> Result<(), FrontendError> {
    let ports = bind_ports(&inst.ports, &["p", "n", "cp", "cn"], &[], inst.line)?;
    let dom = parse_dom(&inst.params, inst.line)?;
    if dom == Dom::T {
        return Err(FrontendError::ParseError(format!(
            "dom:t is forbidden for VCVS at line {}",
            inst.line
        )));
    }
    let gain = param_primary(ctx, &inst.params, "gain", inst.line)?;
    let idx = ctx.variables.len();
    let branch = VariableBuilder::with_index(idx).create_branch(
        &inst.name,
        Unit::Ampere,
        &mut ctx.var_map,
        &mut ctx.variables,
    );
    let np = resolve_node(ctx, ports.get("p").unwrap(), Dom::E)?;
    let nn = resolve_node(ctx, ports.get("n").unwrap(), Dom::E)?;
    let cp = resolve_node(ctx, ports.get("cp").unwrap(), Dom::E)?;
    let cn = resolve_node(ctx, ports.get("cn").unwrap(), Dom::E)?;
    ctx.store.push_element(&Element::VCVS(VCVSBundle::new(
        Arc::from(inst.name.as_str()),
        branch,
        np,
        nn,
        cp,
        cn,
        Some(VCVSOptions { gain }),
    )));
    Ok(())
}

#[rustfmt::skip]
pub(in crate::frontends::splice::lower) fn lower_vccs(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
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
pub(in crate::frontends::splice::lower) fn find_branch_var(ctx: &LCtx, ctrl: &str, line: usize) -> Result<crate::models::Variable, FrontendError> {
    let key = format!("{ctrl}#branch");
    ctx.var_map.get(key.as_str()).map(|idx| ctx.variables[*idx].clone())
        .ok_or_else(|| FrontendError::ParseError(format!("unknown controlling source '{ctrl}' at line {line}")))
}

#[rustfmt::skip]
pub(in crate::frontends::splice::lower) fn lower_cccs(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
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
pub(in crate::frontends::splice::lower) fn lower_ccvs(ctx: &mut LCtx, inst: InstanceStmt) -> Result<(), FrontendError> {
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

pub(in crate::frontends::splice::lower) fn reject_primary_sugar(
    inst: &InstanceStmt,
    kind: &str,
) -> Result<(), FrontendError> {
    if inst.params.first().is_some_and(|p| p.key.is_none()) {
        return Err(FrontendError::ParseError(format!(
            "primary sugar not allowed for {kind} at line {}",
            inst.line
        )));
    }
    Ok(())
}
