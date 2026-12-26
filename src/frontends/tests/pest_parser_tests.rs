use pest::Parser;
use pest::iterators::Pair;

use super::super::spice::*;

/// The concrete kind of a directive: `ELE_*` for elements, `CMD_*` for
/// commands (or the directive rule itself, e.g. `DIRECTIVE_NODE_UNITS`).
fn statement_kind(directive: Pair<Rule>) -> Rule {
    let statement = directive.into_inner().next().expect("directive content");
    let kind = statement.as_rule();
    if matches!(kind, Rule::ELEMENT | Rule::COMMAND) {
        statement
            .into_inner()
            .next()
            .expect("statement kind")
            .as_rule()
    } else {
        kind
    }
}

/// Parse a SPICE snippet and return the concrete kind of every directive.
///
/// Comments are silent in the grammar and produce no entries.
fn parse_kinds(input: &str) -> Vec<Rule> {
    let mut pairs = SpiceParser::parse(Rule::SPICE, input).expect("unsuccessful parse");
    let spice = pairs.next().expect("parse tree");
    assert_eq!(spice.as_rule(), Rule::SPICE);
    assert!(
        pairs.next().is_none(),
        "SPICE yields exactly one top-level pair"
    );
    spice
        .into_inner()
        .filter(|pair| pair.as_rule() == Rule::DIRECTIVE)
        .map(statement_kind)
        .collect()
}

/// Test parsing minimal voltage source SPICE statement
///
/// **Given** a minimal voltage source statement "v 0 1 10"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `ELE_VSOURCE` directive
///
/// **Characterization**
/// - Minimal `v` statement must classify as ELE_VSOURCE.
///
/// Tags: [contract,frontend]
#[test]
fn process_minimal_vsource() {
    assert_eq!(parse_kinds("v 0 1 10"), vec![Rule::ELE_VSOURCE]);
}

/// Test parsing gain element SPICE statement
///
/// **Given** a gain element statement "A1 0 1 gain 10"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `ELE_GAIN` directive
///
/// **Characterization**
/// - Gain statement must classify as ELE_GAIN, not another element kind.
///
/// Tags: [contract,frontend]
#[test]
fn process_gain() {
    assert_eq!(parse_kinds("A1 0 1 gain 10"), vec![Rule::ELE_GAIN]);
}

/// Test parsing resistor with whitespace variations
///
/// **Given** a resistor statement with tabs and spaces "R1 0 \t 1 10"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `ELE_RESISTOR` directive
///
/// **Characterization**
/// - Tabs and multiple spaces between tokens must still parse as a resistor.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn process_whitespace() {
    assert_eq!(parse_kinds("R1 0 \t 1 10"), vec![Rule::ELE_RESISTOR]);
}

/// Test parsing minimal resistor SPICE statement
///
/// **Given** a minimal resistor statement "r 1 2 100"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `ELE_RESISTOR` directive
///
/// **Characterization**
/// - Lowercase minimal resistor must classify as ELE_RESISTOR.
///
/// Tags: [contract,frontend]
#[test]
fn process_minimal_resistor() {
    assert_eq!(parse_kinds("r 1 2 100"), vec![Rule::ELE_RESISTOR]);
}

/// Test parsing resistor with uppercase designator
///
/// **Given** a resistor statement with uppercase "R 1 2 100"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `ELE_RESISTOR` directive (case insensitive)
///
/// **Characterization**
/// - Uppercase designator must still be a resistor; case-insensitive grammar.
///
/// Tags: [contract,frontend]
#[test]
fn process_resistor_case() {
    assert_eq!(parse_kinds("R 1 2 100"), vec![Rule::ELE_RESISTOR]);
}

/// Test parsing voltage source with different case variations
///
/// **Given** voltage source statements "V1 1 2 100" and "v1 1 2 100"
/// **When** the SPICE pest parser processes both inputs
/// **Then** both yield exactly one `ELE_VSOURCE` directive
///
/// **Characterization**
/// - Both V1 and v1 must classify as ELE_VSOURCE.
///
/// Tags: [contract,frontend]
#[test]
fn process_vsource_case() {
    assert_eq!(parse_kinds("V1 1 2 100"), vec![Rule::ELE_VSOURCE]);
    assert_eq!(parse_kinds("v1 1 2 100"), vec![Rule::ELE_VSOURCE]);
}

/// Test parsing resistor with numeric designator
///
/// **Given** a resistor statement with designator "R1 1 2 100"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `ELE_RESISTOR` directive
///
/// **Characterization**
/// - Numeric designator R1 must parse as a resistor.
///
/// Tags: [contract,frontend]
#[test]
fn process_resistor_with_designator() {
    assert_eq!(parse_kinds("R1 1 2 100"), vec![Rule::ELE_RESISTOR]);
}

/// Test parsing minimal diode SPICE statement
///
/// **Given** a minimal diode statement "d 2 3"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `ELE_DIODE` directive
///
/// **Characterization**
/// - Minimal diode statement must classify as ELE_DIODE.
///
/// Tags: [contract,frontend]
#[test]
fn process_minimal_diode() {
    assert_eq!(parse_kinds("d 2 3"), vec![Rule::ELE_DIODE]);
}

/// Test parsing .op operating point command
///
/// **Given** an operating point command ".op"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `CMD_OP` directive
///
/// **Characterization**
/// - .op must classify as CMD_OP.
///
/// Tags: [contract,frontend]
#[test]
fn process_op_command() {
    assert_eq!(parse_kinds(".op"), vec![Rule::CMD_OP]);
}

/// Test parsing .op command with mixed case
///
/// **Given** an operating point command with mixed case ".oP"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `CMD_OP` directive (case insensitive)
///
/// **Characterization**
/// - Mixed case .oP must still be CMD_OP.
///
/// Tags: [contract,frontend]
#[test]
fn process_op_command_case() {
    assert_eq!(parse_kinds(".oP"), vec![Rule::CMD_OP]);
}

/// Test parsing .dc sweep command
///
/// **Given** a DC sweep command ".dc V1 0 10 1"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `CMD_DC` directive
///
/// **Characterization**
/// - .dc with a sweep triple must classify as CMD_DC.
///
/// Tags: [contract,frontend]
#[test]
fn process_dc_command() {
    assert_eq!(parse_kinds(".dc V1 0 10 1"), vec![Rule::CMD_DC]);
}

/// Test parsing .ac analysis command
///
/// **Given** an AC analysis command ".ac 1 10 100"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `CMD_AC` directive
///
/// **Characterization**
/// - .ac must classify as CMD_AC.
///
/// Tags: [contract,frontend]
#[test]
fn process_ac_command() {
    assert_eq!(parse_kinds(".ac 1 10 100"), vec![Rule::CMD_AC]);
}

/// Test parsing .tran transient analysis command
///
/// **Given** a transient analysis command ".tran 0.1 1"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `CMD_TRAN` directive
///
/// **Characterization**
/// - .tran must classify as CMD_TRAN.
///
/// Tags: [contract,frontend]
#[test]
fn process_tran_command() {
    assert_eq!(parse_kinds(".tran 0.1 1"), vec![Rule::CMD_TRAN]);
}

/// Test parsing .tran command with scientific notation suffix
///
/// **Given** a transient command with scientific notation ".tran 1e-3 1"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `CMD_TRAN` directive
///
/// **Characterization**
/// - Scientific notation 1e-3 must be accepted in a .tran command.
///
/// Tags: [contract,frontend,numerical]
#[test]
fn process_with_suffix1() {
    assert_eq!(parse_kinds(".tran 1e-3 1"), vec![Rule::CMD_TRAN]);
}

/// Test parsing resistor with scientific notation value
///
/// **Given** a resistor statement with scientific notation "R1 0 1 10e3"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `ELE_RESISTOR` directive
///
/// **Characterization**
/// - Scientific notation 10e3 must be accepted as a resistor value.
///
/// Tags: [contract,frontend,numerical]
#[test]
fn process_with_suffix2() {
    assert_eq!(parse_kinds("R1 0 1 10e3"), vec![Rule::ELE_RESISTOR]);
}

/// Test parsing resistor with named nodes
///
/// **Given** a resistor statement with named nodes "R1 INPUT OUTPUT 10e3"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `ELE_RESISTOR` directive (alphanumeric nodes)
///
/// **Characterization**
/// - Alphanumeric node names INPUT/OUTPUT must be accepted.
///
/// Tags: [contract,frontend]
#[test]
fn process_node() {
    assert_eq!(
        parse_kinds("R1 INPUT OUTPUT 10e3"),
        vec![Rule::ELE_RESISTOR]
    );
}

/// Test parsing multiple SPICE statements on separate lines
///
/// **Given** two SPICE statements on separate lines
/// **When** the SPICE pest parser processes the input
/// **Then** it yields `ELE_VSOURCE` followed by `ELE_RESISTOR`
///
/// **Characterization**
/// - Two statements on separate lines must yield two directives in order.
///
/// Tags: [contract,frontend]
#[test]
fn process_lines() {
    assert_eq!(
        parse_kinds("V1 0 N0 10\nR1 N0 N1 10"),
        vec![Rule::ELE_VSOURCE, Rule::ELE_RESISTOR]
    );
}

/// Test parsing SPICE with empty lines and trailing whitespace
///
/// **Given** SPICE statements with empty lines and trailing spaces
/// **When** the SPICE pest parser processes the input
/// **Then** it still yields `ELE_VSOURCE` followed by `ELE_RESISTOR`
///
/// **Characterization**
/// - Blank lines and trailing whitespace must not produce directives.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn process_empty_lines() {
    assert_eq!(
        parse_kinds("V1 0 N0 10\n\nR1 N0 N1 10\n "),
        vec![Rule::ELE_VSOURCE, Rule::ELE_RESISTOR]
    );
}

/// Test parsing SPICE comment line
///
/// **Given** a comment line starting with asterisk "*Testcomment"
/// **When** the SPICE pest parser processes the input
/// **Then** the comment is consumed silently and yields no directive
///
/// **Characterization**
/// - A `*` comment must be silent, yielding no directive.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn process_comment() {
    assert_eq!(parse_kinds("*Testcomment"), Vec::<Rule>::new());
}

/// Test parsing multiple diodes (regression test)
///
/// **Given** two diode statements on separate lines
/// **When** the SPICE pest parser processes the input
/// **Then** it yields two `ELE_DIODE` directives
///
/// **Characterization**
/// - Regression: two diodes on separate lines must both parse, not just the first.
///
/// Tags: [regression,frontend]
#[test]
fn process_diode_regression1() {
    assert_eq!(
        parse_kinds("D1 0 1\nD2 1 2"),
        vec![Rule::ELE_DIODE, Rule::ELE_DIODE]
    );
}

/// Test parsing .include directive
///
/// **Given** an include directive ".include included.cir"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `CMD_INCLUDE` directive
///
/// **Characterization**
/// - .include must classify as CMD_INCLUDE.
///
/// Tags: [contract,frontend]
#[test]
fn process_include() {
    assert_eq!(
        parse_kinds(".include included.cir"),
        vec![Rule::CMD_INCLUDE]
    );
}

/// Test parsing voltage source with AC parameter
///
/// **Given** a voltage source with AC specification "V1 0 1 10 AC 1"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `ELE_VSOURCE` directive
///
/// **Characterization**
/// - A source with an AC spec must still classify as ELE_VSOURCE.
///
/// Tags: [contract,frontend]
#[test]
fn process_ac_vsource() {
    assert_eq!(parse_kinds("V1 0 1 10 AC 1"), vec![Rule::ELE_VSOURCE]);
}

/// Test parsing MOSFET with three terminals
///
/// **Given** a MOSFET statement "M0 1 2 3"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `ELE_MOSFET` directive
///
/// **Characterization**
/// - A three-terminal MOSFET must classify as ELE_MOSFET.
///
/// Tags: [contract,frontend]
#[test]
fn process_mos0() {
    assert_eq!(parse_kinds("M0 1 2 3"), vec![Rule::ELE_MOSFET]);
}

/// Test parsing .out option with single node
///
/// **Given** an output specification ".out 1"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `CMD_OUT` directive
///
/// **Characterization**
/// - .out with one node must classify as CMD_OUT.
///
/// Tags: [contract,frontend]
#[test]
fn process_out_option1() {
    assert_eq!(parse_kinds(".out 1"), vec![Rule::CMD_OUT]);
}

/// Test parsing .out option with multiple nodes
///
/// **Given** an output specification with multiple nodes ".out 1 2 3 4"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `CMD_OUT` directive
///
/// **Characterization**
/// - .out with several nodes must classify as one CMD_OUT.
///
/// Tags: [contract,frontend]
#[test]
fn process_out_option2() {
    assert_eq!(parse_kinds(".out 1 2 3 4"), vec![Rule::CMD_OUT]);
}

/// Test parsing .out option with trailing newline
///
/// **Given** an output specification with trailing newline ".out 1 2 3 4\n"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `CMD_OUT` directive
///
/// **Characterization**
/// - Trailing newline after .out must not change the classification.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn process_out_option3() {
    assert_eq!(parse_kinds(".out 1 2 3 4\n"), vec![Rule::CMD_OUT]);
}

/// Test parsing voltage source with sine waveform
///
/// **Given** a voltage source with sine specification "V1 0 1 sine 0 10 10 0"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `ELE_VSOURCE_SIN` directive
///
/// **Characterization**
/// - The full `sine` waveform form must classify as ELE_VSOURCE_SIN.
///
/// Tags: [contract,frontend]
#[test]
fn process_sine() {
    assert_eq!(
        parse_kinds("V1 0 1 sine 0 10 10 0"),
        vec![Rule::ELE_VSOURCE_SIN]
    );
}

/// Test parsing voltage source with sin waveform (abbreviated)
///
/// **Given** a voltage source with abbreviated sin "V1 0 1 sin 0 10 10 0"
/// **When** the SPICE pest parser processes the input
/// **Then** it yields exactly one `ELE_VSOURCE_SIN` directive
///
/// **Characterization**
/// - The abbreviated `sin` form must classify as ELE_VSOURCE_SIN.
///
/// Tags: [contract,frontend]
#[test]
fn process_sine2() {
    assert_eq!(
        parse_kinds("V1 0 1 sin 0 10 10 0"),
        vec![Rule::ELE_VSOURCE_SIN]
    );
}
