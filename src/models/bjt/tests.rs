use super::bjt0::BJTACParams;
use super::bjt1::Bjt1Options;
use super::*;
use crate::models::{Unit, Variable};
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
        None,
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
            None,
        )
    };

    // When: the Early voltage is large (no base-charge modulation) - the
    // ngspice-aligned default (infinite Early voltage)
    let no_early = make(Bjt1Options::default());
    let (i_no_early, _, _) = no_early.terminal_model(&bias, &bias, UT);

    // Then: the Early effect increases the collector current
    let with_early = make(Bjt1Options {
        va: 100.0,
        var: 100.0,
        ..Default::default()
    });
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
        None,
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
        None,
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
        None,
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

/// [Bjt0Bundle] Verify AC mode toggling
///
/// **Given** a BJT in AC mode with known small-signal parameters
/// **When** set_ac_mode and clear_ac_mode are called
/// **Then** is_in_ac_mode reports the AC mode state
///
/// **Characterization**
/// - Checks the AC-mode toggle on and off.
///
/// Tags: [contract,models]
#[test]
fn test_bjt0_ac_mode_toggle() {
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

    // Then: the bundle reports AC mode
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
        None,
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
