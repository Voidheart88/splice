//! Tests for the MCP server and its simulation session.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use super::McpServer;

/// A small RC netlist with one AC analysis.
const RC_NETLIST: &str = "* RC low-pass
V1 1 0 AC 1
R1 1 2 1k
C1 2 0 1u
.ac dec 2 10 100
";

/// Send one request line and parse the response.
fn request(server: &mut McpServer, request: &Value) -> Value {
    let line = server
        .handle_line(&request.to_string())
        .expect("request should get a response");
    serde_json::from_str(&line).expect("response is valid JSON")
}

/// Call one tool and parse the response.
fn call_tool(server: &mut McpServer, name: &str, arguments: Value) -> Value {
    request(
        server,
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": name, "arguments": arguments}
        }),
    )
}

/// Text of the first content block of a tool result.
fn first_text(response: &Value) -> &str {
    response["result"]["content"][0]["text"]
        .as_str()
        .expect("text content")
}

/// Load and run the RC netlist.
fn loaded_and_run(server: &mut McpServer) {
    call_tool(server, "load_circuit", json!({"netlist": RC_NETLIST}));
    call_tool(server, "run_simulation", json!({}));
}

/// Test the initialize handshake
///
/// **Given** an `initialize` request with a protocol version
/// **When** the server handles it
/// **Then** it answers with the version, the tools capability and its name
///
/// **Characterization**
/// - Handshake echoes the requested version, advertises tools and names the server.
///
/// Tags: [contract,mcp]
#[test]
fn test_initialize_handshake() {
    // Given: an initialize request
    let mut server = McpServer::new();
    let initialize = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test"}}
    });

    // When: the server handles it
    let response = request(&mut server, &initialize);

    // Then: the version, capability and server name are echoed
    assert_eq!(response["result"]["protocolVersion"], "2025-06-18");
    assert!(response["result"]["capabilities"]["tools"].is_object());
    assert_eq!(response["result"]["serverInfo"]["name"], "splice");
}

/// Test that notifications get no response
///
/// **Given** a notification without an id
/// **When** the server handles it
/// **Then** nothing is written
///
/// **Characterization**
/// - A notification without id must produce no response.
///
/// Tags: [contract,mcp]
#[test]
fn test_notification_gets_no_response() {
    // Given: a notification without an id
    let mut server = McpServer::new();
    let notification = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});

    // When: the server handles it
    let response = server.handle_line(&notification.to_string());

    // Then: nothing is written
    assert!(response.is_none());
}

/// Test malformed JSON is a parse error
///
/// **Given** a line that is not JSON
/// **When** the server handles it
/// **Then** it answers with a -32700 error
///
/// **Characterization**
/// - Non-JSON input must map to JSON-RPC parse error -32700.
///
/// Tags: [contract,mcp,boundary]
#[test]
fn test_invalid_json_returns_parse_error() {
    // Given: a line that is not JSON
    let mut server = McpServer::new();

    // When: the server handles it
    let response = server.handle_line("this is not json").expect("response");

    // Then: a parse error is reported
    let value: Value = serde_json::from_str(&response).expect("valid JSON");
    assert_eq!(value["error"]["code"], -32700);
}

/// Test an unknown method is a method-not-found error
///
/// **Given** a request for a method the server does not implement
/// **When** the server handles it
/// **Then** it answers with a -32601 error
///
/// **Characterization**
/// - Unknown method must be -32601 and the request id is preserved.
///
/// Tags: [contract,mcp,boundary]
#[test]
fn test_unknown_method_is_an_error() {
    // Given: an unknown method
    let mut server = McpServer::new();

    // When: the server handles it
    let response = request(
        &mut server,
        &json!({"jsonrpc": "2.0", "id": 7, "method": "resources/list"}),
    );

    // Then: method not found is reported
    assert_eq!(response["error"]["code"], -32601);
    assert_eq!(response["id"], 7);
}

/// Test the tools list
///
/// **Given** an initialized server
/// **When** `tools/list` is requested
/// **Then** the five session tools are defined with schemas
///
/// **Characterization**
/// - Pins the five tool names and requires an input schema for each.
///
/// Tags: [contract,mcp]
#[test]
fn test_tools_list() {
    // Given: an initialized server
    let mut server = McpServer::new();

    // When: tools/list is requested
    let response = request(
        &mut server,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
    );

    // Then: all five tools are defined
    let tools = response["result"]["tools"].as_array().expect("tools array");
    let names: Vec<&str> = tools
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    assert_eq!(
        names,
        [
            "load_circuit",
            "run_simulation",
            "get_results",
            "get_plot",
            "get_state"
        ]
    );
    assert!(tools.iter().all(|tool| tool["inputSchema"].is_object()));
}

/// Test the full session flow
///
/// **Given** an RC netlist
/// **When** it is loaded, run, sliced and plotted
/// **Then** the state lists the columns, the slice returns CSV rows and the
/// plot returns PNG bytes
///
/// **Characterization**
/// - End-to-end load/run/slice/plot: checks state columns and point
/// - count, CSV rows and PNG magic; strong integration oracle.
///
/// Tags: [contract,mcp,integration]
#[test]
fn test_session_flow() {
    // Given: an RC netlist
    let mut server = McpServer::new();

    // When: loaded and run
    let loaded = call_tool(&mut server, "load_circuit", json!({"netlist": RC_NETLIST}));
    assert!(first_text(&loaded).contains("Loaded circuit"));
    let ran = call_tool(&mut server, "run_simulation", json!({}));
    assert!(first_text(&ran).contains("Ran 1 analyses"));

    // Then: the state lists the analysis with its columns
    let state = call_tool(&mut server, "get_state", json!({}));
    let state: Value = serde_json::from_str(first_text(&state)).expect("state JSON");
    assert_eq!(state["status"], "ran");
    assert_eq!(state["analyses"][0]["type"], "ac");
    assert_eq!(state["analyses"][0]["points"], 3);
    assert_eq!(
        state["analyses"][0]["columns"],
        json!(["frequency", "A(V1#branch)", "V(1)", "V(2)"])
    );

    // Then: a column slice is CSV with the requested rows
    let slice = call_tool(
        &mut server,
        "get_results",
        json!({"analysis": 0, "column": "V(2)", "offset": 1, "limit": 1}),
    );
    let csv = first_text(&slice);
    assert!(csv.starts_with("index,V(2)\n"), "header: {csv}");
    assert_eq!(csv.lines().count(), 2, "header + one row: {csv}");
    assert!(csv.lines().nth(1).expect("row").starts_with("1,"));

    // Then: the plot is a PNG image block
    let plot = call_tool(&mut server, "get_plot", json!({"analysis": 0}));
    assert_eq!(plot["result"]["content"][0]["type"], "image");
    assert_eq!(plot["result"]["content"][0]["mimeType"], "image/png");
    let png = STANDARD
        .decode(plot["result"]["content"][0]["data"].as_str().expect("data"))
        .expect("base64");
    assert_eq!(&png[..4], b"\x89PNG", "PNG magic bytes");
}

/// Test that loading a new netlist clears the session
///
/// **Given** a loaded and run circuit
/// **When** another netlist is loaded
/// **Then** the previous results are gone
///
/// **Characterization**
/// - Reloading must reset status to loaded and clear analyses.
///
/// Tags: [contract,mcp]
#[test]
fn test_load_clears_previous_state() {
    // Given: a loaded and run circuit
    let mut server = McpServer::new();
    loaded_and_run(&mut server);

    // When: another netlist is loaded
    call_tool(&mut server, "load_circuit", json!({"netlist": RC_NETLIST}));

    // Then: the previous results are gone
    let state = call_tool(&mut server, "get_state", json!({}));
    let state: Value = serde_json::from_str(first_text(&state)).expect("state JSON");
    assert_eq!(state["status"], "loaded");
    assert!(state["analyses"].is_null());
}

/// Test running without a loaded circuit fails as a tool error
///
/// **Given** a fresh server
/// **When** `run_simulation` is called
/// **Then** the result carries `isError` and asks for load_circuit
///
/// **Characterization**
/// - Running without a circuit must be a tool error asking for load_circuit.
///
/// Tags: [contract,mcp,boundary]
#[test]
fn test_run_without_circuit_is_a_tool_error() {
    // Given: a fresh server
    let mut server = McpServer::new();

    // When: run_simulation is called
    let response = call_tool(&mut server, "run_simulation", json!({}));

    // Then: the error result asks for load_circuit
    assert_eq!(response["result"]["isError"], true);
    assert!(first_text(&response).contains("load_circuit"));
}

/// Test an invalid netlist fails as a tool error
///
/// **Given** a netlist that does not parse
/// **When** `load_circuit` is called
/// **Then** the result carries `isError` and the parser message
///
/// **Characterization**
/// - Unparsable netlist must be a tool error whose message mentions parsing.
///
/// Tags: [contract,mcp,boundary]
#[test]
fn test_load_invalid_netlist_is_a_tool_error() {
    // Given: a netlist that does not parse
    let mut server = McpServer::new();

    // When: load_circuit is called
    let response = call_tool(
        &mut server,
        "load_circuit",
        json!({"netlist": "@@@ not a netlist"}),
    );

    // Then: the error result carries the parser message
    assert_eq!(response["result"]["isError"], true);
    assert!(
        first_text(&response).to_lowercase().contains("parse"),
        "message: {}",
        first_text(&response)
    );
}

/// Test an unknown tool is a protocol error
///
/// **Given** a tools/call for a tool that does not exist
/// **When** the server handles it
/// **Then** a JSON-RPC invalid-params error is returned
///
/// **Characterization**
/// - Unknown tool must be JSON-RPC invalid-params -32602, not a tool error.
///
/// Tags: [contract,mcp,boundary]
#[test]
fn test_unknown_tool_is_a_protocol_error() {
    // Given: a call for an unknown tool
    let mut server = McpServer::new();

    // When: the server handles it
    let response = call_tool(&mut server, "no_such_tool", json!({}));

    // Then: invalid params is reported
    assert_eq!(response["error"]["code"], -32602);
}

/// Test slicing an unknown column fails
///
/// **Given** a loaded and run circuit
/// **When** a column that does not exist is sliced
/// **Then** the tool error lists the available columns
///
/// **Characterization**
/// - Unknown column error must name the request and list available columns.
///
/// Tags: [contract,mcp]
#[test]
fn test_slice_unknown_column_lists_columns() {
    // Given: a loaded and run circuit
    let mut server = McpServer::new();
    loaded_and_run(&mut server);

    // When: an unknown column is sliced
    let response = call_tool(
        &mut server,
        "get_results",
        json!({"analysis": 0, "column": "V(99)"}),
    );

    // Then: the error lists the available columns
    assert_eq!(response["result"]["isError"], true);
    let message = first_text(&response);
    assert!(message.contains("V(99)"), "names the request: {message}");
    assert!(message.contains("V(2)"), "lists columns: {message}");
}

/// Test the whole-table slice
///
/// **Given** a loaded and run circuit
/// **When** `get_results` is called with column `"*"`
/// **Then** the CSV carries the sweep and every variable column, sliced
///
/// **Characterization**
/// - Whole-table slice must include the sweep and every variable column, limited to two rows.
///
/// Tags: [contract,mcp]
#[test]
fn test_slice_whole_table() {
    // Given: a loaded and run circuit
    let mut server = McpServer::new();
    loaded_and_run(&mut server);

    // When: the whole table is requested with a limit
    let response = call_tool(
        &mut server,
        "get_results",
        json!({"analysis": 0, "column": "*", "limit": 2}),
    );

    // Then: the CSV has the sweep column, all variables and two rows
    let csv = first_text(&response);
    assert!(
        csv.starts_with("frequency,A(V1#branch),V(1),V(2)\n"),
        "{csv}"
    );
    assert_eq!(csv.lines().count(), 3, "header + 2 rows: {csv}");
}
