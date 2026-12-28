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

/// Store stamp-pattern validity across the corpus
///
/// **Given** every netlist in `netlists/spice/`
/// **When** each is parsed and prepared, then the store's sparsity pattern is computed
/// **Then** every pattern position resolves inside the variable space
/// (real and complex)
///
/// **Characterization**
/// - The slice-3b equivalence pin compared the store patterns against the
///   per-element `get_stamp_indices` AoS walk; that oracle died with the
///   element vector (slice 4) - the bundle-side setup it read no longer
///   runs. What remains of the invariant is the validity check: the pattern
///   the solver consumes must reference only real variables for every
///   corpus deck. Pattern order correctness stays covered by the end-to-end
///   corpus run and the vendor references. A mismatch names the deck.
///
/// Tags: [contract,integration,pattern]
#[test]
fn test_store_stamp_patterns_are_in_range() {
    let files = cir_files("spice");
    assert!(!files.is_empty(), "no netlists found in netlists/spice/");
    files.into_iter().for_each(|path| {
        let code = std::fs::read_to_string(&path).expect("read netlist");
        let simulation = SpiceFrontend::parse_spice_code(&code)
            .unwrap_or_else(|error| panic!("{} failed to parse: {error}", path.display()));
        let prepared = crate::sim::PreparedSimulation::try_from(simulation)
            .unwrap_or_else(|error| panic!("{} failed to prepare: {error}", path.display()));
        let simulation = prepared.into_inner();
        let n_vars = simulation.variables.len();
        let mut real = Vec::new();
        let mut cplx = Vec::new();
        simulation.store.stamp_patterns(&mut real, &mut cplx);
        let out_of_range: Vec<_> = real
            .iter()
            .chain(cplx.iter())
            .filter(|(row, col)| *row >= n_vars || *col >= n_vars)
            .collect();
        assert!(
            out_of_range.is_empty(),
            "{}: pattern positions outside {n_vars} variables: {out_of_range:?}",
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
