//! End-to-end runs over the committed netlist corpus.

use std::path::{Path, PathBuf};

use crate::frontends::Simulation;
use crate::frontends::ngspice::NgspiceFrontend;
use crate::frontends::spice::SpiceFrontend;
use crate::sim::simulation_result::SimulationResults;

/// Netlists above this size run for minutes in a debug build; their timing
/// is covered by `scripts/e12_ladder_bench.py` instead.
const MAX_CORPUS_BYTES: u64 = 400_000;

/// SPICE corpus files in `test/`, below the size cap.
///
/// `-ng.cir` files are written in the ngspice dialect and belong to the
/// ngspice test below, not to the pest SPICE parser.
fn corpus() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir("test")
        .expect("test corpus directory")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "cir"))
        .filter(|path| !path.to_string_lossy().ends_with("-ng.cir"))
        .filter(|path| std::fs::metadata(path).is_ok_and(|meta| meta.len() <= MAX_CORPUS_BYTES))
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
/// **Given** every committed SPICE netlist in `test/` (below the size cap)
/// **When** it is parsed by the SPICE frontend and simulated
/// **Then** each netlist produces at least one result without an error
///
/// One test runs the whole corpus: a broken netlist fails with its path in
/// the message.
#[test]
fn test_netlist_corpus_end_to_end() {
    let files = corpus();
    assert!(!files.is_empty(), "no netlists found in test/");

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
        assert!(
            Path::new(path).exists(),
            "corpus file vanished during the run"
        );
    });
}

/// ngspice Frontend End-to-End Test
///
/// **Given** ngspice-format decks (title line, `.model`, `.op`, `.end`)
/// **When** they are parsed by the ngspice frontend and simulated
/// **Then** each deck produces at least one result
///
/// The ngspice frontend has its own parser, so it gets its own end-to-end
/// test instead of sharing the SPICE corpus test.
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

    [RC_DECK, DIODE_DECK].iter().for_each(|deck| {
        let simulation =
            NgspiceFrontend::parse_ngspice_code(deck).expect("ngspice deck should parse");
        let results = simulate(simulation);
        assert!(
            !results.results.is_empty(),
            "ngspice deck produced no results"
        );
    });
}
