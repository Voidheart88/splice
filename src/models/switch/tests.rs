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

/// [Switch] Model parameters resolve from a SW model card
///
/// **Given** a switch with model name SW and a registry entry ron=0.5, roff=1e10, von=2, voff=0.5
/// **When** `resolve_model()` is called
/// **Then** the bundle carries the model's ron, roff, von and voff
///
/// **Characterization**
/// - Catches unresolved or mis-mapped model parameters; exact field
///   equality on all four resolved values.
///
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

/// [Switch] terminal indices are exact
///
/// **Given** a voltage-controlled switch on (0,1) controlled by (2,3) and a
/// current-controlled switch on (3,4)
/// **When** the index accessors are queried
/// **Then** every index is returned exactly
///
/// **Mutation coverage**
/// - `src/models/switch/mod.rs` - `SwBundle::n1_idx`, `SwBundle::n2_idx`,
///   `SwBundle::cn_idx`, `CswBundle::n1_idx`, `CswBundle::n2_idx`
///   (kills the `Some(0)`/`Some(1)`/`None` FnValue replacements)
///
/// **Characterization**
/// - Catches constant index substitutes; distinct non-zero indices.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_switch_terminal_indices_exact() {
    let sw = create_test_switch();
    assert_eq!(sw.n1_idx(), Some(0));
    assert_eq!(sw.n2_idx(), Some(1));
    assert_eq!(sw.cp_idx(), Some(2));
    assert_eq!(sw.cn_idx(), Some(3));

    // Distinct indices: the constant-substitute mutants return 0/1 here.
    let shifted = SwBundle::with_indices(
        Arc::from("S2"),
        Some(Variable::new(Arc::from("x"), Unit::Volt, 2)),
        Some(Variable::new(Arc::from("y"), Unit::Volt, 5)),
        None,
        None,
        None,
        SwitchOptions {
            on_resistance: 1.0,
            off_resistance: 1e12,
            vt: 1.0,
            vh: 0.5,
        },
    );
    assert_eq!(shifted.n1_idx(), Some(2));
    assert_eq!(shifted.n2_idx(), Some(5));

    let csw = CswBundle::with_indices(
        Arc::from("W1"),
        Some(Variable::new(Arc::from("a"), Unit::Volt, 3)),
        Some(Variable::new(Arc::from("b"), Unit::Volt, 4)),
        Some(Arc::from("V1")),
        None,
        SwitchOptions {
            on_resistance: 1.0,
            off_resistance: 1e12,
            vt: 1.0,
            vh: 0.5,
        },
    );
    assert_eq!(csw.n1_idx(), Some(3));
    assert_eq!(csw.n2_idx(), Some(4));
}

/// [Switch] the SPICE model names survive parsing
///
/// **Given** SPICE decks with a voltage- and a current-controlled switch
/// naming models SMOD and CMOD
/// **When** the decks are parsed
/// **Then** the switch elements carry those model names
///
/// **Mutation coverage**
/// - `src/models/switch/spice.rs` - `<impl ProcessSpiceElement for SwBundle>::process`,
///   `<impl ProcessSpiceElement for CswBundle>::process`
///   (kills the `!` deletions on the empty-model checks)
///
/// **Characterization**
/// - Catches dropped model names on both switch parse paths.
///
/// Tags: [regression,frontend,boundary]
#[test]
fn test_switch_spice_model_names_are_kept() {
    let simulation = crate::frontends::create_simulation_from_spice(
        "S1 1 2 3 4 SMOD\n.model SMOD SW (ron=1k roff=1meg)\n.op\n",
    )
    .expect("parse");
    assert_eq!(
        simulation.store.sws.model_names,
        vec![Some(Arc::from("SMOD"))]
    );

    let simulation = crate::frontends::create_simulation_from_spice(
        "v1 5 0 0\nW1 1 2 v1 CMOD\n.model CMOD CSW (ron=1k roff=1meg)\n.op\n",
    )
    .expect("parse");
    assert_eq!(
        simulation.store.csws.model_names,
        vec![Some(Arc::from("CMOD"))]
    );
}

/// [Switch] CSW model resolution applies the model card
///
/// **Given** a CSW with model name CMOD and a registry entry ron=0.5
/// **When** `resolve_model` is called
/// **Then** the bundle carries the model's on-resistance
///
/// **Mutation coverage**
/// - `src/models/switch/mod.rs` - `CswBundle::resolve_model`
///   (kills the `()` FnValue replacement)
///
/// **Characterization**
/// - Catches a no-op CSW model resolution; exact on-resistance.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_csw_model_resolution() {
    use crate::frontends::spice::{ModelParams, ModelType};
    use std::collections::HashMap;

    let mut csw = CswBundle::with_indices(
        Arc::from("W1"),
        None,
        None,
        Some(Arc::from("V1")),
        Some(Arc::from("CMOD")),
        SwitchOptions {
            on_resistance: 1.0,
            off_resistance: 1e12,
            vt: 1.0,
            vh: 0.5,
        },
    );
    let mut models = HashMap::new();
    let mut params = HashMap::new();
    params.insert("ron".to_string(), 0.5);
    models.insert(
        "CMOD".to_string(),
        ModelParams {
            model_type: ModelType::Csw,
            params,
        },
    );
    csw.resolve_model(&models);
    assert_eq!(csw.options.on_resistance, 0.5);
}
