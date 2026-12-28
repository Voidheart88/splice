//! ngspice-syntax compatibility tests.
//!
//! These pin the netlist forms real ngspice decks use (blank lines
//! between directives, `Vxxx n+ n- DC value`, pure-AC sources, the
//! standard `.ac <type> <points> <fstart> <fend>` order, `V(node)`
//! outputs and diode model resolution). Each form regressed at least
//! once when the circuits of the netlist corpus were run against the simulator.

use crate::frontends::Simulation;
use crate::frontends::spice::SpiceFrontend;
use crate::models::diode::is_temperature_factor;
use crate::sim::commands::{ACMode, AcSweep, SimulationCommand};
use crate::sim::options::SimulationOption;
use crate::spot::TEMP;
use crate::spot::TEMP_NOMINAL;

/// Parse an inline netlist.
fn parse(netlist: &str) -> Simulation {
    SpiceFrontend::parse_spice_code(netlist).expect("parse")
}

/// Blank lines between directives parse
///
/// **Given** a netlist with blank lines between a comment header,
///         elements and commands (standard ngspice deck layout)
/// **When** the frontend parses it
/// **Then** every directive is recognized - blank lines neither between
///         comments and directives nor between directives abort the parse
///
/// **Characterization**
/// - Regression for blank-line handling in real ngspice decks; asserts both elements and the .op command survive.
///
/// Tags: [regression,frontend]
#[test]
fn ngspice_blank_lines_between_directives() {
    let sim = parse(
        "* header comment

V1 1 0 5

R1 1 2 1000

.op
",
    );

    assert_eq!(sim.store.len(), 2, "both elements must parse");
    assert!(
        matches!(sim.commands[0], SimulationCommand::Op),
        "the .op command must parse"
    );
}

/// Voltage source with the DC keyword parses
///
/// **Given** `V1 1 0 DC 5` (ngspice DC-keyword form)
/// **When** the frontend parses it
/// **Then** the source value is 5 (the silent DC keyword adds no pair)
///
/// **Characterization**
/// - Regression for the silent DC keyword; checks value=5 and no AC component.
///
/// Tags: [regression,frontend]
#[test]
fn ngspice_vsource_dc_keyword() {
    let sim = parse("V1 1 0 DC 5\n.op\n");

    assert_eq!(
        sim.store.vsources.names.len(),
        1,
        "expected a voltage source"
    );
    assert_eq!(sim.store.vsources.value(0), 5.0);
    assert_eq!(sim.store.vsources.ac_values[0], None);
}

/// Pure AC voltage source parses with DC value zero
///
/// **Given** `V1 1 0 AC 1` (a source with only an AC specification)
/// **When** the frontend parses it
/// **Then** the DC value defaults to 0 and the AC magnitude is 1
///
/// **Characterization**
/// - Regression for pure-AC sources; DC must default to 0 while AC stays 1.
///
/// Tags: [regression,frontend]
#[test]
fn ngspice_vsource_pure_ac() {
    let sim = parse("V1 1 0 AC 1\n.op\n");

    assert_eq!(
        sim.store.vsources.names.len(),
        1,
        "expected a voltage source"
    );
    assert_eq!(
        sim.store.vsources.value(0),
        0.0,
        "pure AC sources default to DC 0"
    );
    assert_eq!(sim.store.vsources.ac_values[0], Some(1.0));
}

/// Combined DC and AC values parse on one source
///
/// **Given** `V1 1 0 DC -5 AC 1` (bias and small signal on one source)
/// **When** the frontend parses it
/// **Then** DC value -5 and AC magnitude 1 are both preserved
///
/// **Characterization**
/// - Regression for combined DC and AC specs; both values must be preserved.
///
/// Tags: [regression,frontend]
#[test]
fn ngspice_vsource_dc_and_ac() {
    let sim = parse("V1 1 0 DC -5 AC 1\n.op\n");

    assert_eq!(
        sim.store.vsources.names.len(),
        1,
        "expected a voltage source"
    );
    assert_eq!(sim.store.vsources.value(0), -5.0);
    assert_eq!(sim.store.vsources.ac_values[0], Some(1.0));
}

/// Standard .ac sweep order parses
///
/// **Given** `.ac dec 10 1k 100meg` (ngspice order: type, points, fstart, fend)
/// **When** the frontend parses it
/// **Then** the AC command carries fstart=1000, fend=1e8, 10 points, Dec mode
///
/// **Characterization**
/// - Regression for the ngspice .ac order (type points fstart fend); compares the full command value.
///
/// Tags: [regression,frontend]
#[test]
fn ngspice_ac_standard_order() {
    let sim = parse("V1 1 0 1\nR1 1 0 1000\n.ac dec 10 1k 100meg\n");

    assert_eq!(
        sim.commands[0],
        SimulationCommand::Ac(AcSweep::new(1000.0, 1.0e8, 10, ACMode::Dec)),
        "standard .ac order: type points fstart fend"
    );
}

/// .out accepts the V(node) voltage-function form
///
/// **Given** `.out V(2)`
/// **When** the frontend parses it
/// **Then** the output target is the node `2`, not the literal `V(2)`
///
/// **Characterization**
/// - Regression for V(node) output syntax; the target must resolve to node 2, not the literal.
///
/// Tags: [regression,frontend]
#[test]
fn ngspice_out_voltage_function() {
    let sim = parse("V1 1 0 1\nR1 1 2 1000\nR2 2 0 1000\n.out V(2)\n.op\n");

    let option = sim
        .options
        .iter()
        .find_map(|o| match o {
            SimulationOption::Out(nodes) => Some(nodes),
            _ => None,
        })
        .expect(".out must produce an Out option");
    assert_eq!(option.len(), 1);
    assert_eq!(*option[0], *"2", "V(2) must resolve to node 2");
}

/// Diode model name and parameters resolve
///
/// **Given** `D1 0 2 DZENER` with `.model DZENER D (IS=1e-9 N=1.5 BV=5.0
///         IBV=1e-3)` - a model name starting with 'D' as SPICE
///         convention dictates
/// **When** the frontend parses the netlist and the diode resolves the model
/// **Then** the diode carries the model name and, after model resolution,
///         the model parameters IS and BV (this pins the pair-stream bug
///         where the silent SPACE pair swallowed the model name and the
///         inline model-type alternation consumed the first parameter)
///
/// **Characterization**
/// - Regression for the pair-stream bug with D-prefixed model names;
/// - checks IS/N/BV/IBV. The IS oracle reuses the production temperature
/// - helper, so that factor is not independently verified.
///
/// Tags: [regression,frontend,fragile]
#[test]
fn ngspice_diode_model_resolution() {
    let sim = parse(
        ".model DZENER D (IS=1e-9 N=1.5 BV=5.0 IBV=1e-3)\nV1 1 0 0\nR1 1 2 1k\nD1 0 2 DZENER\n.op\n",
    );

    assert_eq!(sim.store.diodes.names.len(), 1, "expected a diode");
    assert!(
        sim.store.diodes.model_names[0]
            .as_ref()
            .is_some_and(|name| name.as_ref() == "DZENER"),
        "model names starting with 'D' must be accepted"
    );

    // Model resolution runs when the Simulator is constructed; apply it
    // directly to a store clone with the parsed model registry.
    let mut store = sim.store.clone();
    store.resolve_models(&sim.models);

    let options = &store.diodes.options[0];
    assert_eq!(
        options.is,
        1e-9 * is_temperature_factor(TEMP, 1.5, 1.11, 3.0, TEMP_NOMINAL),
        "IS must come from the model (temperature-scaled), not the default"
    );
    assert_eq!(options.n, 1.5, "N must come from the model");
    assert_eq!(options.bv, Some(5.0), "BV must come from the model");
    assert_eq!(options.ibv, Some(1e-3), "IBV must come from the model");
}
