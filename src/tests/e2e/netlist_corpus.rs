//! End-to-end runs over the committed netlist corpus.

use std::path::{Path, PathBuf};

use crate::frontends::Simulation;
use crate::frontends::ngspice::NgspiceFrontend;
use crate::frontends::spice::SpiceFrontend;
use crate::sim::simulation_result::SimulationResults;

/// Corpus root: `spice/` (pest parser), `ngspice/` (ngspice dialect),
/// `known_failing/` (documented bugs) and `size/` (big ladders owned by the
/// Python benchmark scripts, not run here).
const NETLISTS: &str = "src/tests/e2e/netlists";

/// Sorted `.cir` files of one corpus folder (empty when the folder is gone).
fn cir_files(folder: &str) -> Vec<PathBuf> {
    let dir = Path::new(NETLISTS).join(folder);
    if !dir.exists() {
        return Vec::new();
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("corpus folder")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "cir"))
        .collect();
    files.sort();
    files
}

/// Simulate a parsed deck end-to-end and return the results.
fn simulate(simulation: Simulation) -> SimulationResults {
    SimulationResults::try_from(simulation).expect("simulation should run")
}

/// Corpus End-to-End Test
///
/// **Given** every netlist in `netlists/spice/`
/// **When** each is parsed by the SPICE frontend and simulated
/// **Then** every netlist produces at least one result without an error
///
/// One test runs the whole corpus: a broken netlist fails with its path in
/// the message.
///
/// **Characterization**
/// - Runs every corpus netlist end-to-end and requires at least one result;
/// - a failure names the file. Broad but shallow.
///
/// Tags: [contract,integration]
#[test]
fn test_netlist_corpus_end_to_end() {
    let files = cir_files("spice");
    assert!(!files.is_empty(), "no netlists found in netlists/spice/");

    files.iter().for_each(|path| {
        let code = std::fs::read_to_string(path).expect("read netlist");
        let simulation = SpiceFrontend::parse_spice_code(&code)
            .unwrap_or_else(|error| panic!("{} failed to parse: {error}", path.display()));
        let results = SimulationResults::try_from(simulation)
            .unwrap_or_else(|error| panic!("{} failed to simulate: {error}", path.display()));
        assert!(
            !results.results.is_empty(),
            "{} produced no results",
            path.display()
        );
    });
}

/// Store stamp-pattern equivalence (slice 3b pin)
///
/// **Given** every netlist in `netlists/spice/`
/// **When** each is parsed and prepared, then both pattern sources computed
/// **Then** `Elements::stamp_patterns` yields the exact same position
/// sequence as the per-element `get_stamp_indices` / `get_cplx_stamp_indices`
/// AoS walk - real and complex, in order
///
/// **Characterization**
/// - Pins the store-side sparsity patterns (which the solver consumes) to be
///   byte-identical to the AoS dispatch they replaced. Order matters: the
///   solver's elimination order depends on the pattern entry order, so the
///   deck-ordered store walk (slice 3b's `Elements::deck`) must reproduce the
///   deck-ordered AoS walk exactly. A mismatch names the deck.
///
/// Tags: [contract,integration,pattern]
#[test]
fn test_store_stamp_patterns_match_the_elements_walk() {
    let files = cir_files("spice");
    assert!(!files.is_empty(), "no netlists found in netlists/spice/");
    files.into_iter().for_each(|path| {
        let code = std::fs::read_to_string(&path).expect("read netlist");
        let simulation = SpiceFrontend::parse_spice_code(&code)
            .unwrap_or_else(|error| panic!("{} failed to parse: {error}", path.display()));
        let prepared = crate::sim::PreparedSimulation::try_from(simulation)
            .unwrap_or_else(|error| panic!("{} failed to prepare: {error}", path.display()));
        let simulation = prepared.into_inner();
        let mut real = Vec::new();
        let mut cplx = Vec::new();
        simulation.store.stamp_patterns(&mut real, &mut cplx);
        let aos_real: Vec<(usize, usize)> = simulation
            .elements
            .iter()
            .filter_map(|element| element.get_stamp_indices())
            .flatten()
            .collect();
        let aos_cplx: Vec<(usize, usize)> = simulation
            .elements
            .iter()
            .filter_map(|element| element.get_cplx_stamp_indices())
            .flatten()
            .collect();
        assert_eq!(
            real,
            aos_real,
            "{}: real pattern mismatch (order or content)",
            path.display()
        );
        assert_eq!(
            cplx,
            aos_cplx,
            "{}: complex pattern mismatch (order or content)",
            path.display()
        );
    });
}

/// Known-Failing Netlist Test
///
/// **Given** every netlist in `netlists/known_failing/`
/// **When** each is simulated
/// **Then** it fails today - this test starts failing once a bug is fixed,
/// forcing the file to be moved back into the corpus. An empty folder means
/// every documented failure was fixed.
///
/// **Characterization**
/// - Pins documented failures: each known-failing netlist must still error;
/// - it starts failing when a bug is fixed, as intended.
///
/// Tags: [regression,integration]
#[test]
#[ignore = "known bugs: run with --ignored to see the documented failures"]
fn test_known_failing_netlists() {
    let files = cir_files("known_failing");
    if files.is_empty() {
        return;
    }

    files.iter().for_each(|path| {
        let code = std::fs::read_to_string(path).expect("read netlist");
        let simulation = SpiceFrontend::parse_spice_code(&code).expect("known failure parses");
        let result = SimulationResults::try_from(simulation);
        assert!(
            result.is_err(),
            "{} simulates now - move it back into netlists/spice/",
            path.display()
        );
        let error = result.expect_err("checked above");
        println!("{}: {error}", path.display());
    });
}

/// ngspice Frontend End-to-End Test
///
/// **Given** ngspice-format decks (title line, `.model`, `.op`, `.end`):
/// inline examples and every netlist in `netlists/ngspice/`
/// **When** they are parsed by the ngspice frontend and simulated
/// **Then** every deck produces at least one result
///
/// The ngspice frontend has its own parser, so it gets its own end-to-end
/// test instead of sharing the SPICE corpus test.
///
/// **Characterization**
/// - ngspice dialect decks (inline plus corpus) must parse and yield at least one result.
///
/// Tags: [contract,integration]
#[test]
fn test_ngspice_frontend_end_to_end() {
    const RC_DECK: &str = "\
* rc low-pass
V1 in 0 DC 5 AC 1
R1 in out 1k
C1 out 0 100n
.op
.end
";
    const DIODE_DECK: &str = "\
* diode clipper
V1 in 0 DC 5
R1 in out 1k
D1 out 0 DMOD
.model DMOD D (IS=1e-14 N=1)
.op
.end
";

    let mut decks: Vec<String> = vec![RC_DECK.to_string(), DIODE_DECK.to_string()];
    cir_files("ngspice")
        .iter()
        .for_each(|path| decks.push(std::fs::read_to_string(path).expect("read netlist")));

    decks.iter().for_each(|deck| {
        let simulation =
            NgspiceFrontend::parse_ngspice_code(deck).expect("ngspice deck should parse");
        let results = simulate(simulation);
        assert!(
            !results.results.is_empty(),
            "ngspice deck produced no results"
        );
    });
}
