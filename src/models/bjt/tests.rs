use super::bjt0::BJTACParams;
use super::bjt1::Bjt1Options;
use super::*;
use crate::models::{Pairs, Triples, Unit, Variable};
use crate::spot::Numeric;
use crate::spot::UT;

use std::sync::Arc;

fn var(name: &str, idx: usize) -> Variable {
    Variable::new(Arc::from(name.to_string()), Unit::Volt, idx)
}

/// [Bjt0Bundle] Create a BJT and verify its properties mutation coverage
///
/// **Given** a BJT with name "BJT0", three terminals (base, collector, emitter), and no custom options
/// **When** the BJT bundle is created
/// **Then** the name, terminal indices, and default options are correct
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt0.rs` — `Bjt0Bundle::new`
///   (kills literal substitutions; tests constructor return paths)
///
/// **Characterization**
/// - Constructor: name, terminal indices and default options.
///
/// Tags: [contract,models]
#[test]
fn test_bjt0_new_and_properties() {
    // Given: a BJT with name "BJT0", three terminals (base, collector, emitter), and no custom options
    let bjt = Bjt0Bundle::new(
        Arc::from("BJT0".to_string()),
        Some(var("Base", 0)),
        Some(var("Collector", 1)),
        Some(var("Emitter", 2)),
        None,
        None,
    );

    // Then: the name, terminal indices, and default options are correct
    assert_eq!(*bjt.name(), *"BJT0");
    assert_eq!(bjt.base().expect("base").idx(), 0);
    assert_eq!(bjt.collector().expect("collector").idx(), 1);
    assert_eq!(bjt.emitter().expect("emitter").idx(), 2);
    // default options
    let opts = bjt.options();
    assert_eq!(opts.is, 1e-16);
    assert_eq!(opts.n, 1.0);
    assert_eq!(opts.beta, 100.0);
}

/// [Bjt1Bundle] Basic bundle properties
///
/// **Given** a BJT1 with custom options
/// **When** the bundle is created and its properties are accessed
/// **Then** the options, name, and terminal indices are returned
///
/// **Characterization**
/// - Custom options, name and terminal indices are all read back.
///
/// Tags: [contract,models]
#[test]
fn test_bjt1_basic_properties() {
    // Given: a BJT1 with custom options
    let opts = Bjt1Options {
        is: 2e-14,
        n: 2.0,
        beta: 150.0,
        va: 100.0,
        ..Default::default()
    };
    let bjt1 = Bjt1Bundle::new(
        Arc::from("BJT1".to_string()),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        Some(opts.clone()),
    );

    // Then: the options, name, and terminal indices are accessible
    let model_opts = bjt1.options();
    assert_eq!(model_opts.is, opts.is);
    assert_eq!(model_opts.n, opts.n);
    assert_eq!(model_opts.beta, opts.beta);
    assert_eq!(*bjt1.name(), *"BJT1");
    assert_eq!(bjt1.b_idx().expect("terminal index"), 0);
    assert_eq!(bjt1.c_idx().expect("terminal index"), 1);
    assert_eq!(bjt1.e_idx().expect("terminal index"), 2);
}

/// [Bjt0Bundle] Verify triples structure for a BJT
///
/// **Given** a BJT with three terminals (base, collector, emitter)
/// **When** the triples matrix is generated for a 3-terminal device
/// **Then** it contains 9 entries (full 3x3 Jacobian)
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt0.rs` — `Bjt0Bundle::triples`
///   (kills literal substitutions; tests triples generation paths)
///
/// **Characterization**
/// - Only counts the 9 Jacobian entries; a wrong 9-entry stamp passes.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_bjt0_triples_structure() {
    // Given: a BJT with three terminals (base, collector, emitter)
    let bjt = Bjt0Bundle::new(
        Arc::from("BJT0".to_string()),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        None,
        None,
    );

    // When: the triples matrix is generated for a 3-terminal device
    let triples = bjt.triples(&[0.0, 0.0, 0.0]);

    // Then: it contains 9 entries (full 3x3 Jacobian)
    assert_eq!(triples.len(), 9);
}

/// [Bjt1Bundle] Gummel-Poon base-charge effects
///
/// **Given** a BJT1 at a forward-active bias
/// **When** the Early voltage or the knee current is varied
/// **Then** the collector current follows the base-charge modulation
/// (larger with Early effect, smaller in high injection)
///
/// **Characterization**
/// - Comparative physics: Early raises Ic, IKF lowers it, ISE raises Ib, and KCL sums to zero.
///
/// Tags: [invariant,models,numerical]
#[test]
fn test_bjt1_base_charge_effects() {
    // Given: a BJT1 at forward-active bias (v_be = 0.6V, v_bc = -4.4V)
    let bias = [0.6, 5.0, 0.0];
    let make = |opts: Bjt1Options| {
        Bjt1Bundle::new(
            Arc::from("Q1".to_string()),
            Some(var("B", 0)),
            Some(var("C", 1)),
            Some(var("E", 2)),
            Some(opts),
        )
    };

    // When: the Early voltage is large (no base-charge modulation)
    let no_early = make(Bjt1Options {
        va: 1e9,
        var: 1e9,
        ..Default::default()
    });
    let (i_no_early, _, _) = no_early.terminal_model(&bias, &bias, UT);

    // Then: the Early effect increases the collector current
    let with_early = make(Bjt1Options::default());
    let (i_with_early, _, _) = with_early.terminal_model(&bias, &bias, UT);
    assert!(
        i_with_early[1] > i_no_early[1],
        "Early effect should raise Ic: {} vs {}",
        i_with_early[1],
        i_no_early[1]
    );

    // Then: high-injection roll-off lowers the collector current
    let high_injection = make(Bjt1Options {
        ikf: Some(1e-3),
        ..Default::default()
    });
    let (i_high_inj, _, _) =
        high_injection.terminal_model(&[0.75, 5.0, 0.0], &[0.75, 5.0, 0.0], UT);
    let (i_low_inj, _, _) =
        make(Bjt1Options::default()).terminal_model(&[0.75, 5.0, 0.0], &[0.75, 5.0, 0.0], UT);
    assert!(
        i_high_inj[1] < i_low_inj[1],
        "IKF roll-off should lower Ic: {} vs {}",
        i_high_inj[1],
        i_low_inj[1]
    );

    // Then: leakage current increases the base current
    let with_leakage = make(Bjt1Options {
        ise: Some(1e-12),
        ..Default::default()
    });
    let (i_leak, _, _) = with_leakage.terminal_model(&bias, &bias, UT);
    assert!(
        i_leak[0] > i_with_early[0],
        "ISE leakage should raise Ib: {} vs {}",
        i_leak[0],
        i_with_early[0]
    );

    // Then: KCL holds for the terminal currents
    let sum = i_with_early.iter().sum::<Numeric>();
    assert!(
        sum.abs() < 1e-12,
        "terminal currents should sum to zero: {sum}"
    );
}

/// [Bjt1Bundle] Jacobian matches numerical differentiation
///
/// **Given** a BJT1 at a typical bias point
/// **When** the analytic Jacobian is compared with central differences
/// **Then** every entry agrees within tolerance
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt1.rs` - `terminal_model`
///   (kills mutants in the Gummel-Poon derivative chain)
///
/// **Characterization**
/// - Strong oracle: analytic Gummel-Poon Jacobian vs central differences.
///
/// Tags: [invariant,models,numerical]
#[test]
fn test_bjt1_jacobian_matches_numeric_derivative() {
    // Given: a BJT1 at a typical bias point
    let bjt1 = Bjt1Bundle::new(
        Arc::from("Q1".to_string()),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        Some(Bjt1Options {
            ikf: Some(1e-3),
            ise: Some(1e-13),
            ..Default::default()
        }),
    );
    let x = [0.65, 0.3, 0.0];
    let (_, jac, _) = bjt1.terminal_model(&x, &x, UT);

    // When: central differences are computed for every terminal
    let h = 1e-6;
    let numeric: [[Numeric; 3]; 3] = std::array::from_fn(|row| {
        std::array::from_fn(|col| {
            let mut plus = x;
            let mut minus = x;
            plus[col] += h;
            minus[col] -= h;
            (bjt1.terminal_model(&plus, &plus, UT).0[row]
                - bjt1.terminal_model(&minus, &minus, UT).0[row])
                / (2.0 * h)
        })
    });

    // Then: every analytic entry agrees with the numeric one
    jac.iter()
        .zip(numeric.iter())
        .enumerate()
        .flat_map(|(row, (analytic_row, numeric_row))| {
            analytic_row
                .iter()
                .zip(numeric_row.iter())
                .enumerate()
                .map(move |(col, (analytic, numeric))| (row, col, *analytic, *numeric))
        })
        .for_each(|(row, col, analytic, numeric)| {
            assert_jacobian_entry(row, col, analytic, numeric);
        });
}

/// Asserts one Jacobian entry against its numeric derivative.
fn assert_jacobian_entry(row: usize, col: usize, analytic: Numeric, numeric: Numeric) {
    let scale = numeric.abs().max(1e-12);
    assert!(
        (analytic - numeric).abs() / scale < 1e-4,
        "J[{row}][{col}]: analytic {analytic} vs numeric {numeric}"
    );
}

/// [Bjt1Bundle] PNP polarity mirrors NPN
///
/// **Given** an NPN and a PNP BJT1 with identical parameters
/// **When** both are evaluated at opposite base voltages
/// **Then** the terminal currents have equal magnitude and opposite sign
///
/// **Characterization**
/// - NPN/PNP symmetry: equal magnitude, opposite sign at mirrored bias.
///
/// Tags: [invariant,models,numerical]
#[test]
fn test_bjt1_pnp_polarity() {
    let npn = Bjt1Bundle::new(
        Arc::from("QN".to_string()),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        Some(Bjt1Options::default()),
    );
    let pnp = Bjt1Bundle::new(
        Arc::from("QP".to_string()),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        Some(Bjt1Options {
            transistor_type: TransistorType::Pnp,
            ..Default::default()
        }),
    );

    let (i_npn, _, _) = npn.terminal_model(&[0.6, 0.0, 0.0], &[0.6, 0.0, 0.0], UT);
    let (i_pnp, _, _) = pnp.terminal_model(&[-0.6, 0.0, 0.0], &[-0.6, 0.0, 0.0], UT);

    i_npn.iter().zip(i_pnp.iter()).for_each(|(npn_i, pnp_i)| {
        assert!(
            (npn_i + pnp_i).abs() < npn_i.abs() * 1e-9,
            "PNP should mirror NPN: {npn_i} vs {pnp_i}"
        );
    });
}

/// [Bjt0Bundle] Verify AC mode small-signal parameters computation
///
/// **Given** a BJT with known operating point (i_c=1mA, i_b=10uA)
/// **When** small_signal_params is called
/// **Then** gm, gpi, and go are computed correctly
///
/// **Characterization**
/// - gm/gpi/go against ic/UT, ib/UT and ic/VA; VA is the production default 100.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_bjt0_small_signal_params() {
    // Given: a BJT with known operating point
    let bjt = Bjt0Bundle::new(
        Arc::from("BJT0".to_string()),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        None,
        None,
    );

    // When: small_signal_params is called with i_c=1mA, i_b=10uA
    let i_c = 1e-3;
    let i_b = 10e-6;
    let params = bjt.small_signal_params(5.0, i_c, i_b, UT);

    // Then: gm, gpi, and go are computed correctly
    // gm = i_c / UT ≈ 39.6 mS
    // gpi = i_b / UT ≈ 396 uS
    // go = i_c / VA = 1e-3 / 100 = 10 uS
    let expected_gm = i_c / UT;
    let expected_gpi = i_b / UT;
    let expected_go = i_c / 100.0; // default early_voltage

    assert!((params.gm - expected_gm).abs() < 1e-6);
    assert!((params.gpi - expected_gpi).abs() < 1e-9);
    assert!((params.go - expected_go).abs() < 1e-9);
}

/// [Bjt0Bundle] Verify AC mode triples
///
/// **Given** a BJT in AC mode with known small-signal parameters
/// **When** triples is called
/// **Then** the hybrid-π model triples are returned
///
/// **Characterization**
/// - Counts 12 AC entries and checks the AC-mode toggle; values are not asserted.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_bjt0_ac_mode_triples() {
    // Given: a BJT in AC mode
    let mut bjt = Bjt0Bundle::new(
        Arc::from("BJT0".to_string()),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        None,
        None,
    );

    let ac_params = BJTACParams {
        gm: 0.04,   // 40 mS
        gpi: 0.001, // 1 mS
        go: 0.0001, // 0.1 mS
        ..BJTACParams::default()
    };
    bjt.set_ac_mode(ac_params);

    // When: triples is called
    let triples = bjt.triples(&[0.0, 0.0, 0.0]);

    // Then: the hybrid-π model triples are returned (12 entries for full 3-terminal AC model)
    // Base-emitter: 4 entries (symmetric conductance)
    // Collector-emitter: 4 entries (symmetric conductance)
    // VCCS: 4 entries
    assert_eq!(triples.len(), 12);
    assert!(bjt.is_in_ac_mode());

    // Clear AC mode and verify
    bjt.clear_ac_mode();
    assert!(!bjt.is_in_ac_mode());
}

/// [Bjt0Bundle] Verify AC mode is not active by default
///
/// **Given** a newly created BJT
/// **When** is_in_ac_mode is called
/// **Then** it returns false
///
/// **Characterization**
/// - AC mode is off for a freshly created BJT.
///
/// Tags: [contract,models]
#[test]
fn test_bjt0_default_not_ac_mode() {
    // Given: a newly created BJT
    let bjt = Bjt0Bundle::new(
        Arc::from("BJT0".to_string()),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        None,
        None,
    );

    // When: is_in_ac_mode is called
    // Then: it returns false
    assert!(!bjt.is_in_ac_mode());
}

// ============================================================================
// Exact-value tests for the Ebers-Moll Jacobian and hybrid-pi stamps
// ============================================================================

/// Relative-tolerance comparison for floating point stamp entries
fn approx(a: Numeric, b: Numeric) -> bool {
    (a - b).abs() <= 1e-12 * b.abs().max(1.0)
}

/// Sum of all values stamped at (row, col) - stamps may contain duplicates
fn triple_at(triples: &Triples<Numeric, 16>, row: usize, col: usize) -> Numeric {
    let matches: Vec<_> = triples
        .as_slice()
        .iter()
        .filter(|(r, c, _)| *r == row && *c == col)
        .map(|(_, _, v)| *v)
        .collect();
    assert!(!matches.is_empty(), "no triple at ({row}, {col})");
    matches.iter().sum()
}

/// Find the value stamped at pair index
fn pair_at(pairs: &Pairs<Numeric, 3>, idx: usize) -> Numeric {
    pairs
        .as_slice()
        .iter()
        .find(|(i, _)| *i == idx)
        .map(|(_, v)| *v)
        .unwrap_or_else(|| panic!("no pair at {idx}"))
}

/// A 3-terminal BJT with default options
fn bjt_all() -> Bjt0Bundle {
    Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        None,
        None,
    )
}

/// [Bjt0Bundle] Exact Ebers-Moll Jacobian for all terminals
///
/// **Given** a 3-terminal BJT and bias [0.7, 0.3, 0.2]
/// **When** triples() is called
/// **Then** every Jacobian entry equals the Ebers-Moll derivative
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt0.rs` - `BjtCompanion::new`
///   (kills entry, sign and factor substitutions in the 3x3 Jacobian)
///
/// **Characterization**
/// - Exact Ebers-Moll Jacobian entries against hand-derived derivatives.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_bjt0_triples_exact_all_terminals() {
    // Given: 3-terminal BJT at [0.7, 0.3, 0.2] -> v_be = 0.5, v_bc = 0.4
    let bjt = bjt_all();

    // Extract actual parameters from BJT (self-verifying)
    let opts = bjt.options();
    let is = opts.is;
    let beta = opts.beta;
    let br = opts.br;
    let n = opts.n;
    let vt = n * UT;

    let v_be = 0.5;
    let v_bc = 0.4;

    // Compute expected conductances from Ebers-Moll equations
    let gcc = is * Numeric::exp(v_be / vt) / vt;
    let gec = is * Numeric::exp(v_bc / vt) / vt;

    // When: the Jacobian is stamped
    let triples = bjt.triples(&[0.7, 0.3, 0.2]);

    // Then: every entry matches the derivative formulas
    // Ib = Icc/beta + Ibc/br
    let ib_dvb = gcc / beta + gec / br;
    let ib_dvc = -gec / br;
    let ib_dve = -gcc / beta;
    // Ic = Icc - Ibc*(1+1/br)
    let ic_dvb = (-(br + 1.0) / br).mul_add(gec, gcc);
    let ic_dvc = (br + 1.0) / br * gec;
    let ic_dve = -gcc;
    // Ie = -Icc*(1+1/beta) + Ibc
    let ie_dvb = (-(beta + 1.0) / beta).mul_add(gcc, gec);
    let ie_dvc = -gec;
    let ie_dve = (beta + 1.0) / beta * gcc;

    assert_eq!(triples.len(), 9);
    assert!(approx(triple_at(&triples, 0, 0), ib_dvb));
    assert!(approx(triple_at(&triples, 0, 1), ib_dvc));
    assert!(approx(triple_at(&triples, 0, 2), ib_dve));
    assert!(approx(triple_at(&triples, 1, 0), ic_dvb));
    assert!(approx(triple_at(&triples, 1, 1), ic_dvc));
    assert!(approx(triple_at(&triples, 1, 2), ic_dve));
    assert!(approx(triple_at(&triples, 2, 0), ie_dvb));
    assert!(approx(triple_at(&triples, 2, 1), ie_dvc));
    assert!(approx(triple_at(&triples, 2, 2), ie_dve));
}

/// [Bjt0Bundle] Exact Jacobian with one terminal grounded
///
/// **Given** a BJT with only base and collector, or only base and emitter
/// **When** triples() is called
/// **Then** the reduced Jacobian blocks match the derivatives
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt0.rs` - `BjtCompanion::new`
///   (kills entry, sign and factor substitutions in the reduced blocks)
///
/// **Characterization**
/// - Reduced 3x3 blocks with grounded terminals checked against the same formulas.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_bjt0_triples_exact_grounded_terminals() {
    // Given: BJT with base+collector (emitter grounded)
    let bjt_bc = Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(var("B", 0)),
        Some(var("C", 1)),
        None,
        None,
        None,
    );

    // Extract actual parameters from BJT (self-verifying)
    let opts = bjt_bc.options();
    let is = opts.is;
    let beta = opts.beta;
    let br = opts.br;
    let n = opts.n;
    let vt = n * UT;

    let v_be = 0.7; // Vb - Ve (Ve=0)
    let v_bc = 0.4; // Vb - Vc

    // Compute expected conductances from Ebers-Moll equations
    let gcc = is * Numeric::exp(v_be / vt) / vt;
    let gec = is * Numeric::exp(v_bc / vt) / vt;

    // When: stamped
    let triples = bjt_bc.triples(&[0.7, 0.3]);

    // Then: base/collector block
    assert_eq!(triples.len(), 4);
    assert!(approx(triple_at(&triples, 0, 0), gcc / beta + gec / br));
    assert!(approx(triple_at(&triples, 0, 1), -gec / br));
    assert!(approx(
        triple_at(&triples, 1, 0),
        (-(br + 1.0) / br).mul_add(gec, gcc)
    ));
    assert!(approx(triple_at(&triples, 1, 1), (br + 1.0) / br * gec));

    // Given: BJT with base+emitter (collector grounded)
    let bjt_be = Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(var("B", 0)),
        None,
        Some(var("E", 2)),
        None,
        None,
    );

    // Extract parameters (same as above)
    let opts = bjt_be.options();
    let is = opts.is;
    let beta = opts.beta;
    let n = opts.n;
    let vt = n * UT;

    let v_be = 0.5; // Vb - Ve = 0.7 - 0.2
    let v_bc = 0.7; // Vb - Vc (collector grounded)

    // Compute expected conductances
    let gcc = is * Numeric::exp(v_be / vt) / vt;
    let gec = is * Numeric::exp(v_bc / vt) / vt;

    // When: stamped (emitter index 2, collector grounded -> v_be = 0.5)
    let triples = bjt_be.triples(&[0.7, 0.0, 0.2]);

    // Then: base/emitter block
    assert_eq!(triples.len(), 4);
    assert!(approx(triple_at(&triples, 0, 0), gcc / beta + gec / br));
    assert!(approx(triple_at(&triples, 0, 2), -gcc / beta));
    assert!(approx(
        triple_at(&triples, 2, 0),
        (-(beta + 1.0) / beta).mul_add(gcc, gec)
    ));
    assert!(approx(triple_at(&triples, 2, 2), (beta + 1.0) / beta * gcc));
}

/// [Bjt0Bundle] Degenerate terminal configurations stamp zeros or nothing
///
/// **Given** BJTs with only one terminal or none
/// **When** triples() is called
/// **Then** single terminals stamp a zero diagonal and no terminals stamp nothing
///
/// **Characterization**
/// - Degenerate cases: single terminal gives a summed diagonal, no terminals gives empty.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_bjt0_triples_degenerate_terminals() {
    // Given: a BJT with only the base terminal
    let one = Bjt0Bundle::new(Arc::from("Q1"), Some(var("B", 0)), None, None, None, None);
    let opts = one.options();
    let vt = opts.n * UT;
    // Both junctions sit at Vb - 0 = 0.7 V.
    let g = opts.is * Numeric::exp(0.7 / vt) / vt;

    // When: triples() is called
    let triples = one.triples(&[0.7]);

    // Then: one diagonal entry with the summed junction conductances
    assert_eq!(triples.len(), 1);
    assert!(approx(
        triple_at(&triples, 0, 0),
        g / opts.beta + g / opts.br
    ));

    // Given/When/Then: no terminals -> empty stamp
    let none = Bjt0Bundle::new(Arc::from("Q1"), None, None, None, None, None);
    assert!(none.triples(&[]).as_slice().is_empty());
}

/// [Bjt0Bundle] Exact hybrid-pi AC stamps
///
/// **Given** a BJT in AC mode with gm=0.04, gpi=0.001, go=0.0001
/// **When** triples() is called for every terminal configuration
/// **Then** every stamp entry matches the hybrid-pi model
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt0.rs` - `AcConductances::all`
///   (kills entry and sign substitutions)
/// - `src/models/bjt/bjt0.rs` - `AcConductances::first_second`
///   (kills entry substitutions)
/// - `src/models/bjt/bjt0.rs` - `AcConductances::first_third`
///   (kills entry and sign substitutions)
/// - `src/models/bjt/bjt0.rs` - `Bjt0Bundle::ac_triples`
///   (kills match-arm substitutions for partial terminals)
///
/// **Characterization**
/// - Exact hybrid-pi AC stamps for full, base-collector and base-emitter configurations.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_bjt0_ac_mode_exact_stamps() {
    // Given: AC mode with distinct parameters
    let (gm, gpi, go) = (0.04, 0.001, 0.0001);
    let mut bjt = bjt_all();
    bjt.set_ac_mode(BJTACParams {
        gm,
        gpi,
        go,
        ..BJTACParams::default()
    });

    // When: stamped with all terminals
    let triples = bjt.triples(&[]);

    // Then: the full hybrid-pi matrix
    assert_eq!(triples.len(), 12);
    assert!(approx(triple_at(&triples, 0, 0), gpi));
    assert!(approx(triple_at(&triples, 2, 2), gpi + go + gm));
    assert!(approx(triple_at(&triples, 0, 2), -gpi));
    assert!(approx(triple_at(&triples, 2, 0), -gpi - gm));
    assert!(approx(triple_at(&triples, 1, 1), go));
    assert!(approx(triple_at(&triples, 1, 2), -(go + gm)));
    assert!(approx(triple_at(&triples, 2, 1), -go));
    assert!(approx(triple_at(&triples, 1, 0), gm));

    // Given: AC mode with base+collector only
    let mut bjt_bc = Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(var("B", 0)),
        Some(var("C", 1)),
        None,
        None,
        None,
    );
    bjt_bc.set_ac_mode(BJTACParams {
        gm,
        gpi,
        go,
        ..BJTACParams::default()
    });

    // Then: the reduced block
    let triples = bjt_bc.triples(&[]);
    assert_eq!(triples.len(), 3);
    assert!(approx(triple_at(&triples, 0, 0), gpi));
    assert!(approx(triple_at(&triples, 1, 1), go));
    assert!(approx(triple_at(&triples, 1, 0), gm));

    // Given: AC mode with base+emitter only
    let mut bjt_be = Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(var("B", 0)),
        None,
        Some(var("E", 2)),
        None,
        None,
    );
    bjt_be.set_ac_mode(BJTACParams {
        gm,
        gpi,
        go,
        ..BJTACParams::default()
    });

    // Then: the base/emitter block
    let triples = bjt_be.triples(&[]);
    assert_eq!(triples.len(), 4);
    assert!(approx(triple_at(&triples, 0, 0), gpi));
    assert!(approx(triple_at(&triples, 2, 2), gpi));
    assert!(approx(triple_at(&triples, 0, 2), -gpi));
    assert!(approx(triple_at(&triples, 2, 0), -gpi));
}

/// [Bjt0Bundle] Exact Newton-Raphson RHS pairs
///
/// **Given** a 3-terminal BJT and bias [0.7, 0.3, 0.2]
/// **When** pairs() is called
/// **Then** every RHS entry equals the companion-current formula
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt0.rs` - `Bjt0Bundle::pairs`
///   (kills `+`→`-`, `*`→`+`, and unary substitutions in the NR currents)
///
/// **Characterization**
/// - Exact NR companion RHS entries for the full device plus reduced and empty cases.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_bjt0_pairs_exact_all_terminals() {
    // Given: 3-terminal BJT at [0.7, 0.3, 0.2]
    let bjt = bjt_all();

    // Extract actual parameters from BJT (self-verifying)
    let opts = bjt.options();
    let is = opts.is;
    let beta = opts.beta;
    let br = opts.br;
    let n = opts.n;
    let vt = n * UT;

    let v_be = 0.5;
    let v_bc = 0.4;

    // Compute expected currents and conductances from Ebers-Moll equations
    let e_be = Numeric::exp(v_be / vt);
    let e_bc = Numeric::exp(v_bc / vt);
    let i_be = is * (e_be - 1.0);
    let g_be = is * e_be / vt;
    let i_bc = is * (e_bc - 1.0);
    let g_bc = is * e_bc / vt;

    // Physical terminal currents (KCL-consistent)
    let i_b = i_be / beta + i_bc / br;
    let i_c = (-(br + 1.0) / br).mul_add(i_bc, i_be);
    let i_e = (-(beta + 1.0) / beta).mul_add(i_be, i_bc);

    // NR companion currents: Ieq = I - G·v, RHS contribution is -Ieq
    let base_pair = (g_be / beta).mul_add(v_be, (g_bc / br).mul_add(v_bc, -i_b));
    let coll_pair = g_be.mul_add(v_be, (-(br + 1.0) / br * g_bc).mul_add(v_bc, -i_c));
    let emit_pair = (-(beta + 1.0) / beta * g_be).mul_add(v_be, g_bc.mul_add(v_bc, -i_e));

    // When: the RHS is assembled
    let pairs = bjt.pairs(&[0.7, 0.3, 0.2]);

    // Then: terminal currents match the Ebers-Moll companion
    assert!(approx(pair_at(&pairs, 0), base_pair));
    assert!(approx(pair_at(&pairs, 1), coll_pair));
    assert!(approx(pair_at(&pairs, 2), emit_pair));

    // Given: BJT with base+emitter only
    let bjt_be = Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(var("B", 0)),
        None,
        Some(var("E", 2)),
        None,
        None,
    );

    // Extract parameters (same as above)
    let opts = bjt_be.options();
    let is = opts.is;
    let n = opts.n;
    let vt = n * UT;

    let v_be = 0.5; // Vb - Ve = 0.7 - 0.2
    let v_bc = 0.7; // Vb - Vc (collector grounded)

    // Compute expected values
    let e_be = Numeric::exp(v_be / vt);
    let i_be = is * (e_be - 1.0);
    let g_be = is * e_be / vt;
    let e_bc = Numeric::exp(v_bc / vt);
    let i_bc = is * (e_bc - 1.0);
    let g_bc = is * e_bc / vt;

    // Companion currents of the base and emitter terminals
    let base_pair =
        (g_be / beta).mul_add(v_be, (g_bc / br).mul_add(v_bc, -(i_be / beta + i_bc / br)));
    let emit_pair = (-(beta + 1.0) / beta * g_be).mul_add(
        v_be,
        g_bc.mul_add(v_bc, -((-(beta + 1.0) / beta).mul_add(i_be, i_bc))),
    );

    // When: the RHS is assembled (emitter index 2, collector grounded)
    let pairs = bjt_be.pairs(&[0.7, 0.0, 0.2]);

    // Then: the base/emitter companion currents include the B-C junction to ground
    assert!(approx(pair_at(&pairs, 0), base_pair));
    assert!(approx(pair_at(&pairs, 2), emit_pair));

    // Given: BJT with no terminals
    let none = Bjt0Bundle::new(Arc::from("Q1"), None, None, None, None, None);

    // Then: nothing is stamped
    assert!(none.pairs(&[]).as_slice().is_empty());
}

/// [Bjt0Bundle] Small-signal parameters with zero Early voltage
///
/// **Given** a BJT with Early voltage 0
/// **When** small_signal_params is called
/// **Then** the output conductance falls back to 1e-6
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt0.rs` - `Bjt0Bundle::small_signal_params`
///   (kills `>`→`>=` and the fallback substitution)
///
/// **Characterization**
/// - Early voltage 0 must fall back to go = 1e-6.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_bjt0_small_signal_params_zero_early_voltage() {
    // Given: Early voltage 0
    let bjt = Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        Some(Bjt0Options {
            early_voltage: 0.0,
            ..Bjt0Options::default()
        }),
        None,
    );

    // When: parameters are computed
    let params = bjt.small_signal_params(5.0, 1e-3, 1e-5, UT);

    // Then: the fallback conductance is used
    assert_eq!(params.go, 1e-6);
}

/// [Bjt0Bundle] Triple indices for every terminal configuration
///
/// **Given** BJTs with every combination of connected terminals
/// **When** stamp_indices() is called
/// **Then** the exact index list is returned (None when disconnected)
///
/// **Characterization**
/// - Exact stamp index lists for every terminal configuration, including None.
///
/// Tags: [contract,models]
#[test]
fn test_bjt0_stamp_indices_all_configurations() {
    // Given/When/Then: all terminals
    let all = bjt_all();
    assert_eq!(
        all.stamp_indices().expect("stamp_indices").to_vec(),
        vec![
            (0, 0),
            (2, 2),
            (0, 2),
            (2, 0),
            (0, 0),
            (1, 1),
            (0, 1),
            (1, 0),
            (1, 0),
            (0, 1),
            (1, 2),
            (2, 1)
        ]
    );

    // Given/When/Then: pairs of terminals
    let bc = Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(var("B", 0)),
        Some(var("C", 1)),
        None,
        None,
        None,
    );
    assert_eq!(
        bc.stamp_indices().expect("stamp_indices").to_vec(),
        vec![(0, 0), (1, 1), (0, 1), (1, 0)]
    );
    let be = Bjt0Bundle::new(
        Arc::from("Q1"),
        Some(var("B", 0)),
        None,
        Some(var("E", 2)),
        None,
        None,
    );
    assert_eq!(
        be.stamp_indices().expect("stamp_indices").to_vec(),
        vec![(0, 0), (2, 2), (0, 2), (2, 0)]
    );
    let ce = Bjt0Bundle::new(
        Arc::from("Q1"),
        None,
        Some(var("C", 1)),
        Some(var("E", 2)),
        None,
        None,
    );
    assert_eq!(
        ce.stamp_indices().expect("stamp_indices").to_vec(),
        vec![(1, 1), (2, 2)]
    );

    // Given/When/Then: single terminals
    let b = Bjt0Bundle::new(Arc::from("Q1"), Some(var("B", 0)), None, None, None, None);
    assert_eq!(
        b.stamp_indices().expect("stamp_indices").to_vec(),
        vec![(0, 0)]
    );
    let c = Bjt0Bundle::new(Arc::from("Q1"), None, Some(var("C", 1)), None, None, None);
    assert_eq!(
        c.stamp_indices().expect("stamp_indices").to_vec(),
        vec![(1, 1)]
    );
    let e = Bjt0Bundle::new(Arc::from("Q1"), None, None, Some(var("E", 2)), None, None);
    assert_eq!(
        e.stamp_indices().expect("stamp_indices").to_vec(),
        vec![(2, 2)]
    );

    // Given/When/Then: no terminals
    let none = Bjt0Bundle::new(Arc::from("Q1"), None, None, None, None, None);
    assert_eq!(none.stamp_indices(), None);
}

/// [Bjt0Bundle] AC reactive triples carry the junction susceptances
///
/// **Given** a BJT in AC mode with Cbe=2p and Cbc=1p
/// **When** `ac_reactive_triples()` is called at 100 Hz
/// **Then** the stamp holds jwC between base-emitter and base-collector
///
/// **Characterization**
/// - Exact jwC susceptance entries including the accumulated base diagonal.
///
/// Tags: [contract,models,numerical]
#[test]
fn test_bjt0_ac_susceptance_triples() {
    // Given: a BJT in AC mode with junction capacitances (B=0, C=1, E=2)
    let mut bjt = Bjt0Bundle::new(
        Arc::from("BJT0".to_string()),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        None,
        None,
    );
    bjt.set_ac_mode(BJTACParams {
        c_be: 2e-12,
        c_bc: 1e-12,
        ..BJTACParams::default()
    });

    // When: the reactive AC stamp is built
    let entries = bjt.ac_reactive_triples(100.0).as_slice().to_vec();

    // Then: each capacitance stamps its susceptance between the terminals
    // (the base diagonal accumulates both).
    let omega = 2.0 * crate::spot::NUMERIC_PI * 100.0;
    let c_be = num::Complex::new(0.0, omega * 2e-12);
    let c_bc = num::Complex::new(0.0, omega * 1e-12);
    assert!(
        entries.contains(&(0, 0, c_be + c_bc)),
        "base diagonal (Cbe + Cbc): {entries:?}"
    );
    assert!(
        entries.contains(&(2, 2, c_be)),
        "Cbe on the emitter: {entries:?}"
    );
    assert!(
        entries.contains(&(0, 2, -c_be)),
        "Cbe base-emitter: {entries:?}"
    );
    assert!(
        entries.contains(&(1, 1, c_bc)),
        "Cbc on the collector: {entries:?}"
    );
    assert!(
        entries.contains(&(0, 1, -c_bc)),
        "Cbc base-collector: {entries:?}"
    );
}

/// [Bjt0Bundle] pnjlim engages on a large forward base-emitter step
///
/// **Given** a BJT evaluated at V_BE = 0.9 V, once with the previous
/// iterate equal to it and once with a 0.5 V previous iterate
/// **When** the nonlinear stamps are produced
/// **Then** the limited evaluation differs from the unlimited one
///
/// **Characterization**
/// - pnjlim must change the Jacobian for a large step; only difference is checked.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_bjt0_pnjlim_engages() {
    // Given: a BJT and two references for the previous iterate
    let bjt = Bjt0Bundle::new(
        Arc::from("BJT0".to_string()),
        Some(var("Base", 0)),
        Some(var("Collector", 1)),
        Some(var("Emitter", 2)),
        None,
        None,
    );
    let x = [0.9, 0.0, 0.0];
    let previous = [0.5, 0.0, 0.0];
    let coeffs = crate::sim::integration::CompanionCoeffs::dc();

    // When: evaluated unlimited (previous == x) and limited (previous 0.5 V)
    let unlimited = bjt.nonlinear_stamps(&x, UT, &coeffs, &x);
    let limited = bjt.nonlinear_stamps(&x, UT, &coeffs, &previous);

    // Then: the limited Jacobian differs
    assert_ne!(unlimited.0.as_slice(), limited.0.as_slice());
}

/// [Bjt1Bundle] pnjlim engages on a large forward base-emitter step
///
/// **Given** a Gummel-Poon BJT evaluated at V_BE = 0.9 V, once with the
/// previous iterate equal to it and once with a 0.5 V previous iterate
/// **When** the terminal model is evaluated
/// **Then** the limited terminal currents differ from the unlimited ones
///
/// **Characterization**
/// - pnjlim must change the terminal currents for a large step; only difference is checked.
///
/// Tags: [invariant,models,boundary]
#[test]
fn test_bjt1_pnjlim_engages() {
    // Given: a BJT1 and two references for the previous iterate
    let bjt = Bjt1Bundle::new(
        Arc::from("BJT1".to_string()),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        Some(Bjt1Options::default()),
    );
    let x = [0.9, 0.0, 0.0];
    let previous = [0.5, 0.0, 0.0];

    // When: evaluated unlimited (previous == x) and limited (previous 0.5 V)
    let unlimited = bjt.terminal_model(&x, &x, UT);
    let limited = bjt.terminal_model(&x, &previous, UT);

    // Then: the limited terminal currents differ
    assert_ne!(unlimited.0, limited.0);
}

/// [SerdeBjt] processing creates the BJT with all terminals
///
/// **Given** a SerdeBjt0 with options and a SerdeBjt1 without
/// **When** both are processed into elements
/// **Then** the terminals are mapped in order and the BJT0 option values
/// are carried over
///
/// **Characterization**
/// - Coverage test for the BJT serde conversions; exact terminal indices
///   and mapped option fields.
#[test]
fn test_serde_bjt_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    use crate::models::Element;
    use crate::models::bjt::serde::{Bjt0OptionsSerde, SerdeBjt0, SerdeBjt1};
    use std::collections::HashMap;

    let serde_bjt0 = SerdeBjt0 {
        name: "Q1".to_string(),
        base: "b".to_string(),
        collector: "c".to_string(),
        emitter: "e".to_string(),
        options: Some(Bjt0OptionsSerde {
            is: 2e-14,
            n: 1.1,
            beta: 120.0,
            early_voltage: 90.0,
        }),
    };
    let mut variables = Vec::new();
    let mut var_map = HashMap::new();
    let element = serde_bjt0.process(&mut variables, &mut var_map);
    match element {
        Element::Bjt0(bjt) => {
            assert_eq!(bjt.b_idx(), Some(0));
            assert_eq!(bjt.c_idx(), Some(1));
            assert_eq!(bjt.e_idx(), Some(2));
            assert_eq!(bjt.options().is, 2e-14);
            assert_eq!(bjt.options().beta, 120.0);
            assert_eq!(bjt.options().early_voltage, 90.0);
        }
        other => panic!("expected bjt0, got {other:?}"),
    }
    assert_eq!(variables.len(), 3);

    let serde_bjt1 = SerdeBjt1 {
        name: "Q2".to_string(),
        base: "b".to_string(),
        collector: "c".to_string(),
        emitter: "e".to_string(),
        options: None,
    };
    let element = serde_bjt1.process(&mut variables, &mut var_map);
    match element {
        Element::Bjt1(bjt) => {
            assert_eq!(bjt.b_idx(), Some(0));
            assert_eq!(bjt.c_idx(), Some(1));
            assert_eq!(bjt.e_idx(), Some(2));
        }
        other => panic!("expected bjt1, got {other:?}"),
    }
}
