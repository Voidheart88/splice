//! Vendor model validation: the 1N4148, BC546B and 2N7000 datasheet models
//! under `src/tests/e2e/netlists/vendors/`.
//!
//! Three layers, matching `docs/todo.md` (model parity > validation):
//!
//! 1. the vendor files load and their key parameters land in the model
//!    registry (`test_vendor_model_files_load`),
//! 2. the vendor decks match the committed ngspice references
//!    (`test_vendor_decks_match_ngspice_references` - the references are
//!    generated once with `scripts/vendor_ngspice_reference.py`; nodes with
//!    today's model gaps carry a `known_deviation` bound in the file),
//! 3. the built-in model defaults match ngspice's (probed via `showmod`)
//!    except for a documented deviation list, and boundary parameter
//!    values never panic (`test_defaults_match_ngspice`,
//!    `test_model_parameter_boundaries`).
//!
//! The reference comparison mirrors `scripts/vendor_ngspice_reference.py
//! --verify`: tolerance `atol + rtol*max(|a|,|b|)`, TRAN references
//! interpolated from ngspice's native trace onto Splice's time points,
//! AC magnitudes interpolated in log-frequency.

use std::path::{Path, PathBuf};

use crate::frontends::Simulation;
use crate::frontends::spice::{ModelType, SpiceFrontend};
use crate::models::Unit;
use crate::sim::simulation_result::{Sim, SimulationResults};
use crate::spot::Numeric;

/// Tolerance of the ngspice reference comparison (mos_ngspice_compare defaults).
const RTOL: Numeric = 1e-3;
const ATOL: Numeric = 1e-6;

const VENDOR_DIR: &str = "src/tests/e2e/netlists/vendors";
const REFERENCE_DIR: &str = "src/tests/e2e/netlists/vendors/references";

fn vendor_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(VENDOR_DIR)
        .join(name)
}

fn reference_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(REFERENCE_DIR)
}

/// Parse a vendor deck from disk; `.include` resolves against its folder.
fn parse_deck(deck: &str) -> Simulation {
    let path = vendor_path(deck);
    let code = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {deck}: {e}"));
    SpiceFrontend::parse_spice_code_at(&code, &path.to_string_lossy())
        .unwrap_or_else(|e| panic!("{deck} failed to parse: {e}"))
}

/// Parse an inline probe deck; the include path resolves against the
/// vendor folder.
fn parse_probe(name: &str, code: &str) -> Simulation {
    SpiceFrontend::parse_spice_code_at(code, &vendor_path(name).to_string_lossy())
        .unwrap_or_else(|e| panic!("{name} failed to parse: {e}"))
}

/// One parsed `.ref` file: header columns, recorded deviation bounds, rows.
struct Reference {
    columns: Vec<String>,
    deviations: Vec<(String, Numeric)>,
    rows: Vec<Vec<Numeric>>,
}

fn parse_reference(name: &str) -> Reference {
    let text = std::fs::read_to_string(reference_dir().join(name)).unwrap_or_else(|e| {
        panic!("read {name}: {e} (generate with scripts/vendor_ngspice_reference.py)")
    });
    let mut columns = Vec::new();
    let mut deviations = Vec::new();
    let mut rows = Vec::new();
    text.lines()
        .map(|line| classify_line(name, line))
        .for_each(|classified| match classified {
            ClassifiedLine::Skip => {}
            ClassifiedLine::Deviation(node, bound) => deviations.push((node, bound)),
            ClassifiedLine::Header(tokens) => columns = tokens,
            ClassifiedLine::Row(row) => rows.push(row),
        });
    assert!(!columns.is_empty(), "{name}: no header");
    assert!(!rows.is_empty(), "{name}: no rows");
    Reference {
        columns,
        deviations,
        rows,
    }
}

/// One classified `.ref` line.
enum ClassifiedLine {
    Skip,
    Deviation(String, Numeric),
    Header(Vec<String>),
    Row(Vec<Numeric>),
}

/// Comment, blank, header (first non-numeric line) and data rows of a `.ref`.
fn classify_line(name: &str, line: &str) -> ClassifiedLine {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return ClassifiedLine::Skip;
    }
    if let Some(rest) = trimmed.strip_prefix("# known_deviation: ") {
        let (node, bound) = rest
            .split_once('=')
            .unwrap_or_else(|| panic!("{name}: bad deviation line {trimmed:?}"));
        return ClassifiedLine::Deviation(
            node.trim().to_string(),
            bound
                .trim()
                .parse::<Numeric>()
                .unwrap_or_else(|e| panic!("{name}: bad deviation bound: {e}")),
        );
    }
    if trimmed.starts_with('#') {
        return ClassifiedLine::Skip;
    }
    let tokens: Vec<&str> = trimmed.split(',').map(str::trim).collect();
    let numeric = |token: &str| {
        token
            .parse::<Numeric>()
            .unwrap_or_else(|e| panic!("{name}: bad value {token:?}: {e}"))
    };
    match tokens.first().unwrap_or(&"").parse::<Numeric>() {
        Ok(_) => ClassifiedLine::Row(tokens.iter().map(|token| numeric(token)).collect()),
        Err(_) => ClassifiedLine::Header(tokens.iter().map(|token| token.to_string()).collect()),
    }
}

impl Reference {
    /// Per-node reference series `(axis, value)` from the columns after the axis.
    fn series(&self) -> Vec<(String, Vec<(Numeric, Numeric)>)> {
        (1..self.columns.len())
            .map(|col| self.node_series(col))
            .collect()
    }

    /// The series of one column: `(axis value, column value)` per row.
    fn node_series(&self, col: usize) -> (String, Vec<(Numeric, Numeric)>) {
        let values = self.rows.iter().map(|row| (row[0], row[col])).collect();
        (self.columns[col].clone(), values)
    }

    fn deviation_bound(&self, node: &str) -> Option<Numeric> {
        self.deviations
            .iter()
            .find(|(n, _)| n == node)
            .map(|(_, b)| *b)
    }
}

/// Linear interpolation of a sorted `(x, y)` series, clamped at the ends
/// (mos_ngspice_compare.interpolate).
fn interpolate(series: &[(Numeric, Numeric)], x: Numeric) -> Numeric {
    let first = series.first().unwrap_or_else(|| panic!("empty series"));
    if x <= first.0 {
        return first.1;
    }
    let last = series.last().expect("checked non-empty");
    if x >= last.0 {
        return last.1;
    }
    series
        .windows(2)
        .find(|pair| pair[0].0 <= x && x <= pair[1].0)
        .map(|pair| {
            let (x0, y0) = pair[0];
            let (x1, y1) = pair[1];
            let t = (x - x0) / (x1 - x0);
            t.mul_add(y1 - y0, y0)
        })
        .unwrap_or(last.1)
}

/// Reference value at one axis point (AC interpolates the stored magnitude
/// in log-frequency, like the generator script).
fn golden_at(analysis: &str, series: &[(Numeric, Numeric)], x: Numeric) -> Numeric {
    if analysis == "ac" {
        let log_series: Vec<(Numeric, Numeric)> = series
            .iter()
            .filter(|(f, _)| *f > 0.0)
            .map(|(f, v)| (f.log10(), *v))
            .collect();
        return interpolate(&log_series, x.log10());
    }
    interpolate(series, x)
}

/// Node-voltage `(name, value)` pairs of one result row, resolved through
/// the shared variable table. Node variables carry the raw node name
/// ("1", "2", ...) and `Unit::Volt`; branch currents are amperes.
fn node_voltages(
    results: &SimulationResults,
    values: &[(usize, Numeric)],
) -> Vec<(String, Numeric)> {
    values
        .iter()
        .filter_map(|(idx, value)| {
            let var = results.variables.get(*idx)?;
            (var.unit() == Unit::Volt).then(|| (var.name().to_string(), *value))
        })
        .collect()
}

/// Splice series per node of one analysis result: OP at x = 0, DC over the
/// sweep values, TRAN over time, AC as magnitudes over frequency.
fn analysis_series(
    results: &SimulationResults,
    sim: &Sim,
) -> Vec<(String, Vec<(Numeric, Numeric)>)> {
    let push = |out: &mut Vec<(String, Vec<(Numeric, Numeric)>)>,
                x: Numeric,
                row: Vec<(String, Numeric)>| {
        row.into_iter().for_each(
            |(name, value)| match out.iter_mut().find(|(n, _)| *n == name) {
                Some((_, series)) => series.push((x, value)),
                None => out.push((name, vec![(x, value)])),
            },
        );
    };
    match sim {
        Sim::Op(values) => node_voltages(results, values)
            .into_iter()
            .map(|(name, value)| (name, vec![(0.0, value)]))
            .collect(),
        Sim::Dc(dc) => {
            let mut out = Vec::new();
            dc.values
                .iter()
                .zip(&dc.steps)
                .for_each(|(x, step)| push(&mut out, *x, node_voltages(results, step)));
            out
        }
        Sim::Tran(points) => {
            let mut out = Vec::new();
            points
                .iter()
                .for_each(|(t, row)| push(&mut out, *t, node_voltages(results, row)));
            out
        }
        Sim::Ac(bode) => {
            let mut out = Vec::new();
            bode.iter()
                .for_each(|(f, row)| push(&mut out, *f, ac_magnitudes(results, row)));
            out
        }
        Sim::Noise(noise) => {
            let onoise = noise.points.iter().map(|(f, o, _)| (*f, *o)).collect();
            let inoise = noise.points.iter().map(|(f, _, i)| (*f, *i)).collect();
            vec![
                ("onoise_spectrum".to_string(), onoise),
                ("inoise_spectrum".to_string(), inoise),
            ]
        }
    }
}

/// Node-voltage magnitudes of one AC row.
fn ac_magnitudes(
    results: &SimulationResults,
    row: &[(usize, num::Complex<Numeric>)],
) -> Vec<(String, Numeric)> {
    row.iter()
        .filter_map(|(idx, c)| {
            let var = results.variables.get(*idx)?;
            (var.unit() == Unit::Volt).then(|| (var.name().to_string(), c.norm()))
        })
        .collect()
}

/// Placeholder for the model name in the probe circuits.
const MODEL_PLACEHOLDER: &str = "{model}";

/// Vendor model file: library, model name, registry family and the
/// parameters that must land in the registry.
const VENDOR_MODELS: [(&str, &str, ModelType, &str, &[&str]); 3] = [
    (
        "1n4148.lib",
        "1N4148",
        ModelType::Diode,
        "V1 1 0 0.7\nR1 1 2 1k\nD1 2 0 {model}\n",
        &[
            "is", "rs", "n", "cjo", "m", "tt", "vj", "bv", "ibv", "eg", "xti",
        ],
    ),
    (
        "bc546.lib",
        "BC546B",
        ModelType::Npn,
        "VCC 3 0 12\nRC 3 4 1k\nRB 2 1 10k\nVB 1 0 0.8\nQ1 4 2 0 {model}\n",
        &[
            "is", "bf", "nf", "vaf", "ikf", "ise", "ne", "br", "nr", "var", "ikr", "isc", "nc",
            "rb", "irb", "rbm", "re", "rc", "cje", "vje", "mje", "tf", "xtf", "vtf", "itf", "ptf",
            "cjc", "vjc", "mjc", "xcjc", "tr", "cjs", "vjs", "mjs", "xtb", "eg", "xti", "fc",
        ],
    ),
    (
        "2n7000.lib",
        "2N7000",
        ModelType::Nmos,
        "VDD 3 0 15\nVG 1 0 2\nRD 3 2 220\nM1 2 1 0 0 {model}\n",
        &[
            "level", "vto", "kp", "gamma", "phi", "lambda", "tox", "nsub", "uo", "l", "w", "ld",
            "is", "n", "cbd", "pb", "mj", "cgso", "cgdo", "fc",
        ],
    ),
];

/// Parameters the resolvers copy into the device options (the applied set),
/// per vendor model. Everything else in a vendor file is stored in the bag
/// but ignored - reported, not fixed (docs/todo.md, model parity).
fn applied_params(model: &str) -> &'static str {
    match model {
        "1N4148" => "is n bv ibv cjo vj m tt eg xti ikf isr nr kf af tnom",
        "BC546B" => {
            "is bf nf br nr vaf var ikf ikr ise isc ne nc rb irb rbm re rc cje cjc vje vjc mje mjc tf tr fc xcjc cjs vjs mjs xtf vtf itf ptf eg xti xtb"
        }
        "2N7000" => {
            "vto kp lambda level l w gamma phi tox cgso cgdo cgbo cbd cbs pb mj is nsub uo ld theta delta rds xti eg tnom"
        }
        other => panic!("unknown vendor model {other}"),
    }
}

/// Spot-check values (key, expected) per vendor model, so a changed or
/// truncated library file is caught at parse level.
fn vendor_values(model: &str) -> Vec<(&'static str, Numeric)> {
    match model {
        "1N4148" => vec![("is", 2.52e-9), ("n", 1.752), ("rs", 0.568), ("cjo", 4e-12)],
        "BC546B" => vec![
            ("is", 1.822e-14),
            ("bf", 230.0),
            ("vaf", 105.0),
            ("rb", 250.0),
            ("xcjc", 0.28),
            ("xtb", 1.5),
        ],
        "2N7000" => vec![
            ("vto", 1.6),
            ("kp", 0.13),
            ("tox", 34e-9),
            ("nsub", 5.77e15),
        ],
        other => panic!("unknown vendor model {other}"),
    }
}

/// Vendor Model File Load Test
///
/// **Given** the vendor model libraries in `netlists/vendors/`
/// **When** a minimal probe deck includes each library and simulates
/// **Then** the model lands in the registry with the expected family and
/// all of the vendor's key parameters, and the OP solves.
///
/// Parameters outside Splice's applied set are printed as model gaps,
/// not fixed (docs/todo.md).
///
/// **Characterization**
/// - Registry-level check: key parameters present; vendor values are not
///   asserted numerically (the reference test pins the behaviour).
///
/// Tags: [contract,models]
#[test]
fn test_vendor_model_files_load() {
    VENDOR_MODELS.iter().for_each(check_vendor_model);
}

/// Load one vendor library through a probe deck and check registry,
/// vendor values and the applied-vs-stored report.
fn check_vendor_model(
    (lib, model, family, circuit, keys): &(&str, &str, ModelType, &str, &[&str]),
) {
    let deck = format!(
        ".include {lib}\n* probe\n{}\n.op\n.end\n",
        circuit.replace(MODEL_PLACEHOLDER, model)
    );
    let simulation = parse_probe(&format!("probe-{lib}"), &deck);
    let model_name: &str = model;
    let model_params = simulation
        .models
        .get(model_name)
        .unwrap_or_else(|| panic!("{lib}: model {model} not in registry"));
    assert_eq!(model_params.model_type, *family, "{lib}: wrong model type");
    keys.iter().for_each(|key| {
        assert!(
            model_params.params.contains_key(*key),
            "{lib}: vendor parameter {key} missing from the registry"
        );
    });
    // Spot-check vendor values so the file really is the vendor model.
    vendor_values(model).iter().for_each(|(key, expected)| {
        let actual = model_params
            .params
            .get(*key)
            .unwrap_or_else(|| panic!("{lib}: parameter {key} missing"));
        assert!(
            (actual - expected).abs() <= expected.abs().max(1.0) * 1e-9,
            "{lib}: {key} = {actual}, expected vendor value {expected}"
        );
    });
    let results = SimulationResults::try_from(simulation)
        .unwrap_or_else(|e| panic!("{lib}: probe deck failed to simulate: {e}"));
    assert!(!results.results.is_empty(), "{lib}: no OP results");
    // Report, do not fix: vendor parameters Splice stores but ignores.
    let applied: Vec<&str> = applied_params(model).split_whitespace().collect();
    let ignored: Vec<&str> = keys
        .iter()
        .filter(|key| !applied.contains(&**key))
        .copied()
        .collect();
    if !ignored.is_empty() {
        println!("{model}: stored but not applied: {}", ignored.join(" "));
    }
}

/// Vendor Deck ngspice Reference Test
///
/// **Given** the committed ngspice references in `vendors/references/`
/// **When** every vendor deck is simulated in-process
/// **Then** every node matches the reference within
/// `atol + rtol*max(|a|,|b|)`, and every node carrying a
/// `known_deviation` bound stays within it.
///
/// The references were generated once against ngspice via
/// `scripts/vendor_ngspice_reference.py`; a node exceeding its recorded
/// bound is a regression beyond the documented model gap, not a fix.
///
/// **Characterization**
/// - Golden-file comparison, runs without ngspice (CI-safe).
/// - Known deviations pin today's gaps (RS for 1N4148, RB/RE/RC for
///   BC546B, LEVEL=3 region handling for 2N7000) and must not grow.
///
/// Tags: [regression,models,needs-oracle]
#[test]
fn test_vendor_decks_match_ngspice_references() {
    const DECKS: [&str; 13] = [
        "diode_1n4148",
        "diode_1n4148_tran",
        "diode_ikf",
        "diode_rs",
        "bjt_bc546",
        "bjt_cjs_ac",
        "bjt_cjs_op",
        "bjt_cjs_tran",
        "bjt_ptf_tran",
        "bjt_quasisat_op",
        "bjt_xcjc_ac",
        "mos_2n7000",
        "mos_2n7000_tran",
    ];
    DECKS.iter().for_each(|deck| compare_deck_references(deck));
}

/// True when `path` is `references/<deck>__<analysis>.ref`.
fn is_deck_reference(path: &Path, deck: &str) -> bool {
    path.extension().is_some_and(|ext| ext == "ref")
        && path
            .file_stem()
            .is_some_and(|stem| stem.to_string_lossy().starts_with(&format!("{deck}__")))
}

/// Simulate one deck and compare it against every `deck__analysis.ref`.
fn compare_deck_references(deck: &str) {
    let results = SimulationResults::try_from(parse_deck(&format!("{deck}.cir")))
        .unwrap_or_else(|e| panic!("{deck}.cir failed to simulate: {e}"));
    let mut reference_files: Vec<PathBuf> = std::fs::read_dir(reference_dir())
        .expect("references folder")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| is_deck_reference(path, deck))
        .collect();
    reference_files.sort();
    assert!(
        !reference_files.is_empty(),
        "{deck}: no reference files found"
    );
    let analyses: Vec<String> = reference_files
        .iter()
        .map(|path| analysis_of(deck, path))
        .collect();
    let checks = reference_files.iter().zip(analyses.iter());
    checks.for_each(|(path, analysis)| {
        let name = path
            .file_name()
            .expect("file name")
            .to_string_lossy()
            .to_string();
        let reference = parse_reference(&name);
        let sim = results
            .results
            .iter()
            .find(|sim| sim_is(sim, analysis))
            .unwrap_or_else(|| panic!("{name}: deck has no {analysis} result"));
        compare_analysis(deck, analysis, &reference, &results, sim);
    });
}

/// The analysis kind encoded in a reference file name (`deck__<kind>.ref`).
fn analysis_of(deck: &str, path: &Path) -> String {
    path.file_stem()
        .expect("file stem")
        .to_string_lossy()
        .strip_prefix(deck)
        .expect("prefix checked")
        .strip_prefix("__")
        .expect("separator checked")
        .to_string()
}

/// True when the result is the analysis kind of the reference file.
fn sim_is(sim: &Sim, analysis: &str) -> bool {
    matches!(
        (sim, analysis),
        (Sim::Op(_), "op") | (Sim::Dc(_), "dc") | (Sim::Tran(_), "tran") | (Sim::Ac(_), "ac")
    )
}

/// Compare one analysis against its reference; panics with a per-node
/// report when a node exceeds tolerance without a recorded bound or
/// exceeds its recorded bound.
fn compare_analysis(
    deck: &str,
    analysis: &str,
    reference: &Reference,
    results: &SimulationResults,
    sim: &Sim,
) {
    let label = format!("{deck} [{analysis}]");
    let mut failures = Vec::new();
    analysis_series(results, sim)
        .iter()
        .for_each(|(node, series)| {
            report_node(&label, analysis, reference, node, series, &mut failures);
        });
    assert!(failures.is_empty(), "{label}: {}", failures.join("; "));
}

/// Compare one node and file the outcome: a failure message, or a
/// within-bound log line for recorded deviations.
fn report_node(
    label: &str,
    analysis: &str,
    reference: &Reference,
    node: &str,
    series: &[(Numeric, Numeric)],
    failures: &mut Vec<String>,
) {
    match compare_node(analysis, reference, node, series) {
        Some(message) => failures.push(message),
        None if reference.deviation_bound(node).is_some() => {
            println!("{label}: {node} within its recorded deviation bound")
        }
        None => {}
    }
}

/// One node vs its reference series: `None` when it passes (within the
/// tolerance or its recorded deviation bound), the failure text otherwise.
fn compare_node(
    analysis: &str,
    reference: &Reference,
    node: &str,
    series: &[(Numeric, Numeric)],
) -> Option<String> {
    let ref_series = reference.series();
    let (_, ref_points) = ref_series.iter().find(|(n, _)| n == node)?;
    let points = series.iter().map(|(x, actual)| {
        let golden = golden_at(analysis, ref_points, *x);
        (golden, *actual, (actual - golden).abs())
    });
    let worst = points.clone().map(|(_, _, diff)| diff).fold(0.0, f64::max);
    let failed_points = points
        .filter(|(golden, actual, diff)| *diff > RTOL.mul_add(golden.abs().max(*actual), ATOL))
        .count();
    match reference.deviation_bound(node) {
        Some(bound) if worst > bound => Some(format!(
            "{node}: worst {worst:.6e} exceeds recorded bound {bound:.6e} - a gap grew"
        )),
        Some(_) => None,
        None if failed_points > 0 => Some(format!(
            "{node}: {failed_points} points outside tolerance (worst {worst:.6e})"
        )),
        None => None,
    }
}

/// ngspice Default Verification
///
/// **Given** the ngspice model defaults probed with `showmod` (ngspice 45)
/// **When** the built-in `*Options::default()` are compared
/// **Then** every parameter equals the ngspice default or its recorded
/// deviation - deliberate Splice defaults documented here, never silently
/// changed.
///
/// **Characterization**
/// - Pure default-value check with a closed deviation list; adding an
///   unexplained deviation fails, removing one tightens the list.
///
/// Tags: [contract,models]
#[test]
fn test_defaults_match_ngspice() {
    let mut failures: Vec<String> = Vec::new();
    let mut check = |name: &str, expected: Numeric, actual: Numeric| {
        if (expected - actual).abs() > expected.abs().max(actual.abs()).mul_add(1e-12, 1e-15) {
            failures.push(format!("{name}: {actual} != ngspice default {expected}"));
        }
    };

    // Diode (showmod: is 1e-14, n 1, rs 0, cjo 0, vj 1, m 0.5, tt 0,
    // eg 1.11, xti 3, ikf 0). Recorded Splice deviation: vj 0.8 V
    // (ngspice 1.0 V). cjo/tt default to 0 (reactive-free when unstated).
    let diode = crate::models::diode::DiodeOptions::default();
    check("diode.is", 1e-14, diode.is);
    check("diode.n", 1.0, diode.n);
    check("diode.m", 0.5, diode.m);
    check("diode.eg", 1.11, diode.eg);
    check("diode.xti", 3.0, diode.xti);
    check("diode.cjo", 0.0, diode.cjo);
    check("diode.vj (deviation)", 0.8, diode.vj);
    check("diode.tt", 0.0, diode.tt);
    assert!(diode.rs.is_none(), "diode.rs must default to open");
    assert!(diode.bv.is_none(), "diode.bv must default to none");
    assert!(diode.ibv.is_none(), "diode.ibv must default to none");
    assert!(diode.ikf.is_none(), "diode.ikf must default to none");

    // BJT0 (showmod: is 1e-16, bf 100, nf 1, br 1, nr 1, ne 1.5, nc 2,
    // vje/vjc 0.75, mje/mjc 0.33, vjs 0.75, eg 1.11, xti 3; vaf/var/mjs 0
    // and every resistance/capacitance 0). Deviations: vaf/var 100 V,
    // mjs 0.5.
    let bjt = crate::models::bjt::Bjt0Options::default();
    check("bjt.is", 1e-16, bjt.is);
    check("bjt.beta", 100.0, bjt.beta);
    check("bjt.n", 1.0, bjt.n);
    check("bjt.br", 1.0, bjt.br);
    check("bjt.nr", 1.0, bjt.nr);
    check("bjt.ne", 1.5, bjt.ne);
    check("bjt.nc", 2.0, bjt.nc);
    check("bjt.vje", 0.75, bjt.vje);
    check("bjt.vjc", 0.75, bjt.vjc);
    check("bjt.mje", 0.33, bjt.mje);
    check("bjt.mjc", 0.33, bjt.mjc);
    check("bjt.vjs", 0.75, bjt.vjs);
    check("bjt.eg", 1.11, bjt.eg);
    check("bjt.xti", 3.0, bjt.xti);
    check("bjt.vaf (deviation)", 100.0, bjt.early_voltage);
    check("bjt.var (deviation)", 100.0, bjt.var);
    check("bjt.mjs (deviation)", 0.5, bjt.mjs);
    [
        ("bjt.ikf", bjt.ikf),
        ("bjt.ikr", bjt.ikr),
        ("bjt.rb", bjt.rb),
        ("bjt.re", bjt.re),
        ("bjt.rc", bjt.rc),
        ("bjt.cje", bjt.cje),
        ("bjt.cjc", bjt.cjc),
        ("bjt.tf", bjt.tf),
        ("bjt.tr", bjt.tr),
        ("bjt.cjs", bjt.cjs),
    ]
    .iter()
    .for_each(|(name, value)| assert!(value.is_none(), "{name} must default to none"));

    // Bjt1 / Gummel-Poon (same showmod defaults as BJT0). Aligned
    // 2026-12-29: is 1e-16 and vaf/var infinite (ngspice's 0 = off), so a
    // GP-neutral instance evaluates the reduced EM form exactly. The mje/
    // mjc 0.33-vs-0.333 deviation is shared with BJT0.
    let gp = crate::models::bjt::Bjt1Options::default();
    check("bjt1.is", 1e-16, gp.is);
    check("bjt1.beta", 100.0, gp.beta);
    check("bjt1.n", 1.0, gp.n);
    check("bjt1.br", 1.0, gp.br);
    check("bjt1.nr", 1.0, gp.nr);
    check("bjt1.ne", 1.5, gp.ne);
    check("bjt1.nc", 2.0, gp.nc);
    check("bjt1.vje", 0.75, gp.vje);
    check("bjt1.vjc", 0.75, gp.vjc);
    check("bjt1.mje", 0.33, gp.mje);
    check("bjt1.mjc", 0.33, gp.mjc);
    assert!(
        gp.va.is_infinite() && gp.var.is_infinite(),
        "bjt1.va/var must default to infinite (ngspice VAF/VAR 0 = off)"
    );
    [
        ("bjt1.ikf", gp.ikf),
        ("bjt1.ikr", gp.ikr),
        ("bjt1.ise", gp.ise),
        ("bjt1.isc", gp.isc),
        ("bjt1.cje", gp.cje),
        ("bjt1.cjc", gp.cjc),
        ("bjt1.tf", gp.tf),
    ]
    .iter()
    .for_each(|(name, value)| assert!(value.is_none(), "{name} must default to none"));

    // MOS0 LEVEL 1 (showmod: vto 0, kp 2e-5, gamma 0, phi 0.6, lambda 0,
    // pb 0.8, mj 0.5, is 1e-14, everything else 0/none). Deviations:
    // vto 0.43 V, kp 118e-6, phi 0.7; is None (bulk junction off).
    let mos = crate::models::mosfet::Mos0Options::default();
    check("mos.level", 1.0, mos.level);
    check("mos.vt0 (deviation)", 0.43, mos.vt0);
    check("mos.kp (deviation)", 118e-6, mos.kp);
    check("mos.phi (deviation)", 0.7, mos.phi);
    check("mos.pb", 0.8, mos.pb);
    check("mos.mj", 0.5, mos.mj);
    check("mos.l", 100e-6, mos.length);
    check("mos.w", 100e-6, mos.width);
    [
        ("mos.lambda", mos.lambda),
        ("mos.gamma", mos.gamma),
        ("mos.tox", mos.tox),
        ("mos.cgso", mos.cgso),
        ("mos.cgdo", mos.cgdo),
        ("mos.cgbo", mos.cgbo),
        ("mos.cbd", mos.cbd),
        ("mos.cbs", mos.cbs),
        ("mos.is", mos.is),
        ("mos.nsub", mos.nsub),
        ("mos.uo", mos.uo),
        ("mos.ld", mos.ld),
    ]
    .iter()
    .for_each(|(name, value)| assert!(value.is_none(), "{name} must default to none"));

    // JFET NJF (showmod: vto -2, beta 1e-4, lambda 0, is 1e-14, cgs 0,
    // cgd 0, fc 0.5). Deviation: pb 0.8 V vs ngspice 1.0 V.
    let jfet = crate::models::jfet::JfetOptions::default();
    check("jfet.vto", -2.0, jfet.vto);
    check("jfet.beta", 1e-4, jfet.beta);
    check("jfet.lambda", 0.0, jfet.lambda);
    check("jfet.is", 1e-14, jfet.is);
    check("jfet.n", 1.0, jfet.n);
    check("jfet.cgs", 0.0, jfet.cgs);
    check("jfet.cgd", 0.0, jfet.cgd);
    check("jfet.fc", 0.5, jfet.fc);
    check("jfet.pb (deviation)", 0.8, jfet.pb);

    assert!(
        failures.is_empty(),
        "model defaults diverge from ngspice: {}",
        failures.join("; ")
    );
}

/// Model Parameter Boundary Test
///
/// **Given** boundary values of every applied model parameter (extremes,
/// zeros, very large values)
/// **When** a minimal biased circuit is simulated for each
/// **Then** the simulation never panics and either produces finite
/// results or a clean error.
///
/// Errors are printed, not fixed - a boundary deck that errors today is
/// a surfaced problem for docs/todo.md.
///
/// **Characterization**
/// - No-panic + finite-or-clean-error contract over a parameter grid.
///
/// Tags: [contract,models]
#[test]
fn test_model_parameter_boundaries() {
    const CIRCUITS: [(&str, &str); 4] = [
        ("D", "V1 1 0 0.7\nR1 1 2 1k\nD1 2 0 DM\n"),
        (
            "NPN",
            "VCC 3 0 12\nRC 3 4 1k\nRB 2 1 10k\nVB 1 0 0.8\nQ1 4 2 0 DM\n",
        ),
        ("NMOS", "VDD 3 0 15\nVG 1 0 2\nRD 3 2 220\nM1 2 1 0 0 DM\n"),
        ("NJF", "VDD 3 0 15\nVG 1 0 0\nRD 3 2 1k\nJ1 2 1 0 DM\n"),
    ];
    let decks: Vec<(String, &str, String)> = CIRCUITS
        .iter()
        .flat_map(|(family, circuit)| boundary_decks(family, circuit))
        .collect();
    assert!(decks.len() >= 40, "boundary grid unexpectedly small");
    let errors: Vec<String> = decks
        .iter()
        .filter_map(|(name, family, deck)| run_boundary(name, family, deck))
        .collect();
    // Surfaced, not fixed: report clean errors as today's state.
    if !errors.is_empty() {
        println!("boundary decks with clean errors ({}):", errors.len());
        errors.iter().for_each(|error| println!("  {error}"));
    }
}

/// Boundary parameter grids per device family.
const DIODE_PARAMS: [&str; 18] = [
    "IS=1e-20",
    "IS=1e-3",
    "N=0.5",
    "N=10",
    "RS=0",
    "RS=1e6",
    "CJO=0",
    "CJO=1e-9",
    "M=0",
    "M=0.9",
    "VJ=0.1",
    "VJ=1.5",
    "TT=0",
    "TT=1m",
    "BV=1",
    "BV=1000",
    "IBV=1e-12",
    "IBV=1",
];
const BJT_PARAMS: [&str; 19] = [
    "BF=1", "BF=1000", "BR=0.01", "NF=0.5", "NF=2", "VAF=1", "VAF=1000", "IKF=1u", "IKF=1", "RC=0",
    "RE=0", "CJE=0", "CJC=0", "TF=0", "TR=0", "NE=1", "NE=10", "NC=1", "NC=10",
];
const MOS_PARAMS: [&str; 21] = [
    "VTO=0", "VTO=5", "KP=1e-9", "KP=1", "LAMBDA=0", "LAMBDA=1", "GAMMA=0", "GAMMA=2", "PHI=0.1",
    "PHI=1.5", "TOX=1e-9", "CBD=0", "CBS=0", "CGSO=0", "CGDO=0", "PB=0.1", "PB=2", "MJ=0.1",
    "MJ=0.9", "L=1u", "IS=1e-18",
];
const JFET_PARAMS: [&str; 7] = [
    "VTO=-10",
    "VTO=0",
    "BETA=1e-8",
    "BETA=1e-2",
    "LAMBDA=0.1",
    "CGS=1n",
    "CGD=1n",
];

/// All boundary decks of one device family.
fn boundary_decks<'a>(family: &'a str, circuit: &str) -> Vec<(String, &'a str, String)> {
    let parameters: &[&str] = match family {
        "D" => &DIODE_PARAMS,
        "NPN" => &BJT_PARAMS,
        "NMOS" => &MOS_PARAMS,
        _ => &JFET_PARAMS,
    };
    parameters
        .iter()
        .map(|parameter| {
            let deck = format!(
                "* boundary probe\n{circuit}\n.model DM {family} ({parameter})\n.op\n.end\n"
            );
            (format!("boundary-{family}-{parameter}"), family, deck)
        })
        .collect()
}

/// Simulate one boundary deck: `None` when it passes (finite results),
/// the clean error text otherwise.
fn run_boundary(name: &str, family: &str, deck: &str) -> Option<String> {
    let simulation = parse_probe(name, deck);
    match SimulationResults::try_from(simulation) {
        Ok(results) => {
            let label = format!("{family} {name}");
            results
                .results
                .iter()
                .for_each(|sim| assert_finite(&label, sim));
            None
        }
        Err(error) => Some(format!("{family} {name}: {error}")),
    }
}

/// Every numeric value of one result must be finite.
fn assert_finite(label: &str, sim: &Sim) {
    let values: Vec<Numeric> = match sim {
        Sim::Op(row) => row.iter().map(|(_, v)| *v).collect(),
        Sim::Dc(dc) => dc
            .steps
            .iter()
            .flat_map(|step| step.iter().map(|(_, v)| *v))
            .collect(),
        Sim::Tran(points) => points
            .iter()
            .flat_map(|(_, row)| row.iter().map(|(_, v)| *v))
            .collect(),
        Sim::Ac(bode) => bode
            .iter()
            .flat_map(|(_, row)| row.iter().flat_map(|(_, c)| [c.re, c.im]))
            .collect(),
        Sim::Noise(noise) => noise
            .points
            .iter()
            .flat_map(|(f, onoise, inoise)| [*f, *onoise, *inoise])
            .collect(),
    };
    assert!(
        values.iter().all(|v| v.is_finite()),
        "{label}: non-finite result values"
    );
}
