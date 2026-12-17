//! MCP tool definitions and dispatch.
//!
//! Five tools drive one [`McpSession`]: `load_circuit` fills the simulator,
//! `run_simulation` executes every analysis, `get_results` slices one column,
//! `get_plot` renders a PNG for vision models and `get_state` reports
//! everything. The schemas live in `tools.json` - they are data, not code.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use super::session::{McpSession, parse_solver};
use crate::solver::Solvers;

/// Tool execution failure.
pub enum ToolError {
    /// Bad tool name or arguments - reported as a JSON-RPC error.
    Protocol(String),
    /// The tool ran and failed - reported as a tool result with `isError`.
    Tool(String),
}

/// All tool definitions served by `tools/list`.
pub fn definitions() -> Value {
    serde_json::from_str(include_str!("tools.json"))
        .expect("static tool definitions are valid JSON")
}

/// Dispatch one `tools/call` request.
///
/// # Errors
///
/// Returns [`ToolError::Protocol`] for unknown tools or malformed arguments
/// and [`ToolError::Tool`] for simulation failures.
pub fn call(session: &mut McpSession, params: &Value) -> Result<Value, ToolError> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| ToolError::Protocol("missing tool name".into()))?;
    let arguments = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    match name {
        "load_circuit" => {
            let netlist = string_arg(&arguments, "netlist")?;
            text(session.load(&netlist).map_err(ToolError::Tool)?)
        }
        "run_simulation" => {
            let solver = solver_arg(&arguments)?;
            text(session.run(solver).map_err(ToolError::Tool)?)
        }
        "get_results" => {
            let analysis = required_usize(&arguments, "analysis")?;
            let column = string_arg(&arguments, "column")?;
            let offset = optional_usize(&arguments, "offset")?.unwrap_or(0);
            let limit = optional_usize(&arguments, "limit")?;
            let csv = session
                .slice(analysis, &column, offset, limit)
                .map_err(ToolError::Tool)?;
            text(csv)
        }
        "get_plot" => plot(session, &arguments),
        "get_state" => text(session.state().to_string()),
        other => Err(ToolError::Protocol(format!("unknown tool '{other}'"))),
    }
}

/// Render the plot tool result with the PNG as an image block.
fn plot(session: &McpSession, arguments: &Value) -> Result<Value, ToolError> {
    let analysis = required_usize(arguments, "analysis")?;
    let columns = string_list(arguments, "columns")?;
    let png = session
        .plot(analysis, columns.as_deref())
        .map_err(ToolError::Tool)?;
    let data = STANDARD.encode(&png);
    Ok(json!({"content": [
        {"type": "image", "data": data, "mimeType": "image/png"},
        {"type": "text", "text": format!("Analysis {analysis} plotted ({} bytes PNG)", png.len())}
    ]}))
}

/// Successful tool result carrying one text block.
fn text(message: String) -> Result<Value, ToolError> {
    Ok(json!({"content": [{"type": "text", "text": message}]}))
}

/// Parse the optional solver argument.
fn solver_arg(arguments: &Value) -> Result<Option<Solvers>, ToolError> {
    optional_string(arguments, "solver")?
        .map(|name| {
            parse_solver(&name)
                .ok_or_else(|| ToolError::Protocol(format!("unknown solver '{name}'")))
        })
        .transpose()
}

/// One array entry as a string.
fn list_item(item: &Value, name: &str) -> Result<String, ToolError> {
    item.as_str().map(str::to_string).ok_or_else(|| {
        ToolError::Protocol(format!("argument '{name}' must be an array of strings"))
    })
}

/// Required string argument.
fn string_arg(arguments: &Value, name: &str) -> Result<String, ToolError> {
    optional_string(arguments, name)?
        .ok_or_else(|| ToolError::Protocol(format!("missing string argument '{name}'")))
}

/// Optional string argument.
fn optional_string(arguments: &Value, name: &str) -> Result<Option<String>, ToolError> {
    match arguments.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(ToolError::Protocol(format!(
            "argument '{name}' must be a string"
        ))),
    }
}

/// Required non-negative integer argument.
fn required_usize(arguments: &Value, name: &str) -> Result<usize, ToolError> {
    optional_usize(arguments, name)?
        .ok_or_else(|| ToolError::Protocol(format!("missing integer argument '{name}'")))
}

/// Optional non-negative integer argument.
fn optional_usize(arguments: &Value, name: &str) -> Result<Option<usize>, ToolError> {
    match arguments.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_u64()
            .map(|number| Some(number as usize))
            .ok_or_else(|| {
                ToolError::Protocol(format!("argument '{name}' must be a non-negative integer"))
            }),
    }
}

/// Optional array-of-strings argument.
fn string_list(arguments: &Value, name: &str) -> Result<Option<Vec<String>>, ToolError> {
    match arguments.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| list_item(item, name))
            .collect::<Result<Vec<_>, _>>()
            .map(Some),
        Some(_) => Err(ToolError::Protocol(format!(
            "argument '{name}' must be an array of strings"
        ))),
    }
}
