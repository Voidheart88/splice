use super::*;
use crate::models::jfet::{ChannelType, JfetOptions};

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
