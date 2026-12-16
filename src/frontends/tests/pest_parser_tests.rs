use pest::Parser;

use super::super::spice::*;

/// Test parsing minimal voltage source SPICE statement
///
/// **Given** a minimal voltage source statement "v 0 1 10"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds without errors
#[test]
fn process_minimal_vsource() {
    // Given: minimal voltage source SPICE statement
    let input = "v 0 1 10";
    // When: SPICE pest parser processes the input
    let _ = SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing gain element SPICE statement
///
/// **Given** a gain element statement "A1 0 1 gain 10"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds and produces parse tree (debug output)
#[test]
fn process_gain() {
    // Given: gain element SPICE statement
    let input = "A1 0 1 gain 10";
    // When: SPICE pest parser processes the input
    let test = SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
    // Then: output parse tree for debugging
    println!("{test:?}")
}

/// Test parsing resistor with whitespace variations
///
/// **Given** a resistor statement with tabs and spaces "R1 0 \t 1 10"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds despite whitespace variations
#[test]
fn process_whitespace() {
    // Given: resistor statement with whitespace variations
    let input = "R1 0 \t 1 10";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing minimal resistor SPICE statement
///
/// **Given** a minimal resistor statement "r 1 2 100"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds without errors
#[test]
fn process_minimal_resistor() {
    // Given: minimal resistor SPICE statement
    let input = "r 1 2 100";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing resistor with uppercase designator
///
/// **Given** a resistor statement with uppercase "R 1 2 100"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds (case insensitive)
#[test]
fn process_resistor_case() {
    // Given: resistor statement with uppercase designator
    let input = "R 1 2 100";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing voltage source with different case variations
///
/// **Given** voltage source statements "V1 1 2 100" and "v1 1 2 100"
/// **When** the SPICE pest parser processes both inputs
/// **Then** both parse successfully (case insensitive)
#[test]
fn process_vsource_case() {
    // Given: voltage source with uppercase
    let input = "V1 1 2 100";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
    // Given: voltage source with lowercase
    let input = "v1 1 2 100";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing resistor with numeric designator
///
/// **Given** a resistor statement with designator "R1 1 2 100"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds without errors
#[test]
fn process_resistor_with_designator() {
    // Given: resistor statement with designator
    let input = "R1 1 2 100";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing minimal diode SPICE statement
///
/// **Given** a minimal diode statement "d 2 3"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds without errors
#[test]
fn process_minimal_diode() {
    // Given: minimal diode SPICE statement
    let input = "d 2 3";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing .op operating point command
///
/// **Given** an operating point command ".op"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds without errors
#[test]
fn process_op_command() {
    // Given: operating point command
    let input = ".op";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing .op command with mixed case
///
/// **Given** an operating point command with mixed case ".oP"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds (case insensitive)
#[test]
fn process_op_command_case() {
    // Given: operating point command with mixed case
    let input = ".oP";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing .dc sweep command
///
/// **Given** a DC sweep command ".dc V1 0 10 1"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds without errors
#[test]
fn process_dc_command() {
    // Given: DC sweep command
    let input = ".dc V1 0 10 1";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing .ac analysis command
///
/// **Given** an AC analysis command ".ac 1 10 100"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds without errors
#[test]
fn process_ac_command() {
    // Given: AC analysis command
    let input = ".ac 1 10 100";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing .tran transient analysis command
///
/// **Given** a transient analysis command ".tran 0.1 1"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds without errors
#[test]
fn process_tran_command() {
    // Given: transient analysis command
    let input = ".tran 0.1 1";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing .tran command with scientific notation suffix
///
/// **Given** a transient command with scientific notation ".tran 1e-3 1"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds with exponential notation
#[test]
fn process_with_suffix1() {
    // Given: transient command with scientific notation
    let input = ".tran 1e-3 1";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing resistor with scientific notation value
///
/// **Given** a resistor statement with scientific notation "R1 0 1 10e3"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds with exponential value
#[test]
fn process_with_suffix2() {
    // Given: resistor with scientific notation value
    let input = "R1 0 1 10e3";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing resistor with named nodes
///
/// **Given** a resistor statement with named nodes "R1 INPUT OUTPUT 10e3"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds with alphanumeric node names
#[test]
fn process_node() {
    // Given: resistor with named nodes
    let input = "R1 INPUT OUTPUT 10e3";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing multiple SPICE statements on separate lines
///
/// **Given** two SPICE statements on separate lines
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds for multi-line input
#[test]
fn process_lines() {
    // Given: multiple SPICE statements on separate lines
    let input = "V1 0 N0 10\nR1 N0 N1 10";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing SPICE with empty lines and trailing whitespace
///
/// **Given** SPICE statements with empty lines and trailing spaces
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds despite whitespace variations
#[test]
fn process_empty_lines() {
    // Given: SPICE with empty lines and trailing whitespace
    let input = "V1 0 N0 10\n\nR1 N0 N1 10\n ";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing SPICE comment line
///
/// **Given** a comment line starting with asterisk "*Testcomment"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds recognizing comment
#[test]
fn process_comment() {
    // Given: SPICE comment line
    let input = "*Testcomment";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing multiple diodes (regression test)
///
/// **Given** two diode statements on separate lines
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds for multiple diode elements
#[test]
fn process_diode_regression1() {
    // Given: multiple diode statements
    let input = "D1 0 1\nD2 1 2";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing .include directive
///
/// **Given** an include directive ".include included.cir"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds recognizing include directive
#[test]
fn process_include() {
    // Given: include directive
    let input = ".include included.cir";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing voltage source with AC parameter
///
/// **Given** a voltage source with AC specification "V1 0 1 10 AC 1"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds with AC parameter
#[test]
fn process_ac_vsource() {
    // Given: voltage source with AC parameter
    let input = "V1 0 1 10 AC 1";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing MOSFET with three terminals
///
/// **Given** a MOSFET statement "M0 1 2 3"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds for MOSFET element
#[test]
fn process_mos0() {
    // Given: MOSFET with three terminals
    let input = "M0 1 2 3";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing .out option with single node
///
/// **Given** an output specification ".out 1"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds for .out directive
#[test]
fn process_out_option1() {
    // Given: .out option with single node
    let input = ".out 1";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing .out option with multiple nodes
///
/// **Given** an output specification with multiple nodes ".out 1 2 3 4"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds for multi-node .out directive
#[test]
fn process_out_option2() {
    // Given: .out option with multiple nodes
    let input = ".out 1 2 3 4";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing .out option with trailing newline
///
/// **Given** an output specification with trailing newline ".out 1 2 3 4\n"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds with trailing whitespace
#[test]
fn process_out_option3() {
    // Given: .out option with trailing newline
    let input = ".out 1 2 3 4\n";
    // When: SPICE pest parser processes the input
    SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
}

/// Test parsing voltage source with sine waveform
///
/// **Given** a voltage source with sine specification "V1 0 1 sine 0 10 10 0"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds with sine parameters (debug output)
#[test]
fn process_sine() {
    // Given: voltage source with sine waveform
    let input = "V1 0 1 sine 0 10 10 0";
    // When: SPICE pest parser processes the input
    let test = SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
    // Then: output parse tree for debugging
    println!("{test:?}")
}

/// Test parsing voltage source with sin waveform (abbreviated)
///
/// **Given** a voltage source with abbreviated sin "V1 0 1 sin 0 10 10 0"
/// **When** the SPICE pest parser processes the input
/// **Then** parsing succeeds with abbreviated sine keyword
#[test]
fn process_sine2() {
    // Given: voltage source with abbreviated sin waveform
    let input = "V1 0 1 sin 0 10 10 0";
    // When: SPICE pest parser processes the input
    let test = SpiceParser::parse(Rule::SPICE, input)
        .expect("unsuccessful parse")
        .next()
        .expect("parse tree");
    // Then: output parse tree for debugging
    println!("{test:?}")
}
