// Kill tests for frontend-spice survivors.
use crate::frontends::spice::*;

#[test]
fn test_basic_parsing() {
    let spice_code = "V1 0 1 5";
    let simulation = SpiceFrontend::parse_spice_code(spice_code);
    assert!(simulation.is_ok());
}

/// Kill test for BinaryOperator mutant: the PNP model-type keyword must
/// parse as `Pnp` (mutant flips the keyword comparison).
#[test]
fn test_pnp_model_parsing() {
    let simulation =
        SpiceFrontend::parse_spice_code("* TITLE\n.model Q1 PNP (IS=1e-15)").expect("parse");
    assert_eq!(
        simulation.models["Q1"].model_type,
        ModelType::Pnp,
        "PNP model type keyword must survive parsing"
    );
}

/// Kill test for UnaryOperator mutant: the NMOS model-type keyword must
/// parse as `Nmos` (mutant negates the keyword handling).
#[test]
fn test_nmos_model_parsing() {
    let simulation =
        SpiceFrontend::parse_spice_code("* TITLE\n.model M1 NMOS (KP=2e-5)").expect("parse");
    assert_eq!(
        simulation.models["M1"].model_type,
        ModelType::Nmos,
        "NMOS model type keyword must survive parsing"
    );
}

/// Kill test for MatchArm mutant: a diode element line referencing a model
/// must parse into an element (mutant drops the diode match arm).
#[test]
fn test_diode_circuit_parsing() {
    let spice_code = "* TITLE\nD1 0 1 DMOD\n.model DMOD D (IS=1e-14)";
    let simulation = SpiceFrontend::parse_spice_code(spice_code).expect("parse");
    assert!(
        !simulation.elements.is_empty(),
        "diode element must be created"
    );
    assert_eq!(simulation.models["DMOD"].model_type, ModelType::Diode);
}

/// Kill test for FnValue mutant: a capacitor value with an SI suffix must
/// parse (mutant breaks the value function handling).
#[test]
fn test_capacitor_circuit_parsing() {
    let simulation = SpiceFrontend::parse_spice_code("C1 0 1 1u").expect("parse");
    assert!(
        !simulation.elements.is_empty(),
        "capacitor element must be created"
    );
}
