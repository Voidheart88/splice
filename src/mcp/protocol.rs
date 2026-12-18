//! JSON-RPC 2.0 envelopes and MCP handshake payloads.
//!
//! The MCP stdio transport carries one JSON-RPC message per line. This
//! module only builds and understands the envelopes - the tool payloads live
//! in [`super::tools`].

use serde_json::{Value, json};

/// Protocol version announced when the client does not request one.
pub const PROTOCOL_VERSION: &str = "2025-06-18";

/// JSON-RPC parse error code.
pub const PARSE_ERROR: i64 = -32700;

/// JSON-RPC invalid params code.
pub const INVALID_PARAMS: i64 = -32602;

/// JSON-RPC method not found code.
pub const METHOD_NOT_FOUND: i64 = -32601;

/// A successful JSON-RPC response.
pub fn success_response(id: &Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

/// A JSON-RPC error response.
pub fn error_response(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// Result of the MCP `initialize` handshake.
///
/// The client's requested protocol version is echoed when present; this
/// server only relies on the core `tools` capability, which every version
/// defines the same way.
pub fn initialize_result(params: &Value) -> Value {
    let requested = params.get("protocolVersion").and_then(Value::as_str);
    json!({
        "protocolVersion": requested.unwrap_or(PROTOCOL_VERSION),
        "capabilities": {"tools": {"listChanged": false}},
        "serverInfo": {"name": "splice", "version": env!("CARGO_PKG_VERSION")}
    })
}
