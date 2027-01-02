use super::*;

pub(super) fn lower_option(
    ctx: &mut LCtx,
    key: &str,
    value: &Expr,
    line: usize,
) -> Result<(), FrontendError> {
    match key {
        "temp" => {
            let k = ctx.num(value, line)?;
            ctx.options
                .push(SimulationOption::Temp(k - crate::spot::CELSIUS_OFFSET));
            ctx.scope.insert("temp".to_string(), k);
            Ok(())
        }
        "abstol" => {
            ctx.options
                .push(SimulationOption::AbsTol(ctx.num(value, line)?));
            Ok(())
        }
        "reltol" => {
            ctx.options
                .push(SimulationOption::RelTol(ctx.num(value, line)?));
            Ok(())
        }
        "gmin" => {
            ctx.options
                .push(SimulationOption::GMin(ctx.num(value, line)?));
            Ok(())
        }
        _ => Err(FrontendError::ParseError(format!(
            "unknown option '{key}' at line {line}"
        ))),
    }
}

pub(super) fn lower_model(ctx: &mut LCtx, m: ModelStmt) -> Result<(), FrontendError> {
    let model_type = model_type_of(&m.kind, m.line)?;
    let mut params = ModelParams::new(model_type);
    m.params
        .iter()
        .try_for_each(|p| -> Result<(), FrontendError> {
            let k = p.key.clone().ok_or_else(|| {
                FrontendError::ParseError(format!("model param must be named at line {}", m.line))
            })?;
            if k == "dom" {
                let msg = format!("dom is not allowed on model at line {}", m.line);
                return Err(FrontendError::ParseError(msg));
            }
            params.insert(k, ctx.num(&p.value, m.line)?);
            Ok(())
        })?;
    ctx.models.insert(m.name, params);
    Ok(())
}

pub(super) fn model_type_of(kind: &str, line: usize) -> Result<ModelType, FrontendError> {
    match kind {
        "diode" => Ok(ModelType::Diode),
        "npn" => Ok(ModelType::Npn),
        "pnp" => Ok(ModelType::Pnp),
        "nmos" => Ok(ModelType::Nmos),
        "pmos" => Ok(ModelType::Pmos),
        "njf" => Ok(ModelType::Nfet),
        "pjf" => Ok(ModelType::Pfet),
        _ => Err(FrontendError::ParseError(format!(
            "unsupported model kind '{kind}' at line {line}"
        ))),
    }
}
