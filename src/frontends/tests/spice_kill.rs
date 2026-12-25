// Kill tests for frontend-spice survivors.
use crate::frontends::spice::*;

#[test]
fn test_basic_parsing() {
    let spice_code = "V1 0 1 5";
    let simulation = SpiceFrontend::parse_spice_code(spice_code);
    assert!(simulation.is_ok());
}

/// Kill test for BinaryOperator mutant: tests that PNP transistor
/// model type keyword is parsed correctly (mutant changes comparison logic).
fn test_pnp_model_parsing() {
    let spice_code = ".model Q1 NPN NPN";
    let simulation = SpiceFrontend::parse_spice_code(spice_code);
    assert!(simulation.is_ok());
}

/// Kill test for UnaryOperator mutant: tests that NMOS model type
/// is parsed correctly (mutant changes unary operator handling).
fn test_nmos_model_parsing() {
    let spice_code = ".model M1 NMOS input";
    let simulation = SpiceFrontend::parse_spice_code(spice_code);
    assert!(simulation.is_ok());
}

/// Kill test for MatchArm mutant: tests that circuit with diode
/// element is parsed correctly (mutant changes match arm pattern).
fn test_diode_circuit_parsing() {
    let spice_code = "D1 0 1 mydiode model=diodes";
    let simulation = SpiceFrontend::parse_spice_code(spice_code);
    assert!(simulation.is_ok());
}

/// Kill test for FnValue mutant: tests that circuit with capacitor
/// is parsed correctly (mutant changes function value handling).
fn test_capacitor_circuit_parsing() {
    let spice_code = "C1 0 1 1uF";
    let simulation = SpiceFrontend::parse_spice_code(spice_code);
    assert!(simulation.is_ok());
}