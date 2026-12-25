//! Unit tests for the SPICE frontend internals.
//FIXME: this belongs to the tests folder of frontends
use super::*;

/// [SpiceFrontend] subcircuit nodes map onto the instance
///
/// **Given** pins [a, b], connected nodes [1, 2] and the instance X1
/// **When** `map_subckt_node` is called
/// **Then** external pins resolve to the connected nodes, ground stays "0"
/// and internal nodes become X1_internal
///
/// **Mutation coverage**
/// - `src/frontends/spice.rs` - `SpiceFrontend::map_subckt_node`
///   (kills `==` -> `!=` on the ground check and on the pin lookup)
#[test]
fn subckt_nodes_map_onto_the_instance() {
    let pins = [Arc::from("a"), Arc::from("b")];
    let conn_nodes = ["1", "2"];
    assert_eq!(
        SpiceFrontend::map_subckt_node(&pins, &conn_nodes, "a", "X1"),
        "1"
    );
    assert_eq!(
        SpiceFrontend::map_subckt_node(&pins, &conn_nodes, "b", "X1"),
        "2"
    );
    assert_eq!(
        SpiceFrontend::map_subckt_node(&pins, &conn_nodes, "0", "X1"),
        "0"
    );
    assert_eq!(
        SpiceFrontend::map_subckt_node(&pins, &conn_nodes, "in", "X1"),
        "X1_in"
    );
}
