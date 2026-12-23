//! MOS accuracy comparison against ngspice (manual, ignored by default).

/// [MOS accuracy] The MOS corpus decks match ngspice within tolerance
///
/// **Given** ngspice installed and a built `splice` binary
/// **When** `scripts/mos_ngspice_compare.py` runs
/// **Then** every MOS corpus deck matches ngspice per node
/// (`|a-b| <= 1e-3*max(|a|,|b|) + 1e-6`)
///
/// Ignored by default: CI has no ngspice. Run with
/// `cargo test -- --ignored test_mos_corpus_matches_ngspice`.
///
/// **Characterization**
/// - Manual, ignored comparison through an external script; accepts exit 2
/// - (missing prerequisites), so it can pass without comparing anything.
///
/// Tags: [contract,models,needs-oracle]
#[test]
#[ignore = "requires ngspice and a built binary"]
fn test_mos_corpus_matches_ngspice() {
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/scripts/mos_ngspice_compare.py"
    );
    let python = if cfg!(windows) { "python" } else { "python3" };
    let status = std::process::Command::new(python)
        .arg(script)
        .status()
        .expect("spawn the comparison script");
    match status.code() {
        // 0: every deck matches; 2: prerequisites missing (skip).
        Some(0 | 2) => {}
        other => panic!("MOS corpus does not match ngspice: {other:?}"),
    }
}
