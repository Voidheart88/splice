//! Unit tests for the KiCad frontend internals.
use super::*;
use crate::models::mosfet::ChannelType;
use crate::sim::commands::{ACMode, SimulationCommand};
use pest::iterators::Pair;

use super::parser::{KicadParser, Rule};

/// Parse one snippet starting at `rule` and return the single pair.
fn parse_rule<'a>(rule: Rule, input: &'a str) -> Pair<'a, Rule> {
    KicadParser::parse(rule, input)
        .expect("valid snippet")
        .next()
        .expect("pair")
}

/// Parse a KiCad fixture file through the frontend's schematic parser.
fn parse_fixture(path: &str) -> KicadSchematic {
    KicadFrontend::try_new_from_path(path.to_string())
        .expect("frontend")
        .parse_schematic()
        .expect("parse fixture")
}

/// A component with the given reference and value and no pins.
fn component(reference: &str, value: &str) -> KicadComponent {
    KicadComponent {
        reference: reference.to_string(),
        value: value.to_string(),
        pins: HashMap::new(),
    }
}

/// A no-connect marker for one component pin.
fn no_connect(component_ref: &str, pin: &str) -> KicadNoConnect {
    KicadNoConnect {
        component_ref: component_ref.to_string(),
        pin: pin.to_string(),
    }
}

/// [KicadFrontend] `is_no_connect` matches component and pin exactly
///
/// **Given** a no-connect set containing ("R1", "1")
/// **When** `is_no_connect` is queried
/// **Then** it is true only for that exact component/pin pair
///
/// **Mutation coverage**
/// - `src/frontends/kicad/elements.rs` - `KicadFrontend::is_no_connect`
///   (kills the `bool` -> `false` FnValue replacement)
///
/// **Characterization**
/// - Exact pair match: true for (R1,1), false for a wrong pin or component.
///
/// Tags: [contract,frontend]
#[test]
fn is_no_connect_matches_exact_component_and_pin() {
    let no_connects = HashSet::from([no_connect("R1", "1")]);
    assert!(KicadFrontend::is_no_connect("R1", "1", &no_connects));
    assert!(!KicadFrontend::is_no_connect("R1", "2", &no_connects));
    assert!(!KicadFrontend::is_no_connect("R2", "1", &no_connects));
}

/// [KicadFrontend] a resistor is skipped only when both pins are no-connect
///
/// **Given** a resistor R1 with only pin 1 no-connect, then with both pins
/// no-connect
/// **When** `process_resistor` is called
/// **Then** it stamps the element for one no-connect pin and skips it for two
///
/// **Mutation coverage**
/// - `src/frontends/kicad/elements.rs` - `KicadFrontend::process_resistor`
///   (kills `&&` -> `||`: with `||` a single no-connect pin would skip)
///
/// **Characterization**
/// - One no-connect pin must not skip; both must. Catches && becoming ||.
///
/// Tags: [contract,frontend]
#[test]
fn process_resistor_needs_both_pins_no_connect() {
    let comp = component("R1", "1k");
    let net_map = HashMap::new();
    let mut elements = Elements::default();
    let mut variables = Vec::new();
    let mut var_map = HashMap::new();
    let mut node_idx = 0;

    let single = HashSet::from([no_connect("R1", "1")]);
    KicadFrontend::process_resistor(
        &comp,
        &net_map,
        &single,
        &mut elements,
        &mut variables,
        &mut var_map,
        &mut node_idx,
    )
    .expect("process");
    assert_eq!(
        elements.len(),
        1,
        "one no-connect pin must not skip the element"
    );

    let both = HashSet::from([no_connect("R1", "1"), no_connect("R1", "2")]);
    KicadFrontend::process_resistor(
        &comp,
        &net_map,
        &both,
        &mut elements,
        &mut variables,
        &mut var_map,
        &mut node_idx,
    )
    .expect("process");
    assert_eq!(
        elements.len(),
        1,
        "both pins no-connect must skip the element"
    );
}

/// [KicadFrontend] a capacitor is skipped only when both pins are no-connect
///
/// **Given** a capacitor C1 with only pin 1 no-connect, then with both pins
/// no-connect
/// **When** `process_capacitor` is called
/// **Then** it stamps the element for one no-connect pin and skips it for two
///
/// **Mutation coverage**
/// - `src/frontends/kicad/elements.rs` - `KicadFrontend::process_capacitor`
///   (kills `&&` -> `||`)
///
/// **Characterization**
/// - Same both-pins rule for capacitors.
///
/// Tags: [contract,frontend]
#[test]
fn process_capacitor_needs_both_pins_no_connect() {
    let comp = component("C1", "1u");
    let net_map = HashMap::new();
    let mut elements = Elements::default();
    let mut variables = Vec::new();
    let mut var_map = HashMap::new();
    let mut node_idx = 0;

    let single = HashSet::from([no_connect("C1", "1")]);
    KicadFrontend::process_capacitor(
        &comp,
        &net_map,
        &single,
        &mut elements,
        &mut variables,
        &mut var_map,
        &mut node_idx,
    )
    .expect("process");
    assert_eq!(
        elements.len(),
        1,
        "one no-connect pin must not skip the element"
    );

    let both = HashSet::from([no_connect("C1", "1"), no_connect("C1", "2")]);
    KicadFrontend::process_capacitor(
        &comp,
        &net_map,
        &both,
        &mut elements,
        &mut variables,
        &mut var_map,
        &mut node_idx,
    )
    .expect("process");
    assert_eq!(
        elements.len(),
        1,
        "both pins no-connect must skip the element"
    );
}

/// [KicadFrontend] an inductor is skipped only when both pins are no-connect
///
/// **Given** an inductor L1 with only pin 1 no-connect, then with both pins
/// no-connect
/// **When** `process_inductor` is called
/// **Then** it stamps the element for one no-connect pin and skips it for two
///
/// **Mutation coverage**
/// - `src/frontends/kicad/elements.rs` - `KicadFrontend::process_inductor`
///   (kills `&&` -> `||`)
///
/// **Characterization**
/// - Same both-pins rule for inductors.
///
/// Tags: [contract,frontend]
#[test]
fn process_inductor_needs_both_pins_no_connect() {
    let comp = component("L1", "1m");
    let net_map = HashMap::new();
    let mut elements = Elements::default();
    let mut variables = Vec::new();
    let mut var_map = HashMap::new();
    let mut node_idx = 0;

    let single = HashSet::from([no_connect("L1", "1")]);
    KicadFrontend::process_inductor(
        &comp,
        &net_map,
        &single,
        &mut elements,
        &mut variables,
        &mut var_map,
        &mut node_idx,
    )
    .expect("process");
    assert_eq!(
        elements.len(),
        1,
        "one no-connect pin must not skip the element"
    );

    let both = HashSet::from([no_connect("L1", "1"), no_connect("L1", "2")]);
    KicadFrontend::process_inductor(
        &comp,
        &net_map,
        &both,
        &mut elements,
        &mut variables,
        &mut var_map,
        &mut node_idx,
    )
    .expect("process");
    assert_eq!(
        elements.len(),
        1,
        "both pins no-connect must skip the element"
    );
}

/// [KicadFrontend] `parse_param` accepts `key=value` with spaces and case folding
///
/// **Given** the strings "BETA = 100" and " is=1e-14 "
/// **When** `parse_param` is called
/// **Then** it returns the lowercased key and the parsed value
///
/// **Mutation coverage**
/// - `src/frontends/kicad/models.rs` - `KicadFrontend::parse_param`
///   (kills `!=` -> `==` on the part count; a valid pair must yield `Some`)
///
/// **Characterization**
/// - Key is lowercased and value parsed, including surrounding spaces.
///
/// Tags: [contract,frontend]
#[test]
fn parse_param_accepts_key_value() {
    assert_eq!(
        KicadFrontend::parse_param("BETA = 100"),
        Some(("beta".to_string(), 100.0))
    );
    assert_eq!(
        KicadFrontend::parse_param(" is=1e-14 "),
        Some(("is".to_string(), 1e-14))
    );
}

/// [KicadFrontend] `parse_param` rejects malformed parts
///
/// **Given** a part without '=' ("beta"), with two '=' ("a=b=c") and with a
/// non-numeric value ("beta=abc")
/// **When** `parse_param` is called
/// **Then** every one returns None
///
/// **Mutation coverage**
/// - `src/frontends/kicad/models.rs` - `KicadFrontend::parse_param`
///   (kills the `None` FnValue replacements and `!=` -> `==`)
///
/// **Characterization**
/// - Missing '=', two '=' and non-numeric value must all return None.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn parse_param_rejects_malformed() {
    assert_eq!(KicadFrontend::parse_param("beta"), None);
    assert_eq!(KicadFrontend::parse_param("a=b=c"), None);
    assert_eq!(KicadFrontend::parse_param("beta=abc"), None);
}

/// [KicadFrontend] `parse_model_params` distinguishes model names from lists
///
/// **Given** a bare model name "Q2N2222" and a parameter list
/// "is=1e-14,n=1,bogus"
/// **When** `parse_model_params` is called
/// **Then** the bare name yields None and the list yields only the valid pairs
///
/// **Mutation coverage**
/// - `src/frontends/kicad/models.rs` - `KicadFrontend::parse_model_params`
///   (kills `delete !` and the `None`/`Some(vec![])` FnValue replacements)
///
/// **Characterization**
/// - Bare model name yields None; a list keeps only valid pairs.
///
/// Tags: [contract,frontend]
#[test]
fn parse_model_params_distinguishes_names_from_lists() {
    assert_eq!(KicadFrontend::parse_model_params("Q2N2222"), None);
    assert_eq!(
        KicadFrontend::parse_model_params("is=1e-14,n=1,bogus"),
        Some(vec![("is".to_string(), 1e-14), ("n".to_string(), 1.0)])
    );
}

/// [KicadFrontend] `param_or` returns the value or the default
///
/// **Given** params [("bf", 50)] and an empty list
/// **When** `param_or` looks up ["beta", "bf"] and ["x"]
/// **Then** it returns 50.0 for the alias lookup and the default otherwise
///
/// **Characterization**
/// - Alias lookup hits bf; empty list falls back to the default.
///
/// Tags: [contract,frontend]
#[test]
fn param_or_returns_value_or_default() {
    let params = [("bf".to_string(), 50.0)];
    assert_eq!(KicadFrontend::param_or(&params, &["beta", "bf"], 7.0), 50.0);
    assert_eq!(KicadFrontend::param_or(&[], &["x"], 7.0), 7.0);
}

/// [KicadFrontend] `param_or_opt` returns the value or None
///
/// **Given** params [("lambda", 0.02)] and an empty list
/// **When** `param_or_opt` looks up ["lambda"]
/// **Then** it returns Some(0.02) for the hit and None otherwise
///
/// **Mutation coverage**
/// - `src/frontends/kicad/models.rs` - `KicadFrontend::param_or_opt`
///   (kills the `None`/`Some(Default)` FnValue replacements)
///
/// **Characterization**
/// - Hit returns Some; empty list returns None.
///
/// Tags: [contract,frontend]
#[test]
fn param_or_opt_returns_value_or_none() {
    let params = [("lambda".to_string(), 0.02)];
    assert_eq!(
        KicadFrontend::param_or_opt(&params, &["lambda"]),
        Some(0.02)
    );
    assert_eq!(KicadFrontend::param_or_opt(&[], &["lambda"]), None);
}

/// [KicadFrontend] `parse_bjt_model` reads parameters and defaults
///
/// **Given** "is=2e-14,beta=50,type=1" and a bare model name
/// **When** `parse_bjt_model` is called
/// **Then** the parameters override the defaults and a bare name keeps them
///
/// **Mutation coverage**
/// - `src/frontends/kicad/models.rs` - `KicadFrontend::parse_bjt_model`
///   (kills `==` -> `!=` on the PNP type and the `Default::default()`
///   FnValue replacement; exact field assertions)
///
/// **Characterization**
/// - Exact field assertions for overrides and defaults; a bare name keeps defaults.
///
/// Tags: [contract,frontend]
#[test]
fn parse_bjt_model_reads_params_and_defaults() {
    let parsed = KicadFrontend::parse_bjt_model("is=2e-14,beta=50,type=1");
    assert_eq!(parsed.is, 2e-14);
    assert_eq!(parsed.beta, 50.0);
    assert_eq!(parsed.n, 1.0);
    assert!(matches!(parsed.transistor_type, TransistorType::Pnp));
    assert_eq!(parsed.ikf, None);

    let defaulted = KicadFrontend::parse_bjt_model("Q2N2222");
    assert_eq!(defaulted.beta, 100.0);
    assert!(matches!(defaulted.transistor_type, TransistorType::Npn));

    // A parameter list missing `is` falls back to the same default as a bare
    // model name (aligned 2026-12-26; both are `Bjt0Options::default()`).
    let no_is = KicadFrontend::parse_bjt_model("beta=100");
    assert_eq!(
        no_is.is, defaulted.is,
        "missing `is` must fall back to the model default"
    );
}

/// [KicadFrontend] `parse_mosfet_model` reads parameters and defaults
///
/// **Given** "kp=1e-4,vt0=1.2,channel=1" and a bare model name
/// **When** `parse_mosfet_model` is called
/// **Then** the parameters override the defaults and a bare name keeps them
///
/// **Mutation coverage**
/// - `src/frontends/kicad/models.rs` - `KicadFrontend::parse_mosfet_model`
///   (kills `==` -> `!=` on the channel type and the `Default::default()`
///   FnValue replacement; exact field assertions)
///
/// **Characterization**
/// - Exact field assertions for MOSFET overrides and defaults.
///
/// Tags: [contract,frontend]
#[test]
fn parse_mosfet_model_reads_params_and_defaults() {
    let parsed = KicadFrontend::parse_mosfet_model("kp=1e-4,vt0=1.2,channel=1");
    assert_eq!(parsed.kp, 1e-4);
    assert_eq!(parsed.vt0, 1.2);
    assert!(matches!(parsed.channel, ChannelType::PChannel));
    assert_eq!(parsed.lambda, None);

    let defaulted = KicadFrontend::parse_mosfet_model("IRF540");
    assert_eq!(defaulted.kp, 118e-6);
    assert_eq!(defaulted.vt0, 0.43);
    assert!(matches!(defaulted.channel, ChannelType::NChannel));
}

/// [KicadFrontend] SPICE directive commands dispatch to their parsers
///
/// **Given** the directives ".op", ".tran 1e-6 1e-3", ".dc V1 0 5 0.1",
/// ".ac dec 10 1 1e6", ".foo" and ""
/// **When** `parse_spice_command` is called
/// **Then** known directives produce their command and unknown ones error
///
/// **Mutation coverage**
/// - `src/frontends/kicad/parser.rs` - `KicadFrontend::parse_spice_command`
///   (kills the ".tran"/".dc"/".ac" match-arm deletions)
///
/// **Characterization**
/// - Each known directive dispatches to its command; unknown and empty error.
///
/// Tags: [contract,frontend]
#[test]
fn parse_spice_command_dispatches() {
    assert!(matches!(
        KicadFrontend::parse_spice_command(".op"),
        Ok(SimulationCommand::Op)
    ));
    assert!(matches!(
        KicadFrontend::parse_spice_command(".tran 1e-6 1e-3"),
        Ok(SimulationCommand::Tran(_, _, _))
    ));
    assert!(matches!(
        KicadFrontend::parse_spice_command(".dc V1 0 5 0.1"),
        Ok(SimulationCommand::Dc(_, _, _, _, None))
    ));
    assert!(matches!(
        KicadFrontend::parse_spice_command(".ac dec 10 1 1e6"),
        Ok(SimulationCommand::Ac(_))
    ));
    assert!(KicadFrontend::parse_spice_command(".foo").is_err());
    assert!(KicadFrontend::parse_spice_command("").is_err());
}

/// [KicadFrontend] `.tran` parsing enforces its parameter boundary
///
/// **Given** ".tran 1e-6 1e-3" (3 parts) and ".tran 1e-6" (2 parts)
/// **When** `parse_tran_command` is called
/// **Then** 3 parts parse to the exact step/stop and 2 parts are an error
///
/// **Mutation coverage**
/// - `src/frontends/kicad/parser.rs` - `KicadFrontend::parse_tran_command`
///   (kills `<` -> `==`/`<=`/`>` on the length check)
///
/// **Characterization**
/// - 3 parts parse to exact step/stop; 2 parts error - pins the length boundary.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn parse_tran_command_boundary() {
    match KicadFrontend::parse_tran_command(&[".tran", "1e-6", "1e-3"]) {
        Ok(SimulationCommand::Tran(tstep, tstop, false)) => {
            assert_eq!(tstep, 1e-6);
            assert_eq!(tstop, 1e-3);
        }
        _ => panic!("expected .tran to parse"),
    }
    assert!(KicadFrontend::parse_tran_command(&[".tran", "1e-6"]).is_err());
}

/// [KicadFrontend] `.dc` parsing enforces its parameter boundary
///
/// **Given** 5 parts and 4 parts
/// **When** `parse_dc_command` is called
/// **Then** 5 parts parse to the exact values and 4 parts are an error
///
/// **Mutation coverage**
/// - `src/frontends/kicad/parser.rs` - `KicadFrontend::parse_dc_command`
///   (kills `<` -> `==`/`<=`/`>` on the length check)
///
/// **Characterization**
/// - 5 parts parse to exact values; 4 parts error.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn parse_dc_command_boundary() {
    match KicadFrontend::parse_dc_command(&[".dc", "V1", "0", "5", "0.5"]) {
        Ok(SimulationCommand::Dc(source, start, stop, step, None)) => {
            assert_eq!(source.as_ref(), "V1");
            assert_eq!((start, stop, step), (0.0, 5.0, 0.5));
        }
        _ => panic!("expected .dc to parse"),
    }
    assert!(KicadFrontend::parse_dc_command(&[".dc", "V1", "0", "5"]).is_err());
}

/// [KicadFrontend] `.ac` parsing enforces its boundary and maps every mode
///
/// **Given** 5 parts with "dec", "oct" and an unknown mode, plus 4 parts
/// **When** `parse_ac_command` is called
/// **Then** the modes map to Dec/Oct/Lin and 4 parts are an error
///
/// **Mutation coverage**
/// - `src/frontends/kicad/parser.rs` - `KicadFrontend::parse_ac_command`
///   (kills `<` -> `==`/`<=`/`>` and the "oct" match-arm deletion)
///
/// **Characterization**
/// - dec/oct map to modes, unknown falls back to Lin; 4 parts error.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn parse_ac_command_boundary_and_modes() {
    let mode_of = |command: &str| match KicadFrontend::parse_spice_command(command) {
        Ok(SimulationCommand::Ac(sweep)) => sweep.mode,
        _ => panic!("expected .ac to parse: {command}"),
    };
    assert_eq!(mode_of(".ac dec 10 1 1e6"), ACMode::Dec);
    assert_eq!(mode_of(".ac oct 10 1 1e6"), ACMode::Oct);
    assert_eq!(mode_of(".ac weird 10 1 1e6"), ACMode::Lin);
    assert!(KicadFrontend::parse_ac_command(&[".ac", "dec", "10", "1"]).is_err());
}

/// [KicadFrontend] `key_value` reads the first two strings of a property
///
/// **Given** a property pair "Reference"/"R1" with an extra `at` child
/// **When** `key_value` is called
/// **Then** it returns exactly ("Reference", "R1")
///
/// **Mutation coverage**
/// - `src/frontends/kicad/parser.rs` - `KicadFrontend::key_value`
///   (kills `<` -> `>` on the child count: 3 children must still parse)
///
/// **Characterization**
/// - Property with an extra child still yields the first two strings.
///
/// Tags: [contract,frontend]
#[test]
fn key_value_reads_two_strings() {
    let property = parse_rule(Rule::property, "(property \"Reference\" \"R1\" (at 0 0))");
    assert_eq!(
        KicadFrontend::key_value(&property),
        Some(("Reference".to_string(), "R1".to_string()))
    );
}

/// [KicadFrontend] `extract_pin` returns the pin number and net name
///
/// **Given** a pin pair with a net child and one without
/// **When** `extract_pin` is called
/// **Then** the first yields ("1", "N-001") and the second None
///
/// **Mutation coverage**
/// - `src/frontends/kicad/parser.rs` - `KicadFrontend::extract_pin`
///   (kills the `Some(...)` FnValue replacements)
///
/// **Characterization**
/// - Pin with net yields (number, net); bare pin yields None.
///
/// Tags: [contract,frontend]
#[test]
fn extract_pin_returns_number_and_net() {
    let frontend = KicadFrontend::new();
    let pin = parse_rule(Rule::pin, "(pin \"1\" (uuid abc123) (net \"N-001\"))");
    assert_eq!(
        frontend.extract_pin(&pin),
        Some(("1".to_string(), "N-001".to_string()))
    );
    let bare = parse_rule(Rule::pin, "(pin \"2\")");
    assert_eq!(frontend.extract_pin(&bare), None);
}

/// [KicadFrontend] `extract_pins` maps every pin of a symbol
///
/// **Given** a symbol with pin 1 on net A and pin 2 on net B
/// **When** `extract_pins` is called on its children
/// **Then** it returns exactly {"1": "A", "2": "B"}
///
/// **Mutation coverage**
/// - `src/frontends/kicad/parser.rs` - `KicadFrontend::extract_pins`
///   (kills the `HashMap::new()`/constant FnValue replacements)
///
/// **Characterization**
/// - All pins of a symbol map to their nets.
///
/// Tags: [contract,frontend]
#[test]
fn extract_pins_maps_every_pin() {
    let frontend = KicadFrontend::new();
    let symbol = parse_rule(
        Rule::symbol,
        "(symbol (lib_id \"Device:R\") (pin \"1\" (uuid a) (net \"A\")) (pin \"2\" (net \"B\")))",
    );
    let children: Vec<_> = symbol.into_inner().collect();
    assert_eq!(
        frontend.extract_pins(&children),
        HashMap::from([
            ("1".to_string(), "A".to_string()),
            ("2".to_string(), "B".to_string())
        ])
    );
}

/// [KicadFrontend] global and hierarchical labels yield name and shape
///
/// **Given** labels with a shape and labels without one
/// **When** `parse_global_label` / `parse_hierarchical_label` are called
/// **Then** the name is the label string and the shape defaults to "passive"
///
/// **Mutation coverage**
/// - `src/frontends/kicad/parser.rs` - `KicadFrontend::parse_global_label`,
///   `KicadFrontend::parse_hierarchical_label`
///   (kills `==` -> `!=` on the STRING/shape lookups)
///
/// **Characterization**
/// - Shape is read when present and defaults to passive; both label kinds.
///
/// Tags: [contract,frontend]
#[test]
fn labels_yield_name_and_shape() {
    let frontend = KicadFrontend::new();

    let global = parse_rule(
        Rule::global_label,
        "(global_label \"PWR\" (shape input) (at 90 100) (uuid x))",
    );
    let parsed = frontend.parse_global_label(global).expect("parse");
    assert_eq!(parsed.name, "PWR");
    assert_eq!(parsed.shape, "input");

    let global_no_shape = parse_rule(Rule::global_label, "(global_label \"GND\" (at 90 100))");
    let parsed = frontend.parse_global_label(global_no_shape).expect("parse");
    assert_eq!(parsed.name, "GND");
    assert_eq!(parsed.shape, "passive");

    let hier = parse_rule(
        Rule::hierarchical_label,
        "(hierarchical_label \"TO_CHILD\" (shape output) (at 150 75) (uuid b))",
    );
    let parsed = frontend.parse_hierarchical_label(hier).expect("parse");
    assert_eq!(parsed.name, "TO_CHILD");
    assert_eq!(parsed.shape, "output");

    let hier_no_shape = parse_rule(
        Rule::hierarchical_label,
        "(hierarchical_label \"X\" (at 0 0))",
    );
    let parsed = frontend
        .parse_hierarchical_label(hier_no_shape)
        .expect("parse");
    assert_eq!(parsed.name, "X");
    assert_eq!(parsed.shape, "passive");
}

/// [KicadFrontend] a sheet yields its name, file and pins
///
/// **Given** a sheet with Sheetname/Sheetfile properties and a bare pin plus
/// a pin with at/uuid children
/// **When** `parse_sheet` is called
/// **Then** the properties and both pins are extracted exactly
///
/// **Mutation coverage**
/// - `src/frontends/kicad/parser.rs` - `KicadFrontend::parse_sheet`,
///   `KicadFrontend::parse_sheet_pin`
///   (kills `==` -> `!=` on the property lookups and `<` -> `==`/`<=`/`>` on
///   the sheet-pin child count)
///
/// **Characterization**
/// - Sheetname/Sheetfile and both pin forms are extracted exactly.
///
/// Tags: [contract,frontend]
#[test]
fn sheet_yields_name_file_and_pins() {
    let frontend = KicadFrontend::new();
    let sheet = parse_rule(
        Rule::sheet,
        "(sheet (at 300 50) (uuid d) \
         (property \"Sheetname\" \"ChildSheet\") \
         (property \"Sheetfile\" \"child.kicad_sch\") \
         (pin \"A\" input (at 10 10)) \
         (pin \"B\" output))",
    );
    let parsed = frontend.parse_sheet(sheet).expect("parse");
    assert_eq!(parsed.name, "ChildSheet");
    assert_eq!(parsed.file, "child.kicad_sch");
    assert_eq!(parsed.pins.len(), 2);
    assert_eq!(parsed.pins[0].name, "A");
    assert_eq!(parsed.pins[0].electrical_type, "input");
    assert_eq!(parsed.pins[1].name, "B");
    assert_eq!(parsed.pins[1].electrical_type, "output");
}

/// [KicadFrontend] `parse_coords` reads exactly two numbers
///
/// **Given** `at` pairs with 2 and 3 numbers
/// **When** `parse_coords` is called
/// **Then** both yield the first two coordinates
///
/// **Mutation coverage**
/// - `src/frontends/kicad/parser.rs` - `KicadFrontend::parse_coords`
///   (kills `<` -> `==`/`<=` via the 2-number case and `<` -> `>` via the
///   3-number case; the grammar cannot produce a 1-number `at`)
///
/// **Characterization**
/// - 2-number and 3-number `at` both yield the first two coordinates.
///
/// Tags: [contract,frontend,boundary]
#[test]
fn parse_coords_reads_two_numbers() {
    let two = parse_rule(Rule::at, "(at 100 50)");
    assert_eq!(KicadFrontend::parse_coords(&two), Some((100.0, 50.0)));
    let three = parse_rule(Rule::at, "(at 1 2 0)");
    assert_eq!(KicadFrontend::parse_coords(&three), Some((1.0, 2.0)));
}

/// [KicadFrontend] `find_string_child` returns the first inner string
///
/// **Given** a global-label-reference pair `(label "VCC")`
/// **When** `find_string_child` is called
/// **Then** it returns "VCC"
///
/// **Mutation coverage**
/// - `src/frontends/kicad/parser.rs` - `KicadFrontend::find_string_child`
///   (kills the `None`/`Some(empty)`/`Some("xyzzy")` FnValue replacements and
///   `==` -> `!=` on the STRING lookup)
///
/// **Characterization**
/// - Inner string child is returned.
///
/// Tags: [contract,frontend]
#[test]
fn find_string_child_returns_first_string() {
    let label_ref = parse_rule(Rule::global_label_ref, "(label \"VCC\")");
    assert_eq!(
        KicadFrontend::find_string_child(&label_ref),
        Some("VCC".to_string())
    );
}

/// [KicadFrontend] a no-connect marker yields its component and pin
///
/// **Given** a no_connect pair `(pin (ref "C1") (pin "2"))`
/// **When** `parse_no_connect` is called
/// **Then** it returns the marker for C1 pin 2
///
/// **Mutation coverage**
/// - `src/frontends/kicad/parser.rs` - `KicadFrontend::parse_no_connect`,
///   `KicadFrontend::parse_no_connect_pin`
///   (kills the `Ok(None)` and `Some(...)` FnValue replacements)
///
/// **Characterization**
/// - No-connect marker yields its component reference and pin.
///
/// Tags: [contract,frontend]
#[test]
fn no_connect_yields_component_and_pin() {
    let frontend = KicadFrontend::new();
    let no_connect = parse_rule(
        Rule::no_connect,
        "(no_connect (at 50 125) (pin (ref \"C1\") (pin \"2\")) (uuid d4e5))",
    );
    let parsed = frontend
        .parse_no_connect(no_connect)
        .expect("parse")
        .expect("marker");
    assert_eq!(parsed.component_ref, "C1");
    assert_eq!(parsed.pin, "2");
}

/// [KicadFrontend] component entries format reference and pin
///
/// **Given** a component R1 with pins 1->A and 2->B
/// **When** `component_entries` is called
/// **Then** it returns exactly R1.1->A and R1.2->B
///
/// **Mutation coverage**
/// - `src/frontends/kicad/parser.rs` - `KicadFrontend::component_entries`
///   (kills the `vec![]`/constant FnValue replacements)
///
/// **Characterization**
/// - Entries are formatted as REF.PIN -> net for every pin.
///
/// Tags: [contract,frontend]
#[test]
fn component_entries_format_reference_and_pin() {
    let comp = KicadComponent {
        reference: "R1".to_string(),
        value: "1k".to_string(),
        pins: HashMap::from([
            ("1".to_string(), "A".to_string()),
            ("2".to_string(), "B".to_string()),
        ]),
    };
    let entries = KicadFrontend::component_entries(&comp);
    assert_eq!(entries.len(), 2);
    assert!(entries.contains(&("R1.1".to_string(), "A".to_string())));
    assert!(entries.contains(&("R1.2".to_string(), "B".to_string())));
}

/// [KicadFrontend] a power flag entry needs a label
///
/// **Given** a power flag with label VCC and one without a label
/// **When** `power_flag_entry` is called
/// **Then** the labelled one yields PWR_VCC and the other None
///
/// **Mutation coverage**
/// - `src/frontends/kicad/parser.rs` - `KicadFrontend::power_flag_entry`
///   (kills the `None` and constant `Some(...)` FnValue replacements)
///
/// **Characterization**
/// - Labelled flag yields (PWR_VCC, VCC); unlabelled yields None.
///
/// Tags: [contract,frontend]
#[test]
fn power_flag_entry_requires_label() {
    let labelled = KicadPowerFlag {
        position: Some((1.0, 2.0)),
        label: Some("VCC".to_string()),
    };
    assert_eq!(
        KicadFrontend::power_flag_entry(&labelled),
        Some(("PWR_VCC".to_string(), "VCC".to_string()))
    );
    let unlabelled = KicadPowerFlag {
        position: None,
        label: None,
    };
    assert_eq!(KicadFrontend::power_flag_entry(&unlabelled), None);
}

/// [KicadFrontend] net entries map every node
///
/// **Given** a net "N" with node (R1, 1)
/// **When** `net_entries` is called
/// **Then** it returns R1.1 -> N
///
/// **Characterization**
/// - Every node of a net maps to REF.PIN -> net.
///
/// Tags: [contract,frontend]
#[test]
fn net_entries_map_every_node() {
    let schematic = KicadSchematic {
        global_labels: vec![KicadGlobalLabel {
            name: "N".to_string(),
            shape: "input".to_string(),
        }],
        ..Default::default()
    };
    let net = KicadNet {
        name: "N".to_string(),
        nodes: vec![("R1".to_string(), "1".to_string())],
    };
    assert_eq!(
        KicadFrontend::net_entries(&schematic, &net),
        vec![("R1.1".to_string(), "N".to_string())]
    );
}

/// [KicadFrontend] `parse_schematic` partitions every section type
///
/// **Given** the resistor, no-connect, hierarchical-sheet and directive
/// fixtures
/// **When** `parse_schematic` is called
/// **Then** every section has its exact expected count
///
/// **Mutation coverage**
/// - `src/frontends/kicad/parser.rs` - `KicadFrontend::parse_schematic`
///   (kills `==` -> `!=` in the five section partitions: a flipped partition
///   changes the count or the parsed content)
///
/// **Characterization**
/// - Fixture-based counts for four section kinds; catches a flipped
/// - partition but is coupled to fixture contents.
///
/// Tags: [contract,frontend,integration]
#[test]
fn parse_schematic_partitions_every_section() {
    let resistor = parse_fixture("src/frontends/tests/kicad_files/test_resistor.kicad_sch");
    assert_eq!(resistor.components.len(), 1);
    assert_eq!(resistor.nets.len(), 2);
    assert!(resistor.no_connects.is_empty());

    let no_connects = parse_fixture("src/frontends/tests/kicad_files/no_connect_test.kicad_sch");
    assert_eq!(no_connects.components.len(), 5);
    assert_eq!(no_connects.nets.len(), 5);
    assert_eq!(no_connects.no_connects.len(), 2);
    assert!(no_connects.global_labels.is_empty());

    let sheet = parse_fixture("src/frontends/tests/kicad_files/hierarchical_sheet_test.kicad_sch");
    assert_eq!(sheet.components.len(), 3);
    assert_eq!(sheet.nets.len(), 4);
    assert_eq!(sheet.hierarchical_labels.len(), 2);
    assert_eq!(sheet.global_labels.len(), 1);
    assert_eq!(sheet.hierarchical_sheets.len(), 1);
    assert!(sheet.power_flags.is_empty());

    let directives = parse_fixture("src/frontends/tests/kicad_files/directive_example.kicad_sch");
    assert_eq!(directives.simulation_commands.len(), 3);
}

/// [KicadFrontend] a power flag yields position and label
///
/// **Given** a power flag with `(at 10 20)` and a label child "VCC"
/// **When** `parse_power_flag` is called
/// **Then** the position is (10, 20) and the label is VCC
///
/// **Mutation coverage**
/// - `src/frontends/kicad/parser.rs` - `KicadFrontend::parse_power_flag`
///   (kills `==` -> `!=` on the `at` lookup: the wrong child has no coords)
///
/// **Characterization**
/// - Position and label are extracted from the power flag.
///
/// Tags: [contract,frontend]
#[test]
fn power_flag_yields_position_and_label() {
    let frontend = KicadFrontend::new();
    let power_flag = parse_rule(
        Rule::power_flag,
        "(power_flag (at 10 20) (uuid x) (label \"VCC\"))",
    );
    let parsed = frontend.parse_power_flag(power_flag).expect("parse");
    assert_eq!(parsed.position, Some((10.0, 20.0)));
    assert_eq!(parsed.label, Some("VCC".to_string()));
}

/// [KicadFrontend] a net yields its name and nodes
///
/// **Given** a net snippet with code, name and two nodes
/// **When** `parse_net` is called
/// **Then** the name and both (ref, pin) nodes are extracted exactly
///
/// **Mutation coverage**
/// - `src/frontends/kicad/parser.rs` - `KicadFrontend::parse_net`,
///   `KicadFrontend::parse_net_node`
///   (kills `==` -> `!=` on the node filter and the `None`/constant FnValue
///   replacements of `parse_net_node`)
///
/// **Characterization**
/// - Net name and both (ref, pin) nodes are extracted exactly.
///
/// Tags: [contract,frontend]
#[test]
fn net_yields_name_and_nodes() {
    let frontend = KicadFrontend::new();
    let net = parse_rule(
        Rule::net,
        "(net (code 1) (name \"N-001\") \
         (node (ref \"R1\") (pin \"1\")) \
         (node (ref \"R2\") (pin \"2\")))",
    );
    let parsed = frontend.parse_net(net).expect("parse");
    assert_eq!(parsed.name, "N-001");
    assert_eq!(
        parsed.nodes,
        vec![
            ("R1".to_string(), "1".to_string()),
            ("R2".to_string(), "2".to_string())
        ]
    );
}
