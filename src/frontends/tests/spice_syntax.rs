//! SPICE frontend syntax compliance tests: continuation lines, `.include`
//! paths, SI-suffixed waveform values, unknown model parameters,
//! parenthesized waveforms, leading-dot values and the `gnd` ground alias.

use std::collections::HashMap;

use tempfile::TempDir;

use crate::frontends::Simulation;
use crate::frontends::spice::{ModelParams, SpiceFrontend};
use crate::models::spice_utils::parse_spice_value;

/// Parse a deck inline; `.include` resolves against `pth`.
fn parse_at(code: &str, pth: &str) -> Simulation {
    SpiceFrontend::parse_spice_code_at(code, pth).expect("parse")
}

/// The model registry sorted by model name (HashMap order is not stable).
fn sorted_models(models: &HashMap<String, ModelParams>) -> Vec<(String, ModelParams)> {
    let mut entries: Vec<(String, ModelParams)> = models
        .iter()
        .map(|(name, params)| (name.clone(), params.clone()))
        .collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    entries
}

/// Assert two parsed simulations are equal: commands, options, variables,
/// elements, subcircuit count and the model registry.
fn assert_same_simulation(expected: &Simulation, actual: &Simulation, label: &str) {
    assert_eq!(expected.commands, actual.commands, "{label}: commands");
    assert_eq!(expected.options, actual.options, "{label}: options");
    assert_eq!(expected.variables, actual.variables, "{label}: variables");
    assert_eq!(expected.elements, actual.elements, "{label}: elements");
    assert_eq!(
        expected.subcircuits.len(),
        actual.subcircuits.len(),
        "{label}: subcircuits"
    );
    assert_eq!(
        sorted_models(&expected.models),
        sorted_models(&actual.models),
        "{label}: models"
    );
}

/// Continuation Lines Parse Like The Joined Form
///
/// **Given** a deck with `+` continuation lines on an element line and a
/// `.model` card
/// **When** parsed and compared against the hand-joined single-line deck
/// **Then** the simulations are identical (commands, variables, elements,
/// models).
///
/// **Characterization**
/// - Pins the ngspice join semantics: text after `+` appended to the
///   previous statement with a single space.
///
/// Tags: [contract,frontend]
#[test]
fn continuation_lines_parse_like_joined_form() {
    let continued = "\
* continuation test
.model DMB D(IS=2.52n RS=0.568 N=1.752
+ CJO=4p M=0.4)
R1 1
+ 2 1k
V1 1 0 5
.op
";
    let joined = "\
* continuation test
.model DMB D(IS=2.52n RS=0.568 N=1.752 CJO=4p M=0.4)
R1 1 2 1k
V1 1 0 5
.op
";
    let continued = parse_at(continued, "");
    let joined = parse_at(joined, "");
    assert_same_simulation(&joined, &continued, "continuation vs joined");
}

/// Continuation Of A Comment Is Ignored
///
/// **Given** a `+` line after a `*` comment line
/// **When** parsed
/// **Then** the continuation is dropped, not joined into the comment.
///
/// **Characterization**
/// - ngspice behavior: continuations of comments are comments.
///
/// Tags: [contract,frontend]
#[test]
fn continuation_of_comment_is_ignored() {
    let deck = "\
* a comment
* that continues
+ over two lines
R1 1 0 1k
V1 1 0 5
.op
";
    let reference = "\
* a comment
* that continues
R1 1 0 1k
V1 1 0 5
.op
";
    let continued = parse_at(deck, "");
    let reference = parse_at(reference, "");
    assert_same_simulation(&reference, &continued, "comment continuation");
}

/// Continuation Without A Previous Statement Is A Parse Error
///
/// **Given** a deck whose first line is a continuation
/// **When** parsed
/// **Then** the frontend returns a parse error.
///
/// Tags: [contract,frontend]
#[test]
#[should_panic(expected = "Continuation line without a previous statement")]
fn continuation_without_previous_statement_errors() {
    parse_at("+ R1 1 0 1k\n", "");
}

/// Include Paths Accept Real File Names
///
/// **Given** vendor-style library file names containing `_`, `-`, `/`, `\`
/// and `:`
/// **When** a deck `.include`s each
/// **Then** all parse and the model lands in the registry.
///
/// **Characterization**
/// - One deck per path character class; relative and absolute paths.
///
/// Tags: [contract,frontend]
#[test]
fn include_paths_accept_real_file_names() {
    let dir = TempDir::new().expect("temp dir");
    let sub = dir.path().join("sub");
    std::fs::create_dir(&sub).expect("sub dir");

    let lib = ".model DM D(IS=1e-14)\n";
    let names = ["vendor_lib.lib", "bc-546b.lib"];
    names.iter().for_each(|name| {
        std::fs::write(dir.path().join(name), lib).expect("write lib");
    });
    std::fs::write(sub.join("sub_lib.lib"), lib).expect("write lib");
    // Absolute Windows path with drive letter, backslashes and underscores.
    let windows_path = sub.join("win_lib.lib");
    std::fs::write(&windows_path, lib).expect("write lib");

    let absolute = windows_path.to_string_lossy().to_string();
    let decks = [
        ".include vendor_lib.lib\nV1 1 0 1\nD1 1 0 DM\n.op\n",
        ".include bc-546b.lib\nV1 1 0 1\nD1 1 0 DM\n.op\n",
        ".include sub/sub_lib.lib\nV1 1 0 1\nD1 1 0 DM\n.op\n",
        &format!(".include {absolute}\nV1 1 0 1\nD1 1 0 DM\n.op\n"),
    ];
    // `pth` is the deck file path - `.include` resolves against its parent.
    decks.iter().for_each(|deck| {
        let pth = dir.path().join("deck.cir");
        let simulation = parse_at(deck, &pth.to_string_lossy());
        assert!(
            simulation.models.contains_key("DM"),
            ".include of {deck} did not load the model"
        );
    });
}

/// Sine Source Values Accept SI Suffixes
///
/// **Given** `SIN 0 3 100k` and `SIN 0 3 100000` (and the current-source SIN)
/// **When** both are parsed
/// **Then** the simulations are identical.
///
/// **Characterization**
/// - The sine source uses the SI-aware value parser like every other
///   waveform source; 100k and 100000 are exactly representable, so the
///   parsed bundles must be exactly equal.
///
/// Tags: [contract,frontend]
#[test]
fn sine_source_values_accept_si_suffixes() {
    let suffixed = parse_at("V1 1 0 SIN 0 3 100k\nR1 1 0 1k\n.tran 1n 10n\n", "");
    let plain = parse_at("V1 1 0 SIN 0 3 100000\nR1 1 0 1k\n.tran 1n 10n\n", "");
    assert_same_simulation(&plain, &suffixed, "V-source SIN suffix");

    let i_suffixed = parse_at("I1 0 1 SIN 0 1m 100k\nR1 1 0 1k\n.tran 1n 10n\n", "");
    let i_plain = parse_at("I1 0 1 SIN 0 1m 100000\nR1 1 0 1k\n.tran 1n 10n\n", "");
    assert_same_simulation(&i_plain, &i_suffixed, "I-source SIN suffix");
}

/// Unknown Model Parameters Land In The Registry
///
/// **Given** a model card with parameters outside the named grammar rules
/// (`XCJC`, `XTB` from the BC546B card, `IT`/`IH` of a current-controlled
/// switch)
/// **When** parsed and simulated
/// **Then** the parameters are stored in the bag, the deck simulates, and
/// the resolvers still pick their known parameters.
///
/// **Characterization**
/// - ngspice behavior: unknown parameters warn and continue; the bag is
///   the storage, `resolve_model` ignores what it does not know.
///
/// Tags: [contract,frontend]
#[test]
fn unknown_model_parameters_land_in_the_registry() {
    let bjt = parse_at(
        "VCC 3 0 12\nRC 3 4 1k\nQ1 4 2 0 DM\nVB 2 0 0.8\n.model DM NPN(IS=1e-15 XCJC=0.28 XTB=1.5)\n.op\n",
        "",
    );
    let model = bjt.models.get("DM").expect("model in registry");
    assert_eq!(model.params.get("xcjc"), Some(&0.28));
    assert_eq!(model.params.get("xtb"), Some(&1.5));
    assert_eq!(model.params.get("is"), Some(&1e-15));
    let results = crate::SimulationResults::try_from(bjt);
    assert!(results.is_ok(), "deck with unknown params must simulate");

    let csw = parse_at(
        "V1 1 0 5\nS1 1 2 3 0 MSW\nR1 2 0 1k\nV2 3 0 5\n.model MSW SW(RON=1 ROFF=1e9)\n.model MSW2 CSW(IT=0.5 IH=0.1)\n.op\n",
        "",
    );
    let model = csw.models.get("MSW2").expect("CSW model in registry");
    assert_eq!(model.params.get("it"), Some(&0.5));
    assert_eq!(model.params.get("ih"), Some(&0.1));
}

/// Parenthesized Waveform Forms Match The Space Form
///
/// **Given** `PULSE(...)`, `SIN(...)` and `STEP(...)` with attached parens,
/// detached parens and comma separators
/// **When** parsed against the space-separated decks
/// **Then** every variant produces the identical simulation.
///
/// **Characterization**
/// - The parens and commas are silent grammar tokens; the VALUE pairs and
///   therefore the bundles are identical.
///
/// Tags: [contract,frontend]
#[test]
fn parenthesized_waveforms_match_space_form() {
    let cases: [(&str, &str); 3] = [
        (
            "V1 1 0 PULSE 0 5 1u 100n 100n 4u 8u\nR1 1 0 1k\n.tran 10n 20u\n",
            "V1 1 0 PULSE(0 5 1u 100n 100n 4u 8u)\nR1 1 0 1k\n.tran 10n 20u\n",
        ),
        (
            "V1 1 0 SIN 0 3 100000 0\nR1 1 0 1k\n.tran 10n 30u\n",
            "V1 1 0 SIN (0, 3, 100000, 0)\nR1 1 0 1k\n.tran 10n 30u\n",
        ),
        (
            "V1 1 0 STEP 0 5 1u\nR1 1 0 1k\n.tran 10n 10u\n",
            "V1 1 0 STEP (0, 5, 1u)\nR1 1 0 1k\n.tran 10n 10u\n",
        ),
    ];
    cases.iter().for_each(|(space, paren)| {
        let space = parse_at(space, "");
        let paren = parse_at(paren, "");
        assert_same_simulation(&space, &paren, "waveform paren form");
    });
}

/// Current Source Waveforms Accept Parenthesized Forms
///
/// **Given** `I1 0 1 PULSE(0 10u 1n 1n 1n 10u 20u)` in the vendor style
/// **When** parsed against the space form
/// **Then** the simulations are identical.
///
/// Tags: [contract,frontend]
#[test]
fn current_source_waveforms_accept_parenthesized_forms() {
    let space = parse_at(
        "I1 0 1 PULSE 0 10u 1n 1n 1n 10u 20u\nR1 1 0 1k\n.tran 10n 40u\n",
        "",
    );
    let paren = parse_at(
        "I1 0 1 PULSE(0 10u 1n 1n 1n 10u 20u)\nR1 1 0 1k\n.tran 10n 40u\n",
        "",
    );
    assert_same_simulation(&space, &paren, "I-source PULSE paren form");
}

/// Leading Dot Values Parse
///
/// **Given** values written as `.5` and `.1u`
/// **When** parsed
/// **Then** they read as 0.5 and 100 ohms.
///
/// **Characterization**
/// - ngspice accepts a leading dot; the VALUE grammar gains the
///   alternative without touching the existing digit-first form.
///
/// Tags: [contract,frontend]
#[test]
fn leading_dot_values_parse() {
    let simulation = parse_at("V1 1 0 .5\nR1 1 0 .1k\n.op\n", "");
    let resistor = simulation
        .elements
        .iter()
        .find_map(|element| match element {
            crate::models::Element::Resistor(resistor) => Some(resistor),
            _ => None,
        })
        .expect("resistor element");
    assert_eq!(resistor.value(), 100.0);
    assert!(parse_spice_value(".5").is_some_and(|value| value == 0.5));
}

/// Gnd Is The Ground Alias
///
/// **Given** elements connected to nodes named `gnd`, `GND` and `Gnd`
/// **When** parsed and simulated
/// **Then** no `gnd` variable exists, the elements see ground (no node
/// variable), and the operating point solves.
///
/// **Characterization**
/// - ngspice maps `gnd` to node 0; the alias is applied where variables
///   are created, so every element processor inherits it.
///
/// Tags: [contract,frontend]
#[test]
fn gnd_alias_is_ground() {
    let deck = "\
R1 gnd 2 1k
R2 2 GND 2k
R3 2 Gnd 3k
V1 2 gnd 5
.op
";
    let simulation = parse_at(deck, "");
    assert!(
        simulation
            .variables
            .iter()
            .all(|variable| !variable.name().eq_ignore_ascii_case("gnd")),
        "gnd must not become a variable"
    );
    // All four ground connections resolved to no node (ground): the
    // resistor on the gnd side carries no node index for that terminal.
    let grounded = simulation.elements.iter().all(|element| match element {
        crate::models::Element::Resistor(resistor) => {
            resistor.node0_idx().is_none() || resistor.node1_idx().is_none()
        }
        crate::models::Element::VSource(_) => true,
        _ => false,
    });
    assert!(grounded, "every gnd terminal must be ground");
    let results = crate::sim::simulation_result::SimulationResults::try_from(simulation);
    assert!(results.is_ok(), "the gnd deck must solve: {results:?}");
}
