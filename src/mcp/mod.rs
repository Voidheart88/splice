//! MCP (Model Context Protocol) server over stdio.
//!
//! [`mcp_loop`] speaks JSON-RPC 2.0 on stdin/stdout, one message per line,
//! and exposes the simulation session as MCP tools (see [`tools`]). The
//! session keeps one circuit at a time - see [`session`].
//!
//! # Protocol
//!
//! Only the core surface is implemented: `initialize`, `ping`,
//! `tools/list` and `tools/call`. Notifications get no response.

mod protocol;
mod session;
mod tools;

use std::io::{BufRead, Write};

use miette::Diagnostic;
use serde_json::{Value, json};
use thiserror::Error;

use protocol::{
    INVALID_PARAMS, METHOD_NOT_FOUND, PARSE_ERROR, error_response, initialize_result,
    success_response,
};
use session::McpSession;

/// Errors raised by the MCP server transport.
#[derive(Debug, Error, Diagnostic)]
pub enum McpError {
    /// Reading stdin or writing stdout failed.
    #[error("MCP transport error: {0}")]
    #[diagnostic(help("The client closed the pipe or the terminal is not usable"))]
    Transport(String),
}

impl From<std::io::Error> for McpError {
    fn from(error: std::io::Error) -> Self {
        Self::Transport(error.to_string())
    }
}

/// Run the MCP stdio server until stdin closes.
///
/// # Errors
///
/// Returns [`McpError::Transport`] when stdin cannot be read or stdout
/// cannot be written.
pub fn mcp_loop() -> Result<(), McpError> {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut server = McpServer::new();
    stdin.lock().lines().try_for_each(|line| {
        let line = line?;
        if let Some(response) = server.handle_line(&line) {
            writeln!(stdout, "{response}")?;
            stdout.flush()?;
        }
        Ok(())
    })
}

/// One MCP server: protocol dispatch over a single [`McpSession`].
struct McpServer {
    session: McpSession,
}

impl McpServer {
    /// A fresh server with an empty simulation session.
    const fn new() -> Self {
        Self {
            session: McpSession::new(),
        }
    }

    /// Handle one stdin line, returning the response line when one is due.
    fn handle_line(&mut self, line: &str) -> Option<String> {
        match serde_json::from_str::<Value>(line) {
            Ok(request) => self
                .handle_request(&request)
                .map(|response| response.to_string()),
            Err(error) => {
                let message = format!("invalid JSON: {error}");
                let id = Value::Null;
                Some(error_response(&id, PARSE_ERROR, &message).to_string())
            }
        }
    }

    /// Dispatch one JSON-RPC request or notification.
    ///
    /// Notifications (no `id`) never get a response.
    fn handle_request(&mut self, request: &Value) -> Option<Value> {
        let id = request.get("id");
        let method = request
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let params = request.get("params").cloned().unwrap_or_default();
        match method {
            "initialize" => Some(success_response(id?, initialize_result(&params))),
            "ping" => Some(success_response(id?, json!({}))),
            "tools/list" => Some(success_response(id?, tools::definitions())),
            "tools/call" => Some(self.call_tool(id?, &params)),
            "notifications/initialized" | "notifications/cancelled" => None,
            other => id.map(|id| {
                error_response(id, METHOD_NOT_FOUND, &format!("unknown method '{other}'"))
            }),
        }
    }

    /// Handle one `tools/call` request, mapping tool failures to results.
    fn call_tool(&mut self, id: &Value, params: &Value) -> Value {
        match tools::call(&mut self.session, params) {
            Ok(result) => success_response(id, result),
            Err(tools::ToolError::Protocol(message)) => {
                error_response(id, INVALID_PARAMS, &message)
            }
            Err(tools::ToolError::Tool(message)) => tool_error_result(id, &message),
        }
    }
}

/// Tool failure result carrying the error text.
fn tool_error_result(id: &Value, message: &str) -> Value {
    let content = json!([{"type": "text", "text": message}]);
    success_response(id, json!({"content": content, "isError": true}))
}

#[cfg(test)]
mod tests;
