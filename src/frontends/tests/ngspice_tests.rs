use crate::frontends::Element;
use crate::frontends::NgspiceFrontend;
use crate::frontends::Simulation;
use crate::sim::commands::{ACMode, AcSweep, SimulationCommand};
use crate::sim::options::{IntegrationMethodEnum, SimulationOption};

/// Parse an ngspice deck and return the resulting simulation.
fn parse(code: &str) -> Simulation {
    NgspiceFrontend::parse_ngspice_code(code).expect("ngspice deck should parse")
}

/// Test that the first line is treated as the title
///
/// **Given** an ngspice deck whose first line is an element
/// **When** the ngspice frontend parses it
/// **Then** the first line is dropped (ngspice title semantics) and only the
/// remaining elements are simulated
///
/// **Characterization**
/// - Catches a parser that keeps the title line as an element; count oracle.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn test_ngspice_first_line_is_title() {
    // Given: a deck without an explicit title line
    let code = "V1 1 0 1\nR1 1 0 1k\n.op\n";

    // When: the deck is parsed
    let simulation = parse(code);

    // Then: only the resistor remains (the source line was the title)
    assert_eq!(
        simulation.elements.len(),
        1,
        "title line must not be an element"
    );
}

/// Test inline comments
///
/// **Given** an ngspice deck with `;` and `$` inline comments
/// **When** the ngspice frontend parses it
/// **Then** the comments are stripped and the statements are kept
///
/// **Mutation coverage**
/// - `src/frontends/ngspice.rs` - `strip_inline_comment`
///   (kills mutants that keep or drop the wrong part of the line)
///
/// **Characterization**
/// - Catches `;`/`$` comments not stripped; count oracle only.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn test_ngspice_inline_comments() {
    // Given: elements with inline comments
    let code = "* title\nV1 1 0 1 ; semicolon comment\nR1 1 0 1k $ dollar comment\n.op\n";

    // When: the deck is parsed
    let simulation = parse(code);

    // Then: both elements are present
    assert_eq!(simulation.elements.len(), 2);
}

/// Test continuation lines
///
/// **Given** an ngspice deck where element lines are split with `+`
/// **When** the ngspice frontend parses it
/// **Then** the continued lines form complete elements
///
/// **Mutation coverage**
/// - `src/frontends/ngspice.rs` - `continue_statement`
///   (kills mutants that drop the continuation or its text)
///
/// **Characterization**
/// - Catches a dropped `+` continuation; count oracle, not the merged text.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn test_ngspice_continuation_lines() {
    // Given: split element definitions
    let code = "* title\nV1 1 0\n+ 1\nR1 1 0\n+ 1k\n.op\n";

    // When: the deck is parsed
    let simulation = parse(code);

    // Then: both elements are complete
    assert_eq!(simulation.elements.len(), 2);
}

/// Test parameter substitution
///
/// **Given** a `.param` definition used as `{value}` in an element
/// **When** the ngspice frontend parses it
/// **Then** the parameter is substituted and the element gets the value
///
/// **Mutation coverage**
/// - `src/frontends/ngspice.rs` - `substitute_params`, `split_assignments`
///   (kills mutants that skip substitution)
///
/// **Characterization**
/// - Catches skipped `{param}` substitution; asserts the resolved 2k value.
///
/// Tags: [contract,frontend,numerical]
#[test]
fn test_ngspice_param_substitution() {
    // Given: a parameterized resistor
    let code = "* title\n.param rv=2k\nR1 1 0 {rv}\n.op\n";

    // When: the deck is parsed
    let simulation = parse(code);

    // Then: the resistor carries the substituted value
    match &simulation.elements[0] {
        Element::Resistor(resistor) => assert_eq!(resistor.value(), 2000.0),
        other => panic!("Expected resistor, got {other:?}"),
    }
}

/// Test that unresolved expressions are rejected
///
/// **Given** an element using an undefined `{name}`
/// **When** the ngspice frontend parses it
/// **Then** a parse error is returned instead of a silently wrong circuit
///
/// **Characterization**
/// - Catches an undefined `{name}` silently becoming a wrong circuit;
///   asserts is_err only.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn test_ngspice_unresolved_expression_is_error() {
    let code = "* title\nR1 1 0 {unknown}\n.op\n";
    assert!(NgspiceFrontend::parse_ngspice_code(code).is_err());
}

/// Test control block commands
///
/// **Given** an ngspice `.control` block with `op` and `tran` commands
/// **When** the ngspice frontend parses it
/// **Then** the analyses become simulation commands
///
/// **Mutation coverage**
/// - `src/frontends/ngspice.rs` - `process_control_line`
///   (kills mutants that drop control analyses)
///
/// **Characterization**
/// - Catches dropped control analyses; exact command variants.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn test_ngspice_control_block() {
    // Given: a control block with two analyses
    let code = "* title\nV1 1 0 1\nR1 1 0 1k\n.control\nop\ntran 1u 1m\n.endc\n";

    // When: the deck is parsed
    let simulation = parse(code);

    // Then: both analyses are commands
    assert!(simulation.commands.contains(&SimulationCommand::Op));
    assert!(
        simulation
            .commands
            .contains(&SimulationCommand::Tran(1e-6, 1e-3))
    );
}

/// Test control block ac/dc commands
///
/// **Given** a `.control` block with `ac` and `dc` commands
/// **When** the ngspice frontend parses it
/// **Then** the commands carry the parsed sweep parameters
///
/// **Characterization**
/// - Catches wrong AC sweep or DC parameters from control commands; exact
///   values.
///
/// Tags: [contract,frontend,numerical]
#[test]
fn test_ngspice_control_ac_dc() {
    // Given: ac and dc control commands
    let code = "* title\nV1 1 0 1\nR1 1 0 1k\n.control\nac dec 10 1 1meg\ndc V1 0 1 0.1\n.endc\n";

    // When: the deck is parsed
    let simulation = parse(code);

    // Then: the sweeps are parsed; dec counts points per decade (6 decades)
    assert!(
        simulation
            .commands
            .contains(&SimulationCommand::Ac(AcSweep::new(
                1.0,
                1e6,
                60,
                ACMode::Dec
            )))
    );
    match &simulation.commands[1] {
        SimulationCommand::Dc(source, start, stop, step, second) => {
            assert_eq!(source.as_ref(), "V1");
            assert_eq!((*start, *stop, *step), (0.0, 1.0, 0.1));
            assert!(second.is_none());
        }
        other => panic!("Expected dc command, got {other:?}"),
    }
}

/// Test the AC sweep follows ngspice's points-per-decade semantics
///
/// **Given** ngspice decks with a `dec` sweep over two decades and an `oct`
/// sweep over three octaves
/// **When** the ngspice frontend parses them
/// **Then** the step count covers the whole span (20 and 12 intervals) -
/// native Splice decks keep counting intervals per sweep instead
///
/// **Characterization**
/// - Catches wrong points-per-decade/octave semantics; exact step counts
///   over the span.
///
/// Tags: [contract,frontend,numerical]
#[test]
fn test_ngspice_ac_points_per_decade() {
    // Given: dec over two decades and oct over three octaves
    let dec = parse("* title\nV1 1 0 1\nR1 1 0 1k\n.ac dec 10 100 10k\n");
    let oct = parse("* title\nV1 1 0 1\nR1 1 0 1k\n.ac oct 4 1 8\n");

    // When/Then: the step counts cover the whole span
    assert!(dec.commands.contains(&SimulationCommand::Ac(AcSweep::new(
        100.0,
        10e3,
        20,
        ACMode::Dec
    ))));
    assert!(oct.commands.contains(&SimulationCommand::Ac(AcSweep::new(
        1.0,
        8.0,
        12,
        ACMode::Oct
    ))));
}

/// Test that control analyses are not duplicated
///
/// **Given** a netlist with `.op` and a control block with `op`
/// **When** the ngspice frontend parses it
/// **Then** the operating point is only requested once
///
/// **Characterization**
/// - Catches duplicated analyses when `.op` appears twice; count oracle.
///
/// Tags: [invariant,frontend,boundary]
#[test]
fn test_ngspice_control_deduplicates() {
    let code = "* title\nV1 1 0 1\nR1 1 0 1k\n.op\n.control\nop\n.endc\n";
    let simulation = parse(code);
    assert_eq!(
        simulation
            .commands
            .iter()
            .filter(|command| matches!(command, SimulationCommand::Op))
            .count(),
        1
    );
}

/// Test `.options` mapping
///
/// **Given** a `.options` line with supported and unsupported keys
/// **When** the ngspice frontend parses it
/// **Then** supported keys become simulation options and unsupported ones are
/// dropped instead of failing the deck
///
/// **Mutation coverage**
/// - `src/frontends/ngspice.rs` - `apply_option`
///   (kills mutants that drop or mis-map single options)
///
/// **Characterization**
/// - Catches dropped or mis-mapped options; asserts each mapped value and
///   that unsupported keys are dropped (total length 3).
///
/// Tags: [contract,frontend,boundary]
#[test]
fn test_ngspice_options() {
    // Given: supported and unsupported options
    let code = "* title\nV1 1 0 1\nR1 1 0 1k\n.options reltol=1e-4 gmin=1e-10 temp=27\n.op\n";

    // When: the deck is parsed
    let simulation = parse(code);

    // Then: only the supported options are applied
    assert!(simulation.options.contains(&SimulationOption::RelTol(1e-4)));
    assert!(simulation.options.contains(&SimulationOption::GMin(1e-10)));
    assert!(simulation.options.contains(&SimulationOption::Temp(27.0)));
    assert_eq!(simulation.options.len(), 3);
}

/// Test `.options autotune`
///
/// **Given** a `.options` line with a bare `autotune` and one with `autotune=0`
/// **When** the ngspice frontend parses it
/// **Then** the autotune option is enabled respectively disabled
///
/// **Mutation coverage**
/// - `src/frontends/ngspice.rs` - `apply_option`
///   (kills mutants in the bare-flag branch and the flag interpretation)
///
/// **Characterization**
/// - Catches the bare-flag branch or flag interpretation being wrong;
///   asserts enabled and disabled forms.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn test_ngspice_options_autotune() {
    // Given: a bare autotune flag
    let code = "* title\nV1 1 0 1\nR1 1 0 1k\n.options autotune\n.op\n";

    // When: the deck is parsed
    let simulation = parse(code);

    // Then: autotune is enabled
    assert!(
        simulation
            .options
            .contains(&SimulationOption::AutoTune(true))
    );

    // Given: an explicit zero value
    let code = "* title\nV1 1 0 1\nR1 1 0 1k\n.options autotune=0\n.op\n";

    // When: the deck is parsed
    let simulation = parse(code);

    // Then: autotune is disabled
    assert!(
        simulation
            .options
            .contains(&SimulationOption::AutoTune(false))
    );
}

/// Test `.options method=`
///
/// **Given** a `.options method=gear` line
/// **When** the ngspice frontend parses it
/// **Then** the integration method option is set
///
/// **Characterization**
/// - Catches `method=gear` not mapping to BDF2; exact option variant.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn test_ngspice_options_method() {
    let code = "* title\nV1 1 0 1\nR1 1 0 1k\n.options method=gear\n.op\n";
    let simulation = parse(code);
    assert!(
        simulation
            .options
            .contains(&SimulationOption::IntegrationMethod(
                IntegrationMethodEnum::GearBdf { order: 2 }
            ))
    );
}

/// Test `.end` terminates the deck
///
/// **Given** an ngspice deck with elements after `.end`
/// **When** the ngspice frontend parses it
/// **Then** the trailing elements are ignored
///
/// **Mutation coverage**
/// - `src/frontends/ngspice.rs` - `process_statement`
///   (kills mutants that ignore the `.end` marker)
///
/// **Characterization**
/// - Catches `.end` being ignored; count oracle on elements.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn test_ngspice_end_terminates() {
    // Given: an element hidden after .end
    let code = "* title\nV1 1 0 1\nR1 1 0 1k\n.op\n.end\nR2 1 0 1k\n";

    // When: the deck is parsed
    let simulation = parse(code);

    // Then: only the elements before .end are present
    assert_eq!(simulation.elements.len(), 2);
}

/// Test unknown directives are skipped
///
/// **Given** an ngspice deck with unsupported dot directives (`.save`, `.meas`)
/// **When** the ngspice frontend parses it
/// **Then** the circuit still parses and simulates
///
/// **Characterization**
/// - Catches unsupported directives failing the deck; asserts elements
///   and the op command survive.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn test_ngspice_unsupported_directives_skipped() {
    let code = "* title\nV1 1 0 1\nR1 1 0 1k\n.save v(1)\n.meas tran t1 max v(1)\n.op\n";
    let simulation = parse(code);
    assert_eq!(simulation.elements.len(), 2);
    assert!(simulation.commands.contains(&SimulationCommand::Op));
}

/// Test that a MOSFET without a model name is rejected
///
/// **Given** an ngspice deck with `M1 1 3 0` (no model name)
/// **When** the ngspice frontend parses it
/// **Then** it returns a parse error naming the MOSFET and the missing model
/// (the plain SPICE frontend stays lenient by decision)
///
/// **Characterization**
/// - Catches a lenient ngspice MOSFET parse; asserts the error text names
///   the device and the model.
///
/// Tags: [regression,frontend,boundary]
#[test]
fn test_ngspice_mosfet_requires_model() {
    // Given: a MOSFET line without a model name
    let code = "* title\nM1 1 3 0\n.op\n";

    // When: the deck is parsed
    let error = match NgspiceFrontend::parse_ngspice_code(code) {
        Ok(_) => panic!("MOSFET without model must be rejected"),
        Err(error) => error,
    };

    // Then: the error names the device and the model
    let message = error.to_string();
    assert!(message.contains("M1"), "names the device: {message}");
    assert!(message.contains("model"), "mentions the model: {message}");
}
