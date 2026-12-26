//! End-to-end test of the `splice mcp` stdio server.
//!
//! The unit tests in `src/mcp` drive `McpServer` in-process; this test spawns
//! the real binary and speaks JSON-RPC over its stdin/stdout, covering the CLI
//! wiring and the stdio transport.

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

/// Run a request sequence through `splice mcp` and return the responses.
fn run_session(requests: &[Value]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_splice"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("splice binary starts");
    let input: String = requests
        .iter()
        .map(|request| request.to_string() + "\n")
        .collect();
    child
        .stdin
        .as_mut()
        .expect("piped stdin")
        .write_all(input.as_bytes())
        .expect("requests are written");
    let output = child.wait_with_output().expect("server exits");
    let stdout = String::from_utf8(output.stdout).expect("stdout is UTF-8");
    stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("responses are JSON"))
        .collect()
}

/// Test a full session over the real stdio transport
///
/// **Given** an initialize, a notification, a load, a run and a slice request
/// **When** they are sent to `splice mcp`
/// **Then** each request gets its response (none for the notification) and
/// the slice is CSV
///
/// **Characterization**
/// - Spawns the real binary and speaks JSON-RPC over stdio; checks four
///   responses (none for the notification), the server name and a CSV slice.
///
/// Tags: [contract,mcp,integration]
#[test]
fn mcp_stdio_session_round_trip() {
    // Given: a full request sequence
    let requests = vec![
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "integration", "version": "0"}
        }}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {
            "name": "load_circuit",
            "arguments": {"netlist": "* rc\nV1 1 0 AC 1\nR1 1 2 1k\nC1 2 0 1u\n.ac dec 2 10 100\n"}
        }}),
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {
            "name": "run_simulation", "arguments": {}
        }}),
        json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {
            "name": "get_results", "arguments": {"analysis": 0, "column": "V(2)"}
        }}),
    ];

    // When: they are sent to the real binary
    let responses = run_session(&requests);

    // Then: every request is answered, the notification is not
    assert_eq!(responses.len(), 4, "one response per request");
    assert_eq!(responses[0]["result"]["serverInfo"]["name"], "splice");
    let csv = responses[3]["result"]["content"][0]["text"]
        .as_str()
        .expect("slice text");
    assert!(csv.starts_with("index,V(2)\n"), "CSV slice: {csv}");
    assert!(csv.lines().count() > 1, "rows present: {csv}");
}
