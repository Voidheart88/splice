//! Kill tests for the MCP session helpers.

use std::sync::Arc;

use crate::backends::prepare_output;
use crate::frontends::create_simulation_from_spice;
use crate::sim::commands::{ACMode, AcSweep, SimulationCommand};
use crate::solver::Solvers;

use super::{LoadedCircuit, command_name, parse_solver, select_index, solver_name};

/// [MCP] Every analysis command has its one-word name
///
/// **Mutation coverage**
/// - `src/mcp/session.rs` - `command_name`
#[test]
fn test_command_names() {
    assert_eq!(command_name(&SimulationCommand::Op), "op");
    assert_eq!(
        command_name(&SimulationCommand::Ac(AcSweep::new(
            10.0,
            1e3,
            5,
            ACMode::Dec
        ))),
        "ac"
    );
    assert_eq!(
        command_name(&SimulationCommand::Tran(1e-6, 1e-3, false)),
        "tran"
    );
    assert_eq!(
        command_name(&SimulationCommand::Dc(Arc::from("V1"), 0.0, 1.0, 0.1, None)),
        "dc"
    );
}

/// [MCP] Solver names are the CLI names
///
/// **Mutation coverage**
/// - `src/mcp/session.rs` - `solver_name`
#[test]
fn test_solver_names() {
    assert_eq!(solver_name(Solvers::Splice), "splice");
    assert_eq!(solver_name(Solvers::SpliceKlu), "splice-klu");
}

/// [MCP] Solver names parse back, junk does not
///
/// **Mutation coverage**
/// - `src/mcp/session.rs` - `parse_solver`
#[test]
fn test_parse_solver() {
    assert_eq!(parse_solver("splice"), Some(Solvers::Splice));
    assert_eq!(parse_solver("splice-klu"), Some(Solvers::SpliceKlu));
    assert_eq!(parse_solver("nonsense"), None);
}

/// [MCP] The loaded circuit keeps only the voltage nodes
///
/// **Mutation coverage**
/// - `src/mcp/session.rs` - `LoadedCircuit::from_simulation`
#[test]
fn test_loaded_circuit_from_simulation() {
    let simulation = create_simulation_from_spice("V1 1 0 5\nR1 1 0 1k\n.op\n").expect("parse");
    let loaded = LoadedCircuit::from_simulation("* test\n", &simulation);
    assert_eq!(loaded.netlist, "* test\n");
    assert!(
        loaded.nodes.contains(&"1".to_string()),
        "nodes {:?}",
        loaded.nodes
    );
    assert!(
        loaded.nodes.iter().all(|node| !node.contains("branch")),
        "nodes {:?}",
        loaded.nodes
    );
    assert_eq!(loaded.commands, vec!["op".to_string()]);
    assert_eq!(loaded.elements, simulation.store.len());
}

/// [MCP] A column resolves to its exact position, unknown columns error
///
/// **Mutation coverage**
/// - `src/mcp/session.rs` - `select_index`
#[test]
fn test_select_index() {
    let simulation = create_simulation_from_spice("V1 1 0 5\nR1 1 0 1k\n.op\n").expect("parse");
    let results = crate::SimulationResults::try_from(simulation).expect("run");
    let outputs = prepare_output(&results).expect("output");
    let data = &outputs[0];
    // The second variable sits at position 1, so a constant 0 cannot pass.
    let second = &data.variables[1].name;
    assert_eq!(select_index(data, second), Ok(1));
    assert!(select_index(data, "nope").is_err());
}
