use super::*;

pub(super) fn get_param<'a>(params: &'a [ParamArg], key: &str) -> Option<&'a Expr> {
    params
        .iter()
        .find(|p| p.key.as_deref() == Some(key))
        .map(|p| &p.value)
}
pub(super) fn has_param(params: &[ParamArg], key: &str) -> bool {
    params.iter().any(|p| p.key.as_deref() == Some(key))
}

pub(super) fn param_num(
    ctx: &LCtx,
    params: &[ParamArg],
    key: &str,
    line: usize,
) -> Result<f64, FrontendError> {
    let v = get_param(params, key).ok_or_else(|| {
        FrontendError::ParseError(format!("missing param '{key}' at line {line}"))
    })?;
    ctx.num(v, line)
}
pub(super) fn param_num_opt(
    ctx: &LCtx,
    params: &[ParamArg],
    key: &str,
    line: usize,
) -> Result<Option<f64>, FrontendError> {
    get_param(params, key).map(|v| ctx.num(v, line)).transpose()
}
pub(super) fn param_primary(
    ctx: &LCtx,
    params: &[ParamArg],
    key: &str,
    line: usize,
) -> Result<f64, FrontendError> {
    if let Some(v) = get_param(params, key) {
        return ctx.num(v, line);
    }
    if let Some(p) = params.first()
        && p.key.is_none()
    {
        return ctx.num(&p.value, line);
    }
    Err(FrontendError::ParseError(format!(
        "missing param '{key}' at line {line}"
    )))
}
pub(super) fn parse_dom(params: &[ParamArg], line: usize) -> Result<Dom, FrontendError> {
    let found = params.iter().find(|p| p.key.as_deref() == Some("dom"));
    found.map_or(Ok(Dom::E), |p| dom_from_expr(&p.value, line))
}

pub(super) fn dom_from_expr(v: &Expr, line: usize) -> Result<Dom, FrontendError> {
    let s = expr_as_stringish(v, line)?;
    match s.as_str() {
        "e" => Ok(Dom::E),
        "t" => Ok(Dom::T),
        _ => Err(FrontendError::ParseError(format!(
            "invalid dom '{s}' at line {line} (expected e|t)"
        ))),
    }
}

#[rustfmt::skip]
pub(super) fn bind_ports(ports: &[PortArg], sig: &[&str], keyword_only: &[&str], line: usize) -> Result<HashMap<String, String>, FrontendError> {
    let mut out = HashMap::new();
    let mut seen_named = false;
    let mut pos = 0usize;
    ports.iter().try_for_each(|p| -> Result<(), FrontendError> {
        if let Some(name) = &p.name {
            seen_named = true;
            let known = sig.iter().any(|s| s == name) || keyword_only.iter().any(|s| s == name);
            if !known { return Err(FrontendError::ParseError(format!("unknown port '{name}' at line {}", p.line))); }
            if out.contains_key(name) { return Err(FrontendError::ParseError(format!("duplicate port '{name}' at line {}", p.line))); }
            out.insert(name.clone(), p.value.clone());
            return Ok(());
        }
        if seen_named { return Err(FrontendError::ParseError(format!("positional port after named port at line {}", p.line))); }
        if pos >= sig.len() {
            if pos < sig.len() + keyword_only.len() {
                return Err(FrontendError::ParseError(format!("optional port '{}' is keyword-only at line {}", keyword_only[pos - sig.len()], p.line)));
            }
            return Err(FrontendError::ParseError(format!("too many ports at line {}", p.line)));
        }
        out.insert(sig[pos].to_string(), p.value.clone());
        pos += 1;
        Ok(())
    })?;
    sig.iter().try_for_each(|req| {
        if out.contains_key(*req) { Ok(()) } else { Err(FrontendError::ParseError(format!("missing port '{req}' at line {line}"))) }
    })?;
    Ok(out)
}

pub(super) const fn unit_for(dom: Dom) -> Unit {
    match dom {
        Dom::E => Unit::Volt,
        Dom::T => Unit::Kelvin,
    }
}

pub(super) fn resolve_node(
    ctx: &mut LCtx,
    name: &str,
    dom: Dom,
) -> Result<Option<crate::models::Variable>, FrontendError> {
    crate::frontends::get_variable_checked(
        name,
        unit_for(dom),
        &mut ctx.variables,
        &mut ctx.var_map,
    )
}
