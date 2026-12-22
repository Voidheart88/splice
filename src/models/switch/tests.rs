//! Switch model tests

use super::*;
use crate::models::{Unit, Variable};
use std::sync::Arc;

fn create_test_switch() -> SwBundle {
    let options = SwitchOptions {
        on_resistance: 1.0,
        off_resistance: 1e12,
        vt: 1.0,
        vh: 0.5,
    };

    SwBundle::with_indices(
        Arc::from("S1"),
        Some(Variable::new(Arc::from("n1"), Unit::Volt, 0)),
        Some(Variable::new(Arc::from("n2"), Unit::Volt, 1)),
        Some(Variable::new(Arc::from("cp"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("cn"), Unit::Volt, 3)),
        None,
        options,
    )
}

/// [Switch] ON state has low resistance
///
/// **Given** a voltage-controlled switch with Vctrl=5 V (above vt+vh)
/// **When** `triples()` is evaluated
/// **Then** the node conductance is high (> 0.5 S for RON=1 ohm)
///
/// **Characterization**
/// - Catches a stuck-open switch; the oracle is a physical bound
///   (g > 0.5 S for RON = 1), not the exact conductance.
/// Tags: [contract,switch,numerical]
#[test]
fn test_switch_on_state() {
    let sw = create_test_switch();
    let x_vec = vec![5.0, 0.0, 5.0, 0.0]; // Vn1=5, Vn2=0, Vcp=5, Vcn=0 (Vctrl=5V > vt+vh=1.5)

    let triples = sw.triples(&x_vec);
    let triples_slice = triples.as_slice();

    // In ON state, should have low resistance (high conductance ~1.0 S for RON=1Ω)
    let g = triples_slice
        .iter()
        .find(|(r, c, _)| *r == 0 && *c == 0)
        .map(|(_, _, v)| *v)
        .unwrap_or(0.0);
    assert!(
        g > 0.5,
        "Switch should have high conductance in ON state (g={})",
        g
    );
}

/// [Switch] OFF state has high resistance
///
/// **Given** a voltage-controlled switch with Vctrl=0 V (below vt-vh)
/// **When** `triples()` is evaluated
/// **Then** the node conductance is low (< 1e-9 S for ROFF=1e12 ohm)
///
/// **Characterization**
/// - Catches a stuck-closed switch; physical bound g < 1e-9 S.
/// Tags: [contract,switch,numerical]
#[test]
fn test_switch_off_state() {
    let sw = create_test_switch();
    let x_vec = vec![5.0, 0.0, 0.0, 0.0]; // Vn1=5, Vn2=0, Vcp=0, Vcn=0 (Vctrl=0V < vt-vh=0.5)

    let triples = sw.triples(&x_vec);
    let triples_slice = triples.as_slice();

    // In OFF state, should have very high resistance (low conductance ~1e-12 S for ROFF=1e12Ω)
    let g = triples_slice
        .iter()
        .find(|(r, c, _)| *r == 0 && *c == 0)
        .map(|(_, _, v)| *v)
        .unwrap_or(0.0);
    assert!(
        g < 1e-9,
        "Switch should have low conductance in OFF state (g={})",
        g
    );
}

/// [Switch] Conductance stamps are non-negative
///
/// **Given** a switch in the ON state
/// **When** `triples()` is evaluated
/// **Then** entries exist and every diagonal conductance is non-negative
///
/// **Characterization**
/// - Weak oracle: only non-negativity of diagonals - catches sign
///   errors, not wrong magnitudes.
/// Tags: [invariant,switch,boundary]
#[test]
fn test_switch_conductances() {
    let sw = create_test_switch();
    let x_vec = vec![5.0, 0.0, 5.0, 0.0]; // ON state

    let triples = sw.triples(&x_vec);
    let triples_slice = triples.as_slice();

    // Should have conductance entries
    assert!(!triples_slice.is_empty(), "Should have conductance entries");

    // Check diagonal entries are positive
    triples_slice
        .iter()
        .filter(|(row, col, _)| row == col)
        .for_each(|(_, _, val)| {
            assert!(*val >= 0.0, "Diagonal conductance should be non-negative");
        });
}

/// [Switch] Model parameters resolve from a SW model card
///
/// **Given** a switch with model name SW and a registry entry ron=0.5, roff=1e10, von=2, voff=0.5
/// **When** `resolve_model()` is called
/// **Then** the bundle carries the model's ron, roff, von and voff
///
/// **Characterization**
/// - Catches unresolved or mis-mapped model parameters; exact field
///   equality on all four resolved values.
/// Tags: [contract,switch,boundary]
#[test]
fn test_switch_model_resolution() {
    use crate::frontends::spice::{ModelParams, ModelType};
    use std::collections::HashMap;

    let mut sw = create_test_switch();
    sw.model_name = Some(Arc::from("SW"));

    let mut models = HashMap::new();
    let mut params = HashMap::new();
    params.insert("ron".to_string(), 0.5);
    params.insert("roff".to_string(), 1e10);
    params.insert("von".to_string(), 2.0);
    params.insert("voff".to_string(), 0.5);
    models.insert(
        "SW".to_string(),
        ModelParams {
            model_type: ModelType::Sw,
            params,
        },
    );

    sw.resolve_model(&models);

    assert_eq!(sw.options.on_resistance, 0.5);
    assert_eq!(sw.options.off_resistance, 1e10);
    assert_eq!(sw.options.vt, 2.0);
    assert_eq!(sw.options.vh, 0.5);
}

/// [Switch] Intermediate control voltage gives intermediate conductance
///
/// **Given** a switch with Vctrl=0.75 V inside the [0.5, 1.5] transition band
/// **When** `triples()` is evaluated
/// **Then** the conductance lies between goff and gon
///
/// **Characterization**
/// - Catches a hard on/off jump in the transition band; bounds-only
///   oracle, not the exact interpolation.
/// Tags: [invariant,switch,boundary]
#[test]
fn test_switch_smooth_transition() {
    let sw = create_test_switch();

    // Test intermediate control voltage
    // vt=1.0, vh=0.5, so transition region is [0.5, 1.5]
    // Vctrl=0.75V is in the middle of transition region
    let x_vec = vec![1.0, 0.0, 0.75, 0.0]; // Vctrl=0.75V

    let triples = sw.triples(&x_vec);
    let triples_slice = triples.as_slice();

    // Should have intermediate conductance (between goff=1e-12 and gon=1.0)
    let g = triples_slice
        .iter()
        .find(|(r, c, _)| *r == 0 && *c == 0)
        .map(|(_, _, v)| *v)
        .unwrap_or(0.0);
    assert!(
        g > 1e-12 && g < 1.0,
        "Should have intermediate conductance (g={})",
        g
    );
}
