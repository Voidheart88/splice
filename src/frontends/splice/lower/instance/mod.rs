mod commands;
mod control;
mod devices;
mod passive;
mod sources;
pub(in crate::frontends::splice::lower) use commands::*;
pub(in crate::frontends::splice::lower) use control::*;
use devices::*;
pub(in crate::frontends::splice::lower) use passive::*;
use sources::*;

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

# [rustfmt::skip]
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
