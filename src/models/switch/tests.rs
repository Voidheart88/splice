//! Switch model tests

use super::*;
use crate::models::{Unit, Variable};
use std::sync::Arc;

fn create_test_switch() -> SwBundle {
    let options = SwitchOptions {
        on_resistance: 1.0,
        off_resistance: 1e12,
        on_voltage: 1.0,
        off_voltage: 0.0,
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

#[test]
fn test_switch_on_state() {
    let sw = create_test_switch();
    let x_vec = vec![5.0, 0.0, 5.0, 0.0]; // Vn1=5, Vn2=0, Vcp=5, Vcn=0 (Vctrl=5V > Von)

    let pairs = sw.pairs(&x_vec);
    let pairs_slice = pairs.as_slice();

    // In ON state, should have low resistance (high conductance)
    let i = pairs_slice.iter().find(|(idx, _)| *idx == 0).map(|(_, i)| *i).unwrap_or(0.0);
    assert!(i.abs() > 1.0, "Switch should conduct in ON state (i={})", i);
}

#[test]
fn test_switch_off_state() {
    let sw = create_test_switch();
    let x_vec = vec![5.0, 0.0, 0.0, 0.0]; // Vn1=5, Vn2=0, Vcp=0, Vcn=0 (Vctrl=0V = Voff)

    let pairs = sw.pairs(&x_vec);
    let pairs_slice = pairs.as_slice();

    // In OFF state, should have very high resistance (low conductance)
    let i = pairs_slice.iter().find(|(idx, _)| *idx == 0).map(|(_, i)| *i).unwrap_or(0.0);
    assert!(i.abs() < 1e-9, "Switch should not conduct in OFF state (i={})", i);
}

#[test]
fn test_switch_conductances() {
    let sw = create_test_switch();
    let x_vec = vec![5.0, 0.0, 5.0, 0.0]; // ON state

    let triples = sw.triples(&x_vec);
    let triples_slice = triples.as_slice();

    // Should have conductance entries
    assert!(!triples_slice.is_empty(), "Should have conductance entries");

    // Check diagonal entries are positive
    for &(row, col, val) in triples_slice {
        if row == col {
            assert!(val >= 0.0, "Diagonal conductance should be non-negative");
        }
    }
}

#[test]
fn test_switch_model_resolution() {
    use crate::frontends::spice::ModelParams;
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
            model_type: "SW".to_string(),
            is: 1e-14,
            n: 1.0,
            extra: params,
        },
    );

    sw.resolve_model(&models);

    assert_eq!(sw.options.on_resistance, 0.5);
    assert_eq!(sw.options.off_resistance, 1e10);
    assert_eq!(sw.options.on_voltage, 2.0);
    assert_eq!(sw.options.off_voltage, 0.5);
}

#[test]
fn test_switch_smooth_transition() {
    let sw = create_test_switch();
    
    // Test intermediate control voltage
    let x_vec = vec![1.0, 0.0, 0.5, 0.0]; // Vctrl=0.5V (between Voff and Von)

    let triples = sw.triples(&x_vec);
    let triples_slice = triples.as_slice();

    // Should have intermediate conductance
    let g = triples_slice.iter().find(|(r, c, _)| *r == 0 && *c == 0).map(|(_, _, v)| *v).unwrap_or(0.0);
    assert!(g > 1e-12 && g < 1.0, "Should have intermediate conductance (g={})", g);
}
