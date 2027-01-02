//! ngspice Frontend - Parse ngspice netlists into Simulation
//!
//! # Transformation Pipeline
//!
//! ```text
//! File → ngspice grammar → normalized SPICE deck + control commands → Simulation
//! ```
//!
//! The ngspice dialect extends SPICE with a title line, inline comments,
//! continuation lines, `.param` substitution, `.options` and `.control`
//! blocks. This frontend normalizes those extensions and delegates the
//! circuit itself (elements, models, subcircuits) to the SPICE frontend.
//!
//! # Example
//!
//! Create ngspice frontend and parse netlist:
//!
//! ```ignore
//! # use splice::frontends::NgspiceFrontend;
//! let frontend = NgspiceFrontend::new("circuit.sp".to_string());
//! let simulation = frontend.simulation()?;
//! ```

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::sync::Arc;

use log::{info, trace, warn};
use pest::Parser;
use pest::iterators::Pair;
use pest_derive::Parser;

use super::spice::SpiceFrontend;
use super::{Frontend, FrontendError, Simulation};
use crate::models::spice_utils::parse_spice_value;
use crate::sim::commands::{ACMode, AcSweep, SimulationCommand};
use crate::sim::options::{IntegrationMethodEnum, SimulationOption};
use crate::spot::Numeric;

/// Parser for the ngspice netlist grammar.
#[derive(Parser, Debug)]
#[grammar = "frontends/pest/ngspice.pest"]
pub struct NgspiceParser;

/// ngspice frontend - reads an ngspice netlist from a file.
#[derive(Debug)]
pub struct NgspiceFrontend {
    pth: String,
}

/// Accumulated state while normalizing an ngspice deck.
#[derive(Default)]
struct NgspiceState {
    /// Normalized SPICE statements (elements, models, subcircuits, ...).
    netlist: Vec<String>,
    /// Commands extracted from `.control` blocks.
    control_commands: Vec<SimulationCommand>,
    /// Simulation options extracted from `.options` and `option` lines.
    options: Vec<SimulationOption>,
    /// `.param` definitions by name.
    params: HashMap<String, String>,
    /// Set once `.end` was seen - everything after it is ignored.
    ended: bool,
}

impl NgspiceFrontend {
    /// Create a new ngspice frontend for the given file path.
    pub const fn new(pth: String) -> Self {
        Self { pth }
    }

    /// Parse ngspice code directly (tests and benchmarks).
    ///
    /// # Errors
    ///
    /// Returns [`FrontendError::ParseError`] for invalid ngspice syntax or
    /// unresolved `{expressions}`, and propagates SPICE errors for the
    /// normalized deck.
    #[cfg(test)]
    pub fn parse_ngspice_code(code: &str) -> Result<Simulation, FrontendError> {
        Self::parse_ngspice_code_at(code, "")
    }

    /// Parse ngspice code, resolving relative `.include` paths against `pth`.
    fn parse_ngspice_code_at(code: &str, pth: &str) -> Result<Simulation, FrontendError> {
        let parsed = NgspiceParser::parse(Rule::NGSPICE, code)
            .map_err(|e| FrontendError::ParseError(e.to_string()))?
            .next()
            .ok_or_else(|| FrontendError::ParseError("Empty ngspice deck".into()))?;

        let state = Self::normalize(parsed)?;
        let deck = state.netlist.join("\n");
        trace!("Normalized ngspice deck:\n{deck}");

        let mut simulation = SpiceFrontend::parse_spice_code_at(&deck, pth)?;

        // Control-block analyses run after the netlist commands.
        let new_commands: Vec<_> = state
            .control_commands
            .into_iter()
            .filter(|command| !simulation.commands.contains(command))
            .collect();
        simulation.commands.extend(new_commands);
        simulation.options.extend(state.options);

        // ngspice counts AC points per decade/octave, Splice over the sweep.
        simulation.commands.iter_mut().for_each(rescale_ac_sweep);
        Ok(simulation)
    }

    /// Normalizes the parsed ngspice deck into SPICE statements, control
    /// commands and options.
    fn normalize(parsed: Pair<Rule>) -> Result<NgspiceState, FrontendError> {
        let mut state = NgspiceState::default();
        // Logical lines: continuation lines are appended to the previous entry.
        let mut statements: Vec<String> = Vec::new();
        // Whether the last physical line was a comment (continuations of
        // comments are ignored).
        let mut last_was_comment = false;

        parsed.into_inner().try_for_each(|item| {
            Self::normalize_item(item, &mut state, &mut statements, &mut last_was_comment)
        })?;

        statements
            .iter()
            .try_for_each(|statement| Self::process_statement(statement, &mut state))?;
        Ok(state)
    }

    /// Normalizes one parsed item into statements, control commands or options.
    fn normalize_item(
        item: Pair<Rule>,
        state: &mut NgspiceState,
        statements: &mut Vec<String>,
        last_was_comment: &mut bool,
    ) -> Result<(), FrontendError> {
        match item.as_rule() {
            Rule::title_line => Self::log_title(item.as_str().trim()),
            Rule::continuation_line if *last_was_comment => {
                trace!("continuation of a comment ignored");
            }
            Rule::continuation_line => Self::continue_statement(item.as_str(), statements)?,
            Rule::any_line => {
                *last_was_comment = false;
                let line = strip_inline_comment(item.as_str()).trim();
                Self::push_statement(line, statements);
            }
            Rule::control_block => Self::process_control_block(item, state)?,
            Rule::comment_line => *last_was_comment = true,
            Rule::blank_line | Rule::EOI => {}
            other => unreachable!("unexpected ngspice rule: {other:?}"),
        }
        Ok(())
    }

    /// Pushes a normalized statement unless it is empty.
    fn push_statement(line: &str, statements: &mut Vec<String>) {
        if !line.is_empty() {
            statements.push(line.to_string());
        }
    }

    /// Logs the title line. ngspice always treats the first line as title.
    fn log_title(title: &str) {
        if title.starts_with('.') {
            warn!("ngspice: first line is the title and was ignored: '{title}'");
        } else if !title.is_empty() {
            info!("ngspice title: {title}");
        }
    }

    /// Appends a continuation line to the previous statement.
    fn continue_statement(line: &str, statements: &mut [String]) -> Result<(), FrontendError> {
        let text = line.trim_start().trim_start_matches('+').trim();
        let Some(previous) = statements.last_mut() else {
            return Err(FrontendError::ParseError(format!(
                "Continuation line without a previous statement: '{line}'"
            )));
        };
        if !text.is_empty() {
            previous.push(' ');
            previous.push_str(text);
        }
        Ok(())
    }

    /// Processes one normalized statement (element, directive or command).
    fn process_statement(statement: &str, state: &mut NgspiceState) -> Result<(), FrontendError> {
        if state.ended || statement.is_empty() {
            return Ok(());
        }

        let substituted = substitute_params(statement, &state.params)?;
        let directive = substituted
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_lowercase();

        match directive.as_str() {
            ".end" => state.ended = true,
            ".title" => {}
            ".param" => Self::parse_params(&substituted, state),
            ".options" => substituted
                .split_whitespace()
                .skip(1)
                .for_each(|assignment| apply_option(assignment, &mut state.options)),
            ".temp" => info!("ngspice temperature directive ignored: {substituted}"),
            ".include" => state.netlist.push(unquote(&substituted)),
            ".step" | ".noise" => state.netlist.push(substituted.clone()),
            ".lib" | ".save" | ".print" | ".plot" | ".probe" | ".measure" | ".meas" | ".four"
            | ".disto" | ".pz" | ".sens" | ".if" | ".else" | ".endif" | ".width" | ".csparam"
            | ".func" | ".global" => {
                trace!("ngspice directive ignored: {substituted}");
            }
            _ if directive.starts_with('.') && !SPICE_DIRECTIVES.contains(&directive.as_str()) => {
                warn!("ngspice directive ignored: {substituted}");
            }
            _ => {
                validate_element_statement(&substituted)?;
                state.netlist.push(substituted);
            }
        }
        Ok(())
    }

    /// Collects `.param name=value` definitions into the parameter map.
    fn parse_params(statement: &str, state: &mut NgspiceState) {
        let body = statement
            .split_once(char::is_whitespace)
            .map_or("", |(_, rest)| rest);
        split_assignments(body)
            .into_iter()
            .for_each(|(name, value)| {
                let value = Self::substitute_param_value(value, &state.params);
                state.params.insert(name.to_string(), value);
            });
    }

    /// Substitutes parameters in a value, warning when it stays unresolved.
    fn substitute_param_value(value: &str, params: &HashMap<String, String>) -> String {
        substitute_params(value, params).unwrap_or_else(|_| {
            warn!("ngspice parameter expression kept unresolved: {value}");
            value.to_string()
        })
    }

    /// Processes a `.control ... .endc` block.
    fn process_control_block(
        block: Pair<Rule>,
        state: &mut NgspiceState,
    ) -> Result<(), FrontendError> {
        block
            .into_inner()
            .filter(|line| line.as_rule() == Rule::control_line)
            .try_for_each(|line| Self::process_control_line(line.as_str(), state))
    }

    /// Processes one line of the ngspice command language.
    fn process_control_line(line: &str, state: &mut NgspiceState) -> Result<(), FrontendError> {
        let line = strip_inline_comment(line);
        trace!("ngspice control line: {}", line.trim());
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let Some((command, args)) = tokens.split_first() else {
            return Ok(());
        };

        match command.to_lowercase().as_str() {
            "op" => state.control_commands.push(SimulationCommand::Op),
            "tran" => state.control_commands.push(parse_tran(args)?),
            "ac" => state.control_commands.push(parse_ac(args)?),
            "dc" => state.control_commands.push(parse_dc(args)?),
            "option" => args
                .iter()
                .for_each(|assignment| apply_option(assignment, &mut state.options)),
            // `run` executes the netlist's own analyses; the others end the session.
            "run" | "quit" | "exit" => {}
            _ => trace!("ngspice control command ignored: {}", line.trim()),
        }
        Ok(())
    }
}

impl Frontend for NgspiceFrontend {
    /// Transform ngspice netlist file into Simulation
    ///
    /// # Transformation Pipeline
    ///
    /// ```text
    /// File → ngspice grammar → normalized SPICE deck + control commands → Simulation
    /// ```
    fn simulation(&self) -> Result<Simulation, FrontendError> {
        let mut code = String::new();
        File::open(&self.pth)?.read_to_string(&mut code)?;
        Self::parse_ngspice_code_at(&code, &self.pth)
    }
}

/// Dot directives understood by the SPICE frontend after normalization.
const SPICE_DIRECTIVES: [&str; 11] = [
    ".op",
    ".dc",
    ".ac",
    ".tran",
    ".include",
    ".out",
    ".options",
    ".model",
    ".subckt",
    ".ends",
    ".node_units",
];

/// Removes an inline `;` or `$` comment, respecting double quotes.
fn strip_inline_comment(line: &str) -> &str {
    let mut in_quote = false;
    line.char_indices()
        .find_map(|(idx, ch)| match ch {
            '"' => {
                in_quote = !in_quote;
                None
            }
            ';' | '$' if !in_quote => Some(idx),
            _ => None,
        })
        .map_or(line, |idx| &line[..idx])
}

/// Removes quotes around paths in `.include` directives.
fn unquote(statement: &str) -> String {
    statement.replace(['"', '\''], "")
}

/// Rejects element statements ngspice would not accept.
///
/// A MOSFET instance needs at least drain, gate, source and the model name
/// (`M1 d g s model` or `M1 d g s b model`): a bare `M1 1 3 0` is an error
/// instead of a device with default parameters. The plain SPICE frontend
/// stays lenient here.
fn validate_element_statement(statement: &str) -> Result<(), FrontendError> {
    let tokens: Vec<&str> = statement.split_whitespace().collect();
    let Some((instance, rest)) = tokens.split_first() else {
        return Ok(());
    };
    if instance.to_ascii_lowercase().starts_with('m') && rest.len() < 4 {
        return Err(FrontendError::ParseError(format!(
            "MOSFET '{instance}' needs at least drain, gate, source and a model name"
        )));
    }
    Ok(())
}

/// Replaces `{name}` and `${name}` parameters with their defined values.
///
/// # Errors
///
/// Returns [`FrontendError::ParseError`] if an expression remains unresolved.
fn substitute_params(
    text: &str,
    params: &HashMap<String, String>,
) -> Result<String, FrontendError> {
    let substituted = params.iter().fold(text.to_string(), |acc, (name, value)| {
        acc.replace(&format!("{{{name}}}"), value)
            .replace(&format!("${{{name}}}"), value)
    });
    if substituted.contains('{') || substituted.contains('}') {
        return Err(FrontendError::ParseError(format!(
            "Unresolved ngspice expression: '{text}'"
        )));
    }
    Ok(substituted)
}

/// Splits `name=value` assignments, keeping braced values with spaces intact.
fn split_assignments(text: &str) -> Vec<(&str, &str)> {
    let mut assignments = Vec::new();
    let mut rest = text.trim();

    while !rest.is_empty() {
        let Some((name, after_eq)) = rest.split_once('=') else {
            break;
        };
        let name = name.trim();

        let end = value_end(after_eq);
        let value = after_eq[..end].trim();
        if !name.is_empty() && !value.is_empty() {
            assignments.push((name, value));
        }
        rest = after_eq[end..].trim_start();
    }

    assignments
}

/// Returns the index where a value ends: the first whitespace outside braces.
fn value_end(text: &str) -> usize {
    let mut depth: i32 = 0;
    text.char_indices()
        .find_map(|(idx, ch)| {
            depth += i32::from(ch == '{') - i32::from(ch == '}');
            (ch.is_whitespace() && depth == 0).then_some(idx)
        })
        .unwrap_or(text.len())
}

/// Applies an ngspice option assignment (`key=value`) to the option list.
fn apply_option(assignment: &str, options: &mut Vec<SimulationOption>) {
    let assignment = assignment.trim();
    if assignment.eq_ignore_ascii_case("autotune") {
        options.push(SimulationOption::AutoTune(true));
        return;
    }
    let Some((key, value)) = assignment.split_once('=') else {
        trace!("ngspice option without value ignored: {assignment}");
        return;
    };
    let key = key.trim().to_lowercase();
    let value = value.trim();
    let numeric = parse_spice_value(value);

    match key.as_str() {
        "gmin" => options.extend(numeric.map(SimulationOption::GMin)),
        "rshunt" => options.extend(numeric.map(SimulationOption::RShunt)),
        "reltol" => options.extend(numeric.map(SimulationOption::RelTol)),
        "abstol" => options.extend(numeric.map(SimulationOption::AbsTol)),
        "temp" => options.extend(numeric.map(SimulationOption::Temp)),
        "maxiter" => {
            options.extend(numeric.map(|iterations| SimulationOption::MaxIter(iterations as usize)))
        }
        "method" => options.extend(parse_method(value)),
        "autotune" => options.push(SimulationOption::autotune_from_flag(Some(value))),
        _ => trace!("ngspice option ignored: {assignment}"),
    }
}

/// Maps an integration method name to its option.
fn parse_method(value: &str) -> Option<SimulationOption> {
    let method = match value.to_lowercase().as_str() {
        "trap" | "trapezoidal" => IntegrationMethodEnum::Trapezoidal,
        "gear" | "bdf" => IntegrationMethodEnum::GearBdf { order: 2 },
        "be" | "backward_euler" => IntegrationMethodEnum::BackwardEuler,
        _ => return None,
    };
    Some(SimulationOption::IntegrationMethod(method))
}

/// Parses a numeric argument with SI suffix.
fn parse_arg(args: &[&str], index: usize) -> Result<Numeric, FrontendError> {
    args.get(index)
        .and_then(|arg| parse_spice_value(arg))
        .ok_or_else(|| {
            FrontendError::ParseError(format!(
                "Missing or invalid numeric argument {index} in ngspice command: {args:?}"
            ))
        })
}

/// Parses a control-block `tran` command.
fn parse_tran(args: &[&str]) -> Result<SimulationCommand, FrontendError> {
    let tstep = parse_arg(args, 0)?;
    let tstop = parse_arg(args, 1)?;
    let uic = args.iter().any(|a| a.eq_ignore_ascii_case("uic"));
    Ok(SimulationCommand::Tran(tstep, tstop, uic))
}

/// Parses a control-block `ac` command: `ac <dec|oct|lin> <n> <fstart> <fstop>`.
fn parse_ac(args: &[&str]) -> Result<SimulationCommand, FrontendError> {
    let mode = match args.first().map(|mode| mode.to_lowercase()).as_deref() {
        Some("dec") => ACMode::Dec,
        Some("oct") => ACMode::Oct,
        Some("lin") => ACMode::Lin,
        _ => {
            return Err(FrontendError::ParseError(format!(
                "Invalid AC sweep type in ngspice command: {args:?}"
            )));
        }
    };
    let npoints = parse_arg(args, 1)? as usize;
    let fstart = parse_arg(args, 2)?;
    let fstop = parse_arg(args, 3)?;
    Ok(SimulationCommand::Ac(AcSweep::new(
        fstart, fstop, npoints, mode,
    )))
}

/// Converts an AC sweep to Splice's whole-sweep step count.
///
/// ngspice reads `dec n` as `n` points per decade and `oct n` as `n` points
/// per octave, while Splice reads `n` as the number of intervals over the
/// whole sweep. Only the ngspice frontend rescales - native Splice decks keep
/// their own semantics.
fn rescale_ac_sweep(command: &mut SimulationCommand) {
    let SimulationCommand::Ac(sweep) = command else {
        return;
    };
    let span = match sweep.mode {
        ACMode::Dec => (sweep.fend / sweep.fstart).log10(),
        ACMode::Oct => (sweep.fend / sweep.fstart).log2(),
        ACMode::Lin => return,
    };
    sweep.steps = snap_to_integer(sweep.steps as Numeric * span).floor() as usize;
}

/// Rounds a count that is within floating-point noise of an integer.
///
/// `log10` of an exact decade is not exact in binary floating point, so
/// `10 * log10(1e5)` can be 49.99999999999999 - the floor would drop a point.
fn snap_to_integer(value: Numeric) -> Numeric {
    let rounded = value.round();
    if (value - rounded).abs() < 1e-9 {
        rounded
    } else {
        value
    }
}

/// Parses a control-block `dc` command: `dc <src> <start> <stop> <step>`.
fn parse_dc(args: &[&str]) -> Result<SimulationCommand, FrontendError> {
    let source: Arc<str> = args
        .first()
        .map(|source| Arc::from(*source))
        .ok_or_else(|| FrontendError::ParseError("Missing source in ngspice dc command".into()))?;
    let start = parse_arg(args, 1)?;
    let stop = parse_arg(args, 2)?;
    let step = parse_arg(args, 3)?;
    Ok(SimulationCommand::Dc(source, start, stop, step, None))
}
