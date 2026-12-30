use std::sync::Arc;

use crate::{
    Simulation,
    frontends::Frontend,
    models::{NodeRef, Unit, Variable},
    sim::commands::{ACMode, AcSweep, SimulationCommand},
    sim::options::SimulationOption,
};

use super::super::spice::*;

/// The store's node reference for the variable at `idx` - the store encodes
/// nodes 1-based (variable 0 is reference 1), ground is `None`.
fn node_at(idx: usize) -> NodeRef {
    Some(std::num::NonZeroU32::new((idx + 1) as u32).expect("valid node"))
}

/// Test parsing a single resistor from SPICE netlist file
///
/// **Given** a SPICE file containing one resistor (R1) connected to node 1 with 20 ohm value
/// **When** the SPICE frontend parses the file
/// **Then** one resistor element is created with correct node connections and value
///
/// **Characterization**
/// - Parses one resistor and compares the whole bundle (nodes, value) to an independently built expected value.
///
/// Tags: [contract,frontend]
#[test]
fn parse_resistor1() {
    // Given: SPICE file with single resistor
    let parser =
        SpiceFrontend::new("src/frontends/tests/spice_files/parse_resistor1.cir".to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options: _,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: verify parsed elements match expected values
    assert_eq!(store.resistors.names.len(), 1);
    assert_eq!(commands.len(), 0);
    assert_eq!(store.resistors.names[0].as_ref(), "R1");
    assert_eq!(store.resistors.nodes[0], [None, node_at(0)]);
    assert_eq!(store.resistors.values[0], 20.0);

    assert_eq!(variables.len(), 1);
}

/// Test parsing two resistors from SPICE netlist file
///
/// **Given** a SPICE file containing two resistors (R1, R2) with different node connections
/// **When** the SPICE frontend parses the file
/// **Then** two resistor elements are created with correct node connections and values
///
/// **Characterization**
/// - Two resistors compared field-by-field plus variable names; catches node-ordering mistakes.
///
/// Tags: [contract,frontend]
#[test]
fn parse_resistor2() {
    // Given: SPICE file with two resistors
    let parser =
        SpiceFrontend::new("src/frontends/tests/spice_files/parse_resistor2.cir".to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options: _,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: verify parsed elements match expected values
    assert_eq!(store.resistors.names.len(), 2);
    assert_eq!(commands.len(), 0);
    assert_eq!(store.resistors.names[0].as_ref(), "R1");
    assert_eq!(store.resistors.nodes[0], [None, node_at(0)]);
    assert_eq!(store.resistors.values[0], 20.0);
    assert_eq!(store.resistors.names[1].as_ref(), "R2");
    assert_eq!(store.resistors.nodes[1], [node_at(0), node_at(1)]);
    assert_eq!(store.resistors.values[1], 20.0);
    assert_eq!(*variables[0].name(), String::from("1"));
    assert_eq!(*variables[1].name(), String::from("2"));
}
/// Test parsing a single voltage source from SPICE netlist file
///
/// **Given** a SPICE file containing one voltage source (V1) with 10V
/// **When** the SPICE frontend parses the file
/// **Then** one voltage source element is created with correct branch variable and node
///
/// **Characterization**
/// - Whole VSourceBundle equality plus branch/node variable names.
///
/// Tags: [contract,frontend]
#[test]
fn parse_vsource1() {
    // Given: SPICE file with single voltage source
    let parser =
        SpiceFrontend::new("src/frontends/tests/spice_files/parse_vsource1.cir".to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options: _,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: verify parsed elements match expected values
    assert_eq!(store.vsources.names.len(), 1);
    assert_eq!(commands.len(), 0);
    assert_eq!(store.vsources.names[0].as_ref(), "V1");
    assert_eq!(store.vsources.branch[0], node_at(0));
    assert_eq!(store.vsources.nodes[0], [None, node_at(1)]);
    assert_eq!(store.vsources.value(0), 10.0);
    assert_eq!(store.vsources.ac_values[0], None);
    assert_eq!(*variables[0].name(), String::from("V1#branch"));
    assert_eq!(*variables[1].name(), String::from("1"));
}
/// Test parsing two voltage sources from SPICE netlist file
///
/// **Given** a SPICE file containing two voltage sources (V1=10V, V2=20V)
/// **When** the SPICE frontend parses the file
/// **Then** two voltage source elements and one simulation command are created
///
/// **Characterization**
/// - Two sources compared to expected bundles and variable table; catches branch index errors.
///
/// Tags: [contract,frontend]
#[test]
fn parse_vsource2() {
    // Given: SPICE file with two voltage sources
    let parser =
        SpiceFrontend::new("src/frontends/tests/spice_files/parse_vsource2.cir".to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options: _,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: verify parsed elements match expected values
    assert_eq!(store.len(), 3);
    assert_eq!(commands.len(), 1);
    assert_eq!(store.vsources.names.len(), 2);
    assert_eq!(store.vsources.names[0].as_ref(), "V1");
    assert_eq!(store.vsources.branch[0], node_at(0));
    assert_eq!(store.vsources.nodes[0], [None, node_at(1)]);
    assert_eq!(store.vsources.value(0), 10.0);
    assert_eq!(store.vsources.ac_values[0], None);
    assert_eq!(store.vsources.names[1].as_ref(), "V2");
    assert_eq!(store.vsources.branch[1], node_at(2));
    assert_eq!(store.vsources.nodes[1], [None, node_at(3)]);
    assert_eq!(store.vsources.value(1), 20.0);
    assert_eq!(store.vsources.ac_values[1], None);
    assert_eq!(*variables[0].name(), String::from("V1#branch"));
    assert_eq!(*variables[1].name(), String::from("1"));
    assert_eq!(*variables[2].name(), String::from("V2#branch"));
    assert_eq!(*variables[3].name(), String::from("2"));
}

/// Test parsing voltage source and resistor from SPICE netlist file
///
/// **Given** a SPICE file containing one voltage source (V1) and one resistor (R1)
/// **When** the SPICE frontend parses the file
/// **Then** one voltage source and one resistor are created with correct connections
///
/// **Characterization**
/// - Mixed V and R netlist compared to expected bundles and variable count.
///
/// Tags: [contract,frontend]
#[test]
fn parse_vr() {
    // Given: SPICE file with voltage source and resistor
    let parser = SpiceFrontend::new("src/frontends/tests/spice_files/parse_vr.cir".to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options: _,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: verify parsed elements match expected values
    assert_eq!(store.vsources.names.len(), 1);
    assert_eq!(store.resistors.names.len(), 1);
    assert_eq!(commands.len(), 0);
    assert_eq!(store.vsources.names[0].as_ref(), "V1");
    assert_eq!(store.vsources.branch[0], node_at(0));
    assert_eq!(store.vsources.nodes[0], [None, node_at(1)]);
    assert_eq!(store.vsources.value(0), 10.0);
    assert_eq!(store.vsources.ac_values[0], None);
    assert_eq!(store.resistors.names[0].as_ref(), "R1");
    assert_eq!(store.resistors.nodes[0], [node_at(1), None]);
    assert_eq!(store.resistors.values[0], 20.0);
    assert_eq!(*variables[0].name(), String::from("V1#branch"));
    assert_eq!(*variables[1].name(), String::from("1"));
    assert_eq!(variables.len(), 2);
}

/// Test parsing invalid SPICE netlist file (expected to panic)
///
/// **Given** a SPICE file containing invalid/malformed content
/// **When** the SPICE frontend attempts to parse the file
/// **Then** parsing panics due to invalid input
///
/// **Characterization**
/// - Expects a panic on malformed input, but does not check the panic source, so any unrelated panic passes.
///
/// Tags: [contract,frontend,fragile]
#[test]
#[should_panic]
fn parse_wrong1() {
    // Given: SPICE file with invalid content
    let parser = SpiceFrontend::new("src/frontends/tests/spice_files/parse_wrong1.cir".to_string());
    // When: SPICE frontend attempts to parse (should panic)
    let Simulation {
        commands: _,
        options: _,
        store,
        ..
    } = parser.simulation().expect("parse");

    println!("{store:?}")
}

/// Test parsing a single diode from SPICE netlist file
///
/// **Given** a SPICE file containing one diode (D1) connected to node 1
/// **When** the SPICE frontend parses the file
/// **Then** one diode element is created with correct node connection
///
/// **Characterization**
/// - Single diode compared as a whole bundle plus node variable.
///
/// Tags: [contract,frontend]
#[test]
fn parse_diode1() {
    // Given: SPICE file with single diode
    let parser = SpiceFrontend::new("src/frontends/tests/spice_files/parse_diode1.cir".to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options: _,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: verify parsed elements match expected values
    assert_eq!(store.diodes.names.len(), 1);
    assert_eq!(commands.len(), 0);
    assert_eq!(store.diodes.names[0].as_ref(), "D1");
    assert_eq!(store.diodes.nodes[0], [None, node_at(0)]);
    assert_eq!(store.diodes.model_names[0], None);
    assert_eq!(*variables[0].name(), String::from("1"));
}

/// Test parsing two diodes from SPICE netlist file
///
/// **Given** a SPICE file containing two diodes (D1, D2) with different node connections
/// **When** the SPICE frontend parses the file
/// **Then** two diode elements are created with correct node connections
///
/// **Characterization**
/// - Two diodes compared as bundles plus variable names.
///
/// Tags: [contract,frontend]
#[test]
fn parse_diode2() {
    // Given: SPICE file with two diodes
    let parser = SpiceFrontend::new("src/frontends/tests/spice_files/parse_diode2.cir".to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options: _,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: verify parsed elements match expected values
    assert_eq!(store.diodes.names.len(), 2);
    assert_eq!(commands.len(), 0);
    assert_eq!(store.diodes.names[0].as_ref(), "D1");
    assert_eq!(store.diodes.nodes[0], [None, node_at(0)]);
    assert_eq!(store.diodes.model_names[0], None);
    assert_eq!(store.diodes.names[1].as_ref(), "D2");
    assert_eq!(store.diodes.nodes[1], [node_at(0), node_at(1)]);
    assert_eq!(store.diodes.model_names[1], None);
    assert_eq!(*variables[0].name(), String::from("1"));
    assert_eq!(*variables[1].name(), String::from("2"));
}

/// Test regression parsing of complex SPICE netlist file
///
/// **Given** a SPICE file containing multiple elements and commands (regression test)
/// **When** the SPICE frontend parses the file
/// **Then** correct number of variables, elements, and commands are created
///
/// **Characterization**
/// - Regression netlist: only counts of variables, elements and commands are asserted; the debug print is unchecked.
///
/// Tags: [regression,frontend]
#[test]
fn parse_regression1() {
    // Given: SPICE file for regression testing
    let parser = SpiceFrontend::new("src/frontends/tests/spice_files/regression1.cir".to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options: _,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: verify counts of parsed elements
    assert_eq!(variables.len(), 5);
    assert_eq!(store.len(), 5);
    assert_eq!(commands.len(), 1);

    println!("{store:?}",);
}

/// Test parsing a single current source from SPICE netlist file
///
/// **Given** a SPICE file containing one current source (I1) with 5A
/// **When** the SPICE frontend parses the file
/// **Then** one current source element is created with correct node connection
///
/// **Characterization**
/// - Current source compared as a whole bundle plus node variable.
///
/// Tags: [contract,frontend]
#[test]
fn parse_isource1() {
    // Given: SPICE file with single current source
    let parser =
        SpiceFrontend::new("src/frontends/tests/spice_files/parse_isource1.cir".to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options: _,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: verify parsed elements match expected values
    assert_eq!(store.isources.names.len(), 1);
    assert_eq!(commands.len(), 0);
    assert_eq!(store.isources.names[0].as_ref(), "I1");
    assert_eq!(store.isources.nodes[0], [None, node_at(0)]);
    assert_eq!(store.isources.values[0], 5.0);
    assert_eq!(*variables[0].name(), String::from("1"));
}

/// Test parsing current source and resistor from SPICE netlist file
///
/// **Given** a SPICE file containing one current source (I1) and one resistor (R1)
/// **When** the SPICE frontend parses the file
/// **Then** one current source and one resistor are created with correct values
///
/// **Characterization**
/// - Current source and resistor compared to expected bundles; checks one variable only.
///
/// Tags: [contract,frontend]
#[test]
fn parse_isource2() {
    // Given: SPICE file with current source and resistor
    let parser =
        SpiceFrontend::new("src/frontends/tests/spice_files/parse_isource2.cir".to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options: _,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: verify parsed elements match expected values
    assert_eq!(store.isources.names.len(), 1);
    assert_eq!(store.resistors.names.len(), 1);
    assert_eq!(commands.len(), 0);
    assert_eq!(store.isources.names[0].as_ref(), "I1");
    assert_eq!(store.isources.nodes[0], [None, node_at(0)]);
    assert_eq!(store.isources.values[0], 3.5);
    assert_eq!(store.resistors.names[0].as_ref(), "R1");
    assert_eq!(store.resistors.nodes[0], [node_at(0), None]);
    assert_eq!(store.resistors.values[0], 10.0);
    assert_eq!(variables.len(), 1);
    assert_eq!(*variables[0].name(), *"1");
}

/// Test parsing SPICE netlist with include directive
///
/// **Given** a SPICE file that includes another netlist file via .include directive
/// **When** the SPICE frontend parses the main file (processing includes)
/// **Then** elements from both files are parsed correctly
///
/// **Characterization**
/// - .include must pull in the referenced file; both elements are compared to expected bundles.
///
/// Tags: [contract,frontend,integration]
#[test]
fn parse_with_include() {
    // Given: SPICE file with include directive
    let main_path = "src/frontends/tests/spice_files/parse_include.cir";

    let parser = SpiceFrontend::new(main_path.to_string());

    // When: SPICE frontend parses the file (including referenced files)
    let Simulation {
        commands,
        options: _,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: verify included file elements are parsed correctly
    assert_eq!(store.isources.names.len(), 1);
    assert_eq!(store.resistors.names.len(), 1);
    assert_eq!(commands.len(), 0);

    assert_eq!(store.isources.names[0].as_ref(), "I1");
    assert_eq!(store.isources.nodes[0], [None, node_at(0)]);
    assert_eq!(store.isources.values[0], 3.5);

    assert_eq!(store.resistors.names[0].as_ref(), "R1");
    assert_eq!(store.resistors.nodes[0], [node_at(0), None]);
    assert_eq!(store.resistors.values[0], 10.0);

    // Ensure that the variables are parsed correctly
    assert_eq!(variables.len(), 1);
    assert_eq!(*variables[0].name(), String::from("1"));
}

/// Test parsing AC analysis command from SPICE netlist
///
/// **Given** a SPICE file with voltage source, resistor, capacitor, and AC analysis command
/// **When** the SPICE frontend parses the file
/// **Then** elements and AC simulation command with Lin mode are created correctly
///
/// **Characterization**
/// - AC sweep: variables, element names and the exact AcSweep command (Lin mode).
///
/// Tags: [contract,frontend]
#[test]
fn parse_ac() {
    // Given: SPICE file with AC analysis configuration
    let main_path = "src/frontends/tests/spice_files/parse_ac.cir";

    let parser = SpiceFrontend::new(main_path.to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options: _,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: verify variables, elements, and AC command
    assert_eq!(
        variables[0],
        Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0)
    );
    assert_eq!(variables[1], Variable::new(Arc::from("1"), Unit::Volt, 1));
    assert_eq!(variables[2], Variable::new(Arc::from("2"), Unit::Volt, 2));

    assert_eq!(store.vsources.names[0].as_ref(), "V1");
    assert_eq!(store.resistors.names[0].as_ref(), "R1");
    assert_eq!(store.capacitors.names[0].as_ref(), "C1");

    assert_eq!(
        commands[0],
        SimulationCommand::Ac(AcSweep::new(1.0, 1000.0, 10, ACMode::Lin))
    )
}

/// Test parsing AC analysis with linear sweep mode
///
/// **Given** a SPICE file with AC analysis specifying linear frequency sweep
/// **When** the SPICE frontend parses the file
/// **Then** AC command with Lin mode and correct frequency parameters is created
///
/// **Characterization**
/// - Same shape for the Lin variant; the mode is the only thing distinguishing it.
///
/// Tags: [contract,frontend]
#[test]
fn parse_ac_lin() {
    // Given: SPICE file with AC linear sweep
    let main_path = "src/frontends/tests/spice_files/parse_ac_lin.cir";

    let parser = SpiceFrontend::new(main_path.to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options: _,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: verify AC command uses Lin mode
    assert_eq!(
        variables[0],
        Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0)
    );
    assert_eq!(variables[1], Variable::new(Arc::from("1"), Unit::Volt, 1));
    assert_eq!(variables[2], Variable::new(Arc::from("2"), Unit::Volt, 2));

    assert_eq!(store.vsources.names[0].as_ref(), "V1");
    assert_eq!(store.resistors.names[0].as_ref(), "R1");
    assert_eq!(store.capacitors.names[0].as_ref(), "C1");

    assert_eq!(
        commands[0],
        SimulationCommand::Ac(AcSweep::new(1.0, 1000.0, 10, ACMode::Lin))
    )
}

/// Test parsing AC analysis with decade sweep mode
///
/// **Given** a SPICE file with AC analysis specifying decade frequency sweep
/// **When** the SPICE frontend parses the file
/// **Then** AC command with Dec mode and correct frequency parameters is created
///
/// **Characterization**
/// - Same shape for the Dec variant; asserts ACMode::Dec.
///
/// Tags: [contract,frontend]
#[test]
fn parse_ac_dec() {
    // Given: SPICE file with AC decade sweep
    let main_path = "src/frontends/tests/spice_files/parse_ac_dec.cir";

    let parser = SpiceFrontend::new(main_path.to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options: _,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: verify AC command uses Dec mode
    assert_eq!(
        variables[0],
        Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0)
    );
    assert_eq!(variables[1], Variable::new(Arc::from("1"), Unit::Volt, 1));
    assert_eq!(variables[2], Variable::new(Arc::from("2"), Unit::Volt, 2));

    assert_eq!(store.vsources.names[0].as_ref(), "V1");
    assert_eq!(store.resistors.names[0].as_ref(), "R1");
    assert_eq!(store.capacitors.names[0].as_ref(), "C1");

    assert_eq!(
        commands[0],
        SimulationCommand::Ac(AcSweep::new(1.0, 1000.0, 10, ACMode::Dec))
    )
}

/// Test parsing AC analysis with octave sweep mode
///
/// **Given** a SPICE file with AC analysis specifying octave frequency sweep
/// **When** the SPICE frontend parses the file
/// **Then** AC command with Oct mode and correct frequency parameters is created
///
/// **Characterization**
/// - Same shape for the Oct variant; asserts ACMode::Oct.
///
/// Tags: [contract,frontend]
#[test]
fn parse_ac_oct() {
    // Given: SPICE file with AC octave sweep
    let main_path = "src/frontends/tests/spice_files/parse_ac_oct.cir";

    let parser = SpiceFrontend::new(main_path.to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options: _,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: verify AC command uses Oct mode
    assert_eq!(
        variables[0],
        Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0)
    );
    assert_eq!(variables[1], Variable::new(Arc::from("1"), Unit::Volt, 1));
    assert_eq!(variables[2], Variable::new(Arc::from("2"), Unit::Volt, 2));

    assert_eq!(store.vsources.names[0].as_ref(), "V1");
    assert_eq!(store.resistors.names[0].as_ref(), "R1");
    assert_eq!(store.capacitors.names[0].as_ref(), "C1");

    assert_eq!(
        commands[0],
        SimulationCommand::Ac(AcSweep::new(1.0, 1000.0, 10, ACMode::Oct))
    )
}

/// Test parsing voltage source with AC option parameter
///
/// **Given** a SPICE file with voltage source specifying AC amplitude parameter
/// **When** the SPICE frontend parses the file
/// **Then** voltage source includes AC value and AC command is created
///
/// **Characterization**
/// - Checks the VSource carries the AC amplitude (full bundle equality) plus the AC command.
///
/// Tags: [contract,frontend]
#[test]
fn parse_vsource_ac_option() {
    // Given: SPICE file with VSource AC option
    let main_path = "src/frontends/tests/spice_files/parse_vsource_ac.cir";

    let parser = SpiceFrontend::new(main_path.to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options: _,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: verify VSource has AC value and AC command exists
    assert_eq!(
        variables[0],
        Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0)
    );
    assert_eq!(variables[1], Variable::new(Arc::from("1"), Unit::Volt, 1));
    assert_eq!(variables[2], Variable::new(Arc::from("2"), Unit::Volt, 2));

    assert_eq!(store.vsources.names[0].as_ref(), "V1");
    assert_eq!(store.resistors.names[0].as_ref(), "R1");
    assert_eq!(store.resistors.names[1].as_ref(), "R2");

    assert_eq!(store.vsources.branch[0], node_at(0));
    assert_eq!(store.vsources.nodes[0], [None, node_at(1)]);
    assert_eq!(store.vsources.value(0), 10.0);
    assert_eq!(store.vsources.ac_values[0], Some(1.0));
    assert_eq!(
        commands[0],
        SimulationCommand::Ac(AcSweep::new(1.0, 1000.0, 10, ACMode::Lin))
    )
}

/// Test parsing single-source DC sweep command
///
/// **Given** a SPICE file with DC sweep command for single voltage source
/// **When** the SPICE frontend parses the file
/// **Then** DC command with correct source, start, stop, and step values is created
///
/// **Characterization**
/// - Single-source DC sweep: variables, names and exact Dc command parameters.
///
/// Tags: [contract,frontend]
#[test]
fn parse_dc_single() {
    // Given: SPICE file with single-source DC sweep
    let main_path = "src/frontends/tests/spice_files/parse_dc_0.cir";

    let parser = SpiceFrontend::new(main_path.to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options: _,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: verify DC command parameters
    assert_eq!(
        variables[0],
        Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0)
    );
    assert_eq!(variables[1], Variable::new(Arc::from("1"), Unit::Volt, 1));
    assert_eq!(variables[2], Variable::new(Arc::from("2"), Unit::Volt, 2));

    assert_eq!(store.vsources.names[0].as_ref(), "V1");
    assert_eq!(store.resistors.names[0].as_ref(), "R1");
    assert_eq!(store.resistors.names[1].as_ref(), "R2");

    assert_eq!(
        commands[0],
        SimulationCommand::Dc(Arc::from("V1"), 1.0, 10.0, 0.1, None)
    )
}

/// Test parsing dual-source DC sweep command
///
/// **Given** a SPICE file with DC sweep command for two voltage sources (nested sweep)
/// **When** the SPICE frontend parses the file
/// **Then** DC command with primary and secondary source parameters is created
///
/// **Characterization**
/// - Nested DC sweep: exact Dc command with the secondary source tuple.
///
/// Tags: [contract,frontend]
#[test]
fn parse_dc_double() {
    // Given: SPICE file with dual-source DC sweep
    let main_path = "src/frontends/tests/spice_files/parse_dc_1.cir";

    let parser = SpiceFrontend::new(main_path.to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options: _,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: verify nested DC command parameters
    assert_eq!(
        variables[0],
        Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0)
    );
    assert_eq!(variables[1], Variable::new(Arc::from("1"), Unit::Volt, 1));
    assert_eq!(
        variables[2],
        Variable::new(Arc::from("V2#branch"), Unit::Ampere, 2)
    );
    assert_eq!(variables[3], Variable::new(Arc::from("3"), Unit::Volt, 3));
    assert_eq!(variables[4], Variable::new(Arc::from("2"), Unit::Volt, 4));

    assert_eq!(store.vsources.names[0].as_ref(), "V1");
    assert_eq!(store.vsources.names[1].as_ref(), "V2");
    assert_eq!(store.resistors.names[0].as_ref(), "R1");
    assert_eq!(store.resistors.names[1].as_ref(), "R2");
    assert_eq!(store.resistors.names[2].as_ref(), "R3");

    assert_eq!(
        commands[0],
        SimulationCommand::Dc(
            Arc::from("V1"),
            1.0,
            10.0,
            0.1,
            Some((Arc::from("V2"), 1.0, 10.0, 0.1))
        )
    )
}

/// Test parsing MOSFET element from SPICE netlist
///
/// **Given** a SPICE file containing MOSFET (M1) with voltage sources and DC sweep
/// **When** the SPICE frontend parses the file
/// **Then** MOSFET element and DC command are created correctly
///
/// **Characterization**
/// - Checks variable table, element names and DC command, but the MOSFET element's own parameters are never asserted.
///
/// Tags: [contract,frontend,fragile]
#[test]
fn parse_mosfet() {
    // Given: SPICE file with MOSFET
    let main_path = "src/frontends/tests/spice_files/parse_mosfet.cir";

    let parser = SpiceFrontend::new(main_path.to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options: _,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: verify MOSFET element and DC command
    assert_eq!(
        variables[0],
        Variable::new(Arc::from("V1#branch"), Unit::Ampere, 0)
    );
    assert_eq!(variables[1], Variable::new(Arc::from("1"), Unit::Volt, 1));
    assert_eq!(
        variables[2],
        Variable::new(Arc::from("V2#branch"), Unit::Ampere, 2)
    );
    assert_eq!(variables[3], Variable::new(Arc::from("2"), Unit::Volt, 3));

    assert_eq!(store.vsources.names[0].as_ref(), "V1");
    assert_eq!(store.vsources.names[1].as_ref(), "V2");
    assert_eq!(store.mosfets.names[0].as_ref(), "M1");

    assert_eq!(
        commands[0],
        SimulationCommand::Dc(Arc::from("V0"), 0.0, 5.0, 0.1, None)
    )
}

/// Test parsing SPICE netlist with .out option
///
/// **Given** a SPICE file containing .out output specification
/// **When** the SPICE frontend parses the file
/// **Then** parsing completes successfully
///
/// **Characterization**
/// - Only requires the file to parse; nothing is asserted on the resulting options.
///
/// Tags: [tautology,frontend,needs-oracle]
#[test]
fn parse_out1() {
    // Given: SPICE file with .out option
    let main_path = "src/frontends/tests/spice_files/parse_out1.cir";

    let parser = SpiceFrontend::new(main_path.to_string());

    // When: SPICE frontend parses the file
    let Simulation { .. } = parser.simulation().expect("parse");
}

/// Test parsing minimal SPICE circuit
///
/// **Given** a minimal SPICE circuit file
/// **When** the SPICE frontend parses the file
/// **Then** simulation structure is created (debug output)
///
/// **Characterization**
/// - Smoke test: parse must not error; all parsed values are printed and never checked.
///
/// Tags: [tautology,frontend,needs-oracle]
#[test]
fn parse_minimal_circuit() {
    // Given: minimal SPICE circuit file
    let main_path = "src/frontends/tests/spice_files/parse_minimal_circuit.cir";
    let parser = SpiceFrontend::new(main_path.to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: output parsed components for debugging
    println!("{commands:?}");
    println!("{options:?}");
    println!("{store:?}");
    println!("{variables:?}");
}

/// Test parsing transient analysis SPICE circuit
///
/// **Given** a SPICE circuit file with transient analysis command
/// **When** the SPICE frontend parses the file
/// **Then** simulation structure with transient command is created (debug output)
///
/// **Characterization**
/// - Smoke test: parse must not error; transient command content is only printed.
///
/// Tags: [tautology,frontend,needs-oracle]
#[test]
fn parse_minimal_tran() {
    // Given: SPICE circuit with transient analysis
    let main_path = "src/frontends/tests/spice_files/parse_tran.cir";
    let parser = SpiceFrontend::new(main_path.to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: output parsed components for debugging
    println!("{commands:?}");
    println!("{options:?}");
    println!("{store:?}");
    println!("{variables:?}");
}

/// Test parsing SPICE circuit with gain element
///
/// **Given** a SPICE circuit file containing a gain element
/// **When** the SPICE frontend parses the file
/// **Then** simulation structure with gain element is created (debug output)
///
/// **Characterization**
/// - Smoke test: parse must not error; gain element content is only printed.
///
/// Tags: [tautology,frontend,needs-oracle]
#[test]
fn parse_gain() {
    // Given: SPICE circuit with gain element
    let main_path = "src/frontends/tests/spice_files/parse_gain.cir";
    let parser = SpiceFrontend::new(main_path.to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: output parsed components for debugging
    println!("{commands:?}");
    println!("{options:?}");
    println!("{store:?}");
    println!("{variables:?}");
}

/// Test parsing SPICE circuit with sine wave voltage source
///
/// **Given** a SPICE circuit file containing sine wave voltage source
/// **When** the SPICE frontend parses the file
/// **Then** simulation structure with sine source is created (debug output)
///
/// **Characterization**
/// - Smoke test: parse must not error; sine source content is only printed.
///
/// Tags: [tautology,frontend,needs-oracle]
#[test]
fn parse_sine() {
    // Given: SPICE circuit with sine wave source
    let main_path = "src/frontends/tests/spice_files/parse_sine.cir";
    let parser = SpiceFrontend::new(main_path.to_string());

    // When: SPICE frontend parses the file
    let Simulation {
        commands,
        options,
        store,
        variables,
        ..
    } = parser.simulation().expect("parse");

    // Then: output parsed components for debugging
    println!("{commands:?}");
    println!("{options:?}");
    println!("{store:?}");
    println!("{variables:?}");
}

/// Test parsing `.options autotune` from a SPICE netlist
///
/// **Given** a SPICE netlist with a bare `.options autotune` and one with
///         `.options autotune=0`
/// **When** the SPICE frontend parses the netlist
/// **Then** the corresponding autotune options are produced
///
/// **Mutation coverage**
/// - `src/frontends/spice.rs` - `process_option`
///   (kills mutants in the autotune flag parsing)
///
/// **Characterization**
/// - Asserts the exact option vector for bare autotune and autotune=0; catches flag inversion.
///
/// Tags: [contract,frontend]
#[test]
fn parse_options_autotune() {
    // Given: a bare autotune flag
    let code = "R1 1 0 1k\nV1 1 0 1\n.options autotune\n.op";

    // When: the netlist is parsed
    let sim = SpiceFrontend::parse_spice_code(code).expect("parse");

    // Then: autotune is enabled
    assert_eq!(sim.options, vec![SimulationOption::AutoTune(true)]);

    // Given: an explicit zero value
    let code = "R1 1 0 1k\nV1 1 0 1\n.options autotune=0\n.op";

    // When: the netlist is parsed
    let sim = SpiceFrontend::parse_spice_code(code).expect("parse");

    // Then: autotune is disabled
    assert_eq!(sim.options, vec![SimulationOption::AutoTune(false)]);
}

/// Test parsing a multi-key `.options` line
///
/// **Given** a SPICE netlist whose `.options` line carries several
///         `key=value` assignments (in both orders)
/// **When** the SPICE frontend parses the netlist
/// **Then** every assignment becomes its own option - not just the first
///         key of the line
///
/// **Mutation coverage**
/// - `src/frontends/spice.rs` - `process_options`
///   (kills flattening the CMD_OPTIONS_PARAMS container into a single
///   string, which applied only the first key)
///
/// **Characterization**
/// - The 2026-12-29 RSHUNT parity work: the MOS corpus harness states
///   `.options temp=27 rshunt=1e9` in both decks; with the old
///   container-as-one-string parsing the rshunt assignment was silently
///   dropped whenever it did not come first.
///
/// Tags: [contract,frontend]
#[test]
fn parse_options_multiple_keys() {
    // Given: temp stated before rshunt
    let code = "R1 1 0 1k\nV1 1 0 1\n.options temp=27 rshunt=1e9\n.op";

    // When: the netlist is parsed
    let sim = SpiceFrontend::parse_spice_code(code).expect("parse");

    // Then: both options are present
    assert_eq!(
        sim.options,
        vec![SimulationOption::Temp(27.0), SimulationOption::RShunt(1e9)]
    );

    // Given: the reversed order
    let code = "R1 1 0 1k\nV1 1 0 1\n.options rshunt=1e9 temp=27\n.op";

    // When: the netlist is parsed
    let sim = SpiceFrontend::parse_spice_code(code).expect("parse");

    // Then: both options are present in statement order
    assert_eq!(
        sim.options,
        vec![SimulationOption::RShunt(1e9), SimulationOption::Temp(27.0)]
    );
}

/// `.temp` directive sets simulation temperature
///
/// **Given** a netlist with a standalone `.temp 50` directive
/// **When** the SPICE frontend parses it
/// **Then** a `SimulationOption::Temp(50.0)` is produced
#[test]
fn parse_temp_directive() {
    let code = "R1 1 0 1k\nV1 1 0 1\n.temp 50\n.op";
    let sim = SpiceFrontend::parse_spice_code(code).expect("parse");
    assert_eq!(sim.options, vec![SimulationOption::Temp(50.0)]);
}

/// Parenthesized PULSE waveform form is accepted.
#[test]
fn parse_pulse_parenthesized_form() {
    let code = "V1 1 0 PULSE(0 5 0 1n 1n 1u 2u)\nR1 1 0 1k\n.tran 1n 2u\n.end\n";
    SpiceFrontend::parse_spice_code(code).expect("parse");
}

/// Parenthesized SIN waveform form is accepted.
#[test]
fn parse_sin_parenthesized_form() {
    let code = "V1 1 0 SIN(0 1 1k 0)\nR1 1 0 1k\n.tran 1u 1m\n.end\n";
    SpiceFrontend::parse_spice_code(code).expect("parse");
}

/// `${name}` substitution is not silently accepted as a numeric value.
#[test]
fn dollar_brace_name_is_rejected_not_silently_parsed() {
    let code = "* t\nV1 1 0 ${V}\nR1 1 0 1k\n.op\n.end\n";
    let err = SpiceFrontend::parse_spice_code(code).expect_err("must fail parse");
    let msg = format!("{err}");
    assert!(!msg.is_empty());
}

/// Unsupported EXP waveform form is rejected (no silent wrong parse).
#[test]
fn exp_waveform_parenthesized_is_rejected_not_silently_parsed() {
    let code = "* t\nV1 1 0 EXP(0 1 0 1u 1m 1u)\nR1 1 0 1k\n.tran 1u 2m\n.end\n";
    SpiceFrontend::parse_spice_code(code).expect_err("must fail parse");
}

/// Unsupported PWL waveform form is rejected (no silent wrong parse).
#[test]
fn pwl_waveform_parenthesized_is_rejected_not_silently_parsed() {
    let code = "* t\nV1 1 0 PWL(0 0 1m 1)\nR1 1 0 1k\n.tran 1u 1m\n.end\n";
    SpiceFrontend::parse_spice_code(code).expect_err("must fail parse");
}

/// Unsupported SFFM waveform form is rejected (no silent wrong parse).
#[test]
fn sffm_waveform_parenthesized_is_rejected_not_silently_parsed() {
    let code = "* t\nV1 1 0 SFFM(0 1 1k 10 1k)\nR1 1 0 1k\n.tran 1u 1m\n.end\n";
    SpiceFrontend::parse_spice_code(code).expect_err("must fail parse");
}

/// Diode model-card RS/IKF are parsed (model params) and resolved.
#[test]
fn diode_model_card_rs_ikf_parsed_and_resolved() {
    let code = "* diode rs ikf\nV1 1 0 5\nR1 1 2 1k\nD1 2 0 DMOD\n.model DMOD D(IS=1e-14 N=1 RS=10 IKF=1e-3)\n.op\n.end\n";
    let sim = SpiceFrontend::parse_spice_code(code).expect("parse");
    let model = sim.models.get("DMOD").expect("model");
    assert_eq!(model.params.get("rs").copied(), Some(10.0));
    assert_eq!(model.params.get("ikf").copied(), Some(1e-3));
}

/// `.end` terminates a netlist without error
///
/// **Given** a netlist ending with a `.end` line
/// **When** the SPICE frontend parses it
/// **Then** the deck parses and the `.end` is ignored
///
/// **Characterization**
/// - Boundary check that a trailing .end is ignored: element and command counts stay correct.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn parse_trailing_end_directive() {
    let code = "V1 1 0 5\nR1 1 0 1k\n.op\n.end\n";
    let simulation = SpiceFrontend::parse_spice_code(code).expect("parse");
    assert_eq!(simulation.store.len(), 2);
    assert_eq!(simulation.commands.len(), 1);
}

/// Every SPICE element rule dispatches to its model
///
/// **Given** a deck containing one element of each dispatching kind
/// **When** the SPICE frontend parses it
/// **Then** every element becomes its expected model variant
///
/// **Mutation coverage**
/// - `src/frontends/spice.rs` - `SpiceFrontend::process_element`
///   (kills the `ELE_VSOURCE_SIN`, `ELE_VSOURCE_PULSE`, `ELE_BJT`,
///   `ELE_VCCS` and `ELE_CCCS` match-arm deletions: a deleted arm makes the
///   whole deck fail to parse)
#[test]
fn all_spice_element_kinds_are_dispatched() {
    let netlist = "* dispatch circuit\nV1 n1 0 5\n\
                   V2 n2 0 SINE 0 10 100 0\n\
                   V3 n3 0 PULSE 0 5 0 1u 1u 5u 10u\n\
                   I1 n5 0 0.01\n\
                   R1 n1 n5 1000\n\
                   D1 n6 0 DMOD\n\
                   Q1 n8 n1 0 QNPN\n\
                   M1 n7 n1 n20 n21 NMOSMOD\n\
                   G1 n17 0 n1 0 0.001\n\
                   F1 n18 0 V1 2.0\n\
                   .model DMOD D (is=1e-14 n=1)\n\
                   .model NMOSMOD NMOS (vto=1.0 kp=100u)\n\
                   .model QNPN NPN (bf=100)\n\
                   .op\n";
    let simulation = crate::frontends::create_simulation_from_spice(netlist).expect("parse");

    let store = &simulation.store;
    assert!(!store.vsources.names.is_empty(), "V");
    assert!(!store.vsource_sins.names.is_empty(), "SINE");
    assert!(!store.vsource_pulses.names.is_empty(), "PULSE");
    assert!(!store.isources.names.is_empty(), "I");
    assert!(!store.resistors.names.is_empty(), "R");
    assert!(!store.diodes.names.is_empty(), "D");
    assert!(!store.bjt1s.names.is_empty(), "Q");
    assert!(!store.mosfets.names.is_empty(), "M");
    assert!(!store.vccss.names.is_empty(), "G");
    assert!(!store.cccss.names.is_empty(), "F");
}

/// Every SPICE model-type keyword maps to its variant
///
/// **Given** each documented model type keyword in mixed case
/// **When** `ModelType::from_spice` is called
/// **Then** the matching variant is returned, and unknown tokens yield None
///
/// **Mutation coverage**
/// - `src/frontends/spice.rs` - `ModelType::from_spice`
///   (kills the "PNP" and "PJF" match-arm deletions)
#[test]
fn model_type_from_spice_maps_every_keyword() {
    use crate::frontends::spice::ModelType;

    assert_eq!(ModelType::from_spice("D"), Some(ModelType::Diode));
    assert_eq!(ModelType::from_spice("npn"), Some(ModelType::Npn));
    assert_eq!(ModelType::from_spice("PNP"), Some(ModelType::Pnp));
    assert_eq!(ModelType::from_spice("NMOS"), Some(ModelType::Nmos));
    assert_eq!(ModelType::from_spice("PMOS"), Some(ModelType::Pmos));
    assert_eq!(ModelType::from_spice("NJF"), Some(ModelType::Nfet));
    assert_eq!(ModelType::from_spice("PJF"), Some(ModelType::Pfet));
    assert_eq!(ModelType::from_spice("SW"), Some(ModelType::Sw));
    assert_eq!(ModelType::from_spice("CSW"), Some(ModelType::Csw));
    assert_eq!(ModelType::from_spice("bogus"), None);
}

/// The element parser reports exhaustion and falls back to its default
///
/// **Given** an element parser over "R1 1 0 1k"
/// **When** all remaining values are consumed
/// **Then** `has_more` becomes false and `parse_value_or_default` returns
/// the requested default
///
/// **Mutation coverage**
/// - `src/frontends/spice_parser_helpers.rs` - `SpiceElementParser::has_more`,
///   `SpiceElementParser::parse_value_or_default`
///   (kills the `true` FnValue and the `Ok(Default::default())` FnValue)
#[test]
fn element_parser_exhaustion_and_default() {
    use crate::frontends::spice::{Rule, SpiceParser};
    use crate::frontends::spice_parser_helpers::SpiceElementParser;
    use pest::Parser;

    let pair = SpiceParser::parse(Rule::SPICE, "R1 1 0 1k")
        .expect("parse")
        .flatten()
        .find(|p| p.as_rule() == Rule::ELE_RESISTOR)
        .expect("resistor pair");
    let mut parser = SpiceElementParser::new(pair);
    assert!(parser.has_more());
    let _ = parser.parse_remaining_values();
    assert!(!parser.has_more());
    assert_eq!(
        parser
            .parse_value_or_default("resistor", "R1", "value", 7.0)
            .expect("default"),
        7.0
    );
}
