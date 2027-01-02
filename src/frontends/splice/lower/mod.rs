use std::collections::HashMap;
use std::sync::Arc;

use super::ast::*;
use super::parse::*;
use crate::frontends::spice::{ModelParams, ModelType, SubCircuit};
use crate::frontends::{FrontendError, Simulation};
use crate::models::controlled_sources::{CCCSOptions, CCVSOptions, VCCSOptions, VCVSOptions};
use crate::models::jfet::{ChannelType, JfetOptions};
use crate::models::variable_utils::VariableBuilder;
use crate::models::*;
use crate::sim::SimulationCommand;
use crate::sim::commands::{ACMode, AcSweep, NoiseSpec, StepSpec, StepTarget};
use crate::sim::options::SimulationOption;
mod instance;
mod model;
mod util;
use instance::*;
use model::*;
use util::*;

pub(super) struct LCtx {
    pub(super) commands: Vec<SimulationCommand>,
    pub(super) options: Vec<SimulationOption>,
    pub(super) store: Elements,
    pub(super) variables: Vec<Variable>,
    pub(super) var_map: HashMap<Arc<str>, usize>,
    pub(super) subcircuits: Vec<SubCircuit>,
    pub(super) models: HashMap<String, ModelParams>,
    pub(super) steps: Vec<StepSpec>,
    pub(super) scope: HashMap<String, f64>,
    pub(super) subckt_defs: HashMap<String, SubcktStmt>,
    pub(super) ics: Vec<crate::frontends::InitialCondition>,
}

impl LCtx {
    fn new() -> Self {
        Self {
            commands: Vec::new(),
            options: Vec::new(),
            store: Elements::default(),
            variables: Vec::new(),
            var_map: HashMap::new(),
            subcircuits: Vec::new(),
            models: HashMap::new(),
            steps: Vec::new(),
            scope: HashMap::new(),
            subckt_defs: HashMap::new(),
            ics: Vec::new(),
        }
    }

    fn num(&self, e: &Expr, line: usize) -> Result<f64, FrontendError> {
        eval_expr(e, &self.scope, line)
    }
}

pub(super) fn lower(stmts: Vec<Stmt>) -> Result<Simulation, FrontendError> {
    let mut ctx = LCtx::new();
    stmts
        .into_iter()
        .try_for_each(|s| lower_stmt(&mut ctx, s))?;
    if ctx.commands.is_empty() {
        ctx.commands.push(SimulationCommand::Op);
    }
    Ok(Simulation::new(
        ctx.commands,
        ctx.options,
        ctx.store,
        ctx.variables,
        ctx.subcircuits,
        ctx.models,
    )
    .with_steps(ctx.steps)
    .with_initial_conditions(ctx.ics))
}

pub(super) fn validate_subckt_body(body: &[Stmt]) -> Result<(), FrontendError> {
    body.iter().try_for_each(|s| match s {
        Stmt::Option { line, .. } => Err(FrontendError::ParseError(format!(
            "option not allowed inside subckt at line {line}"
        ))),
        Stmt::Sim(sim) => Err(FrontendError::ParseError(format!(
            "sim not allowed inside subckt at line {}",
            sim.line
        ))),
        Stmt::Step(step) => Err(FrontendError::ParseError(format!(
            "step not allowed inside subckt at line {}",
            step.line
        ))),
        Stmt::Ic { line, .. } => Err(FrontendError::ParseError(format!(
            "ic not allowed inside subckt at line {line}"
        ))),
        Stmt::Subckt(sc) => validate_subckt_body(&sc.body),
        Stmt::Model(_) | Stmt::Param { .. } | Stmt::Instance(_) => Ok(()),
    })
}
pub(super) fn lower_stmt(ctx: &mut LCtx, s: Stmt) -> Result<(), FrontendError> {
    match s {
        Stmt::Option { key, value, line } => lower_option(ctx, &key, &value, line),
        Stmt::Model(m) => lower_model(ctx, m),
        Stmt::Subckt(sc) => {
            validate_subckt_body(&sc.body)?;
            ctx.subckt_defs.insert(sc.name.clone(), sc);
            Ok(())
        }
        Stmt::Param { line, .. } => Err(FrontendError::ParseError(format!(
            "param is only allowed inside subckt at line {line}"
        ))),
        Stmt::Instance(inst) => lower_instance(ctx, inst),
        Stmt::Sim(sim) => lower_sim(ctx, sim),
        Stmt::Step(step) => lower_step(ctx, step),
        Stmt::Ic { entries, line } => entries.iter().try_for_each(|p| {
            let name = p.key.clone().ok_or_else(|| {
                FrontendError::ParseError(format!("ic entry must be named at line {line}"))
            })?;
            if name == "0" {
                let msg = format!("ic cannot target ground node at line {line}");
                return Err(FrontendError::ParseError(msg));
            }
            let val = ctx.num(&p.value, line)?;
            if ctx.ics.iter().any(|ic| ic.name.as_ref() == name.as_str()) {
                let msg = format!("duplicate ic entry '{name}' at line {line}");
                return Err(FrontendError::ParseError(msg));
            }
            ctx.ics
                .push(crate::frontends::InitialCondition::auto(name.as_str(), val));
            Ok(())
        }),
    }
}
