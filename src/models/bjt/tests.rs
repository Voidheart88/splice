use super::bjt0::BJTACParams;
use super::bjt1::Bjt1Options;
use super::*;
use crate::models::{Pairs, Triples, Unit, Variable};
use crate::spot::Numeric;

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
    assert_eq!(bjt.base().unwrap().idx(), 0);
    assert_eq!(bjt.collector().unwrap().idx(), 1);
    assert_eq!(bjt.emitter().unwrap().idx(), 2);
    // default options
    let opts = bjt.options();
    assert_eq!(opts.is, 1e-16);
    assert_eq!(opts.n, 1.0);
    assert_eq!(opts.beta, 100.0);
}

/// [Bjt1Bundle] Verify BJT1 delegates to BJT0
///
/// **Given** a BJT1 with custom options (is=2e-14, n=2.0, beta=150.0)
/// **When** the BJT1 bundle is created and inner properties are accessed
/// **Then** the options, name, and terminal indices are correctly delegated
#[test]
fn test_bjt1_delegates_to_bjt0() {
    // Given: a BJT1 with custom options (is=2e-14, n=2.0, beta=150.0, va=100.0)
    let opts = Bjt1Options {
        is: 2e-14,
        n: 2.0,
        beta: 150.0,
        va: 100.0,
    };
    let bjt1 = Bjt1Bundle::new(
        Arc::from("BJT1".to_string()),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        Some(opts.clone()),
    );

    // Then: the options, name, and terminal indices are correctly delegated
    // inner should have matching options
    let inner_opts = bjt1.inner().options();
    assert_eq!(inner_opts.is, opts.is);
    assert_eq!(inner_opts.n, opts.n);
    assert_eq!(inner_opts.beta, opts.beta);
    // name forwards
    assert_eq!(*bjt1.name(), *"BJT1");
    // indices forward
    assert_eq!(bjt1.b_idx().unwrap(), 0);
    assert_eq!(bjt1.c_idx().unwrap(), 1);
    assert_eq!(bjt1.e_idx().unwrap(), 2);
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

/// [Bjt1Bundle] Verify BJT1 triples match BJT0 triples mutation coverage
///
/// **Given** a BJT1 and its inner BJT0 with identical configuration
/// **When** triples are generated for both at zero bias
/// **Then** the triples matrices are identical
///
/// **Mutation coverage**
/// - `src/models/bjt/bjt0.rs` — `Bjt0Bundle::triples`
///   (kills literal substitutions; tests triples generation equivalence)
#[test]
fn test_bjt1_triples_matches_bjt0() {
    // Given: a BJT1 and its inner BJT0 with identical configuration
    let opts = Bjt1Options {
        is: 1e-14,
        n: 1.0,
        beta: 100.0,
        va: 100.0,
    };
    let bjt1 = Bjt1Bundle::new(
        Arc::from("BJT1".to_string()),
        Some(var("B", 0)),
        Some(var("C", 1)),
        Some(var("E", 2)),
        Some(opts),
    );

    // When: triples are generated for both at zero bias
    let triples1 = bjt1.triples(&[0.0, 0.0, 0.0]);
    let bjt0 = bjt1.inner();
    let triples0 = bjt0.triples(&[0.0, 0.0, 0.0]);

    // Then: the triples matrices are identical
    assert_eq!(triples1, triples0);
}

/// [Bjt0Bundle] Verify AC mode small-signal parameters computation
///
/// **Given** a BJT with known operating point (i_c=1mA, i_b=10uA)
/// **When** small_signal_params is called
/// **Then** gm, gpi, and go are computed correctly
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
    let params = bjt.small_signal_params(5.0, i_c, i_b);

    // Then: gm, gpi, and go are computed correctly
    // gm = i_c / VT = 1e-3 / 0.026 ≈ 38.46 mS
    // gpi = i_b / VT = 10e-6 / 0.026 ≈ 384.6 uS
    // go = i_c / VA = 1e-3 / 100 = 10 uS
    const VT: Numeric = 0.026;
    let expected_gm = i_c / VT;
    let expected_gpi = i_b / VT;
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

/// Expected junction conductance for a forward-biased junction
fn expected_g(v: Numeric, is: Numeric, n: Numeric) -> Numeric {
    let vt = n * crate::spot::UT;
    is * (v / vt).exp() / vt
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
/// - `src/models/bjt/bjt0.rs` - `BjtConductances::all`
///   (kills entry substitutions)
/// - `src/models/bjt/bjt0.rs` - `BjtConductances::ib_derivatives`
///   (kills `+`→`-`, `/`→`*` and unary substitutions)
/// - `src/models/bjt/bjt0.rs` - `BjtConductances::ic_derivatives`
///   (kills `+`→`-`, `*`→`+`, `/`→`*` and unary substitutions)
/// - `src/models/bjt/bjt0.rs` - `BjtConductances::ie_derivatives`
///   (kills `+`→`-`, `*`→`+`, `/`→`*` and unary substitutions)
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
    let vt = n * crate::spot::UT;

    let v_be = 0.5;
    let v_bc = 0.4;

    // Compute expected conductances from Ebers-Moll equations
    let gcc = is * Numeric::exp(v_be / vt) / vt;
    let gec = is * Numeric::exp(v_bc / vt) / vt;

    // When: the Jacobian is stamped
    let triples = bjt.triples(&[0.7, 0.3, 0.2]);

    // Then: every entry matches the derivative formulas
    // Ib = Icc/beta + Iec/br
    let ib_dvb = gcc / beta + gec / br;
    let ib_dvc = -gec / br;
    let ib_dve = -gcc / beta;
    // Ic = Icc - Iec*(1+1/br)
    let ic_dvb = gec.mul_add(-(1.0 + 1.0 / br), gcc);
    let ic_dvc = gec * (1.0 + 1.0 / br);
    let ic_dve = -gcc;
    // Ie = -Icc*(1+1/beta) + Iec
    let ie_dvb = gcc.mul_add(-(1.0 + 1.0 / beta), gec);
    let ie_dvc = -gec;
    let ie_dve = gcc * (1.0 + 1.0 / beta);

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
/// - `src/models/bjt/bjt0.rs` - `BjtConductances::first_second`
///   (kills entry substitutions)
/// - `src/models/bjt/bjt0.rs` - `BjtConductances::first_third`
///   (kills `+`→`-`, `*`→`+`, `/`→`*` and unary substitutions)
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
    let vt = n * crate::spot::UT;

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
        gec.mul_add(-(1.0 + 1.0 / br), gcc)
    ));
    assert!(approx(triple_at(&triples, 1, 1), gec * (1.0 + 1.0 / br)));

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
    let br = opts.br;
    let n = opts.n;
    let vt = n * crate::spot::UT;

    let v_be = 0.5; // Vb - Ve = 0.7 - 0.2

    // Compute expected conductance
    let gcc = is * Numeric::exp(v_be / vt) / vt;

    // When: stamped (emitter index 2, collector grounded -> v_be = 0.5)
    let triples = bjt_be.triples(&[0.7, 0.0, 0.2]);

    // Then: base/emitter block
    assert_eq!(triples.len(), 4);
    assert!(approx(triple_at(&triples, 0, 0), gcc / beta));
    assert!(approx(triple_at(&triples, 0, 2), -gcc / beta));
    assert!(approx(triple_at(&triples, 2, 0), -gcc * (1.0 + 1.0 / beta)));
    assert!(approx(triple_at(&triples, 2, 2), gcc * (1.0 + 1.0 / beta)));
}

/// [Bjt0Bundle] Degenerate terminal configurations stamp zeros or nothing
///
/// **Given** BJTs with only one terminal or none
/// **When** triples() is called
/// **Then** single terminals stamp a zero diagonal and no terminals stamp nothing
#[test]
fn test_bjt0_triples_degenerate_terminals() {
    // Given/When/Then: one terminal -> zero diagonal entry
    let one = Bjt0Bundle::new(Arc::from("Q1"), Some(var("B", 0)), None, None, None, None);
    assert_eq!(one.triples(&[0.7]).as_slice(), &[(0, 0, 0.0)]);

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
#[test]
fn test_bjt0_ac_mode_exact_stamps() {
    // Given: AC mode with distinct parameters
    let (gm, gpi, go) = (0.04, 0.001, 0.0001);
    let mut bjt = bjt_all();
    bjt.set_ac_mode(BJTACParams { gm, gpi, go });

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
    bjt_bc.set_ac_mode(BJTACParams { gm, gpi, go });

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
    bjt_be.set_ac_mode(BJTACParams { gm, gpi, go });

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
    let vt = n * crate::spot::UT;

    let v_be = 0.5;
    let v_bc = 0.4;

    // Compute expected currents and conductances from Ebers-Moll equations
    let e_be = Numeric::exp(v_be / vt);
    let e_bc = Numeric::exp(v_bc / vt);
    let i_be = is * (e_be - 1.0);
    let g_be = is * e_be / vt;
    let i_bc = is * (e_bc - 1.0);
    let g_bc = is * e_bc / vt;
    let i_ct = beta * i_be; // Forward transport current
    let i_et = br * i_bc; // Reverse transport current
    let g_m = beta * g_be;
    let g_mr = br * g_bc;

    // NR companion currents: Ieq = I - G*V, RHS contribution is -Ieq
    let ieq_be = i_be - g_be * v_be;
    let ieq_bc = i_bc - g_bc * v_bc;
    let ieq_ct = i_ct - g_m * v_be;
    let ieq_et = i_et - g_mr * v_bc;
    let b_be = -ieq_be;
    let b_bc = -ieq_bc;
    let b_ct = -ieq_ct;
    let b_et = -ieq_et;

    // When: the RHS is assembled
    let pairs = bjt.pairs(&[0.7, 0.3, 0.2]);

    // Then: terminal currents match (KCL with full Ebers-Moll: Ib = Icc/beta + Iec/br, etc.)
    assert!(approx(pair_at(&pairs, 0), b_be + b_bc));
    assert!(approx(pair_at(&pairs, 1), -b_bc - b_ct - b_et));
    assert!(approx(pair_at(&pairs, 2), -b_be + b_ct + b_et));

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
    let beta = opts.beta;
    let br = opts.br;
    let n = opts.n;
    let vt = n * crate::spot::UT;

    let v_be = 0.5; // Vb - Ve = 0.7 - 0.2

    // Compute expected values
    let e_be = Numeric::exp(v_be / vt);
    let i_be = is * (e_be - 1.0);
    let g_be = is * e_be / vt;
    let i_bc = is * (e_bc - 1.0);
    let g_bc = is * e_bc / vt;
    let i_ct = beta * i_be;
    let i_et = br * i_bc;
    let g_m = beta * g_be;
    let g_mr = br * g_bc;

    // NR companion currents
    let ieq_be = i_be - g_be * v_be;
    let ieq_bc = i_bc - g_bc * v_bc;
    let ieq_ct = i_ct - g_m * v_be;
    let ieq_et = i_et - g_mr * v_bc;
    let b_be = -ieq_be;
    let b_bc = -ieq_bc;
    let b_ct = -ieq_ct;
    let b_et = -ieq_et;

    // When: the RHS is assembled (emitter index 2, collector grounded)
    let pairs = bjt_be.pairs(&[0.7, 0.0, 0.2]);

    // Then: only the base/emitter companion currents appear
    assert!(approx(pair_at(&pairs, 0), b_be));
    assert!(approx(pair_at(&pairs, 2), -b_be));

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
    let params = bjt.small_signal_params(5.0, 1e-3, 1e-5);

    // Then: the fallback conductance is used
    assert_eq!(params.go, 1e-6);
}

/// [Bjt0Bundle] Triple indices for every terminal configuration
///
/// **Given** BJTs with every combination of connected terminals
/// **When** triple_idx() is called
/// **Then** the exact index list is returned (None when disconnected)
#[test]
fn test_bjt0_triple_idx_all_configurations() {
    // Given/When/Then: all terminals
    let all = bjt_all();
    assert_eq!(
        all.triple_idx().unwrap().to_vec(),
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
        bc.triple_idx().unwrap().to_vec(),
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
        be.triple_idx().unwrap().to_vec(),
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
    assert_eq!(ce.triple_idx().unwrap().to_vec(), vec![(1, 1), (2, 2)]);

    // Given/When/Then: single terminals
    let b = Bjt0Bundle::new(Arc::from("Q1"), Some(var("B", 0)), None, None, None, None);
    assert_eq!(b.triple_idx().unwrap().to_vec(), vec![(0, 0)]);
    let c = Bjt0Bundle::new(Arc::from("Q1"), None, Some(var("C", 1)), None, None, None);
    assert_eq!(c.triple_idx().unwrap().to_vec(), vec![(1, 1)]);
    let e = Bjt0Bundle::new(Arc::from("Q1"), None, None, Some(var("E", 2)), None, None);
    assert_eq!(e.triple_idx().unwrap().to_vec(), vec![(2, 2)]);

    // Given/When/Then: no terminals
    let none = Bjt0Bundle::new(Arc::from("Q1"), None, None, None, None, None);
    assert_eq!(none.triple_idx(), None);
}
