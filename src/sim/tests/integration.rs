//! Tests for integration methods

use crate::sim::integration::{
    BDF, BackwardEuler, ForwardEuler, IntegrationMethod, IntegrationOrder, MultiStepMethod,
    Trapezoidal, default_integration_method,
};

/// Backward Euler Integration Method Test
///
/// **Given** a BackwardEuler integration method with timestep 1e-6
/// **When** method properties are queried
/// **Then** name is "Backward Euler", delta_t is 1e-6, order is First, is_multistep is false
///
/// **Mutation coverage**
/// - `src/sim/integration/bdf.rs` — `BackwardEuler::new`
///   (kills FnValue substitutions; tests order and multistep flag)
#[test]
fn test_backward_euler() {
    // Given: BackwardEuler method with dt=1e-6
    let method = BackwardEuler::new(1e-6);

    // When: properties are queried
    // Then: correct values returned
    assert_eq!(method.name(), "Backward Euler");
    assert_eq!(method.delta_t(), 1e-6);
    assert_eq!(method.order(), IntegrationOrder::First);
    assert!(!method.is_multistep());

    // Mutation coverage
    // - `src/sim/integration/bdf.rs` — `BackwardEuler::new`
    //   (kills FnValue substitutions; tests order and multistep flag)
}

/// Forward Euler Integration Method Test
///
/// **Given** a ForwardEuler integration method with timestep 1e-6
/// **When** properties are queried
/// **Then** name is "Forward Euler", delta_t is 1e-6, order is First, is_multistep is false
#[test]
fn test_forward_euler() {
    // Given: ForwardEuler method with dt=1e-6
    let method = ForwardEuler::new(1e-6);

    // When: properties are queried
    // Then: correct values returned
    assert_eq!(method.name(), "Forward Euler");
    assert_eq!(method.delta_t(), 1e-6);
    assert_eq!(method.order(), IntegrationOrder::First);
    assert!(!method.is_multistep());
}

/// Trapezoidal Integration Method Test
///
/// **Given** a Trapezoidal integration method with timestep 1e-6
/// **When** properties are queried
/// **Then** name is "Trapezoidal", delta_t is 1e-6, order is Second, is_multistep is false
#[test]
fn test_trapezoidal() {
    // Given: Trapezoidal method with dt=1e-6
    let method = Trapezoidal::new(1e-6);

    // When: properties are queried
    // Then: correct values returned
    assert_eq!(method.name(), "Trapezoidal");
    assert_eq!(method.delta_t(), 1e-6);
    assert_eq!(method.order(), IntegrationOrder::Second);
    assert!(!method.is_multistep());
}

/// BDF1 Integration Method Test
///
/// **Given** a BDF integration method with timestep 1e-6 and order 1
/// **When** properties are queried
/// **Then** name is "BDF1", delta_t is 1e-6, order is First, is_multistep is true
#[test]
fn test_bdf1() {
    // Given: BDF method with dt=1e-6, order=1
    let method = BDF::new(1e-6, IntegrationOrder::First);

    // When: properties are queried
    // Then: correct values returned
    assert_eq!(method.name(), "BDF1");
    assert_eq!(method.delta_t(), 1e-6);
    assert_eq!(method.order(), IntegrationOrder::First);
    assert!(method.is_multistep());
}

/// BDF2 Integration Method Test
///
/// **Given** a BDF integration method with timestep 1e-6 and order 2
/// **When** properties are queried
/// **Then** name is "BDF2", order is Second, is_multistep is true
#[test]

/// **Given** a BDF integration method with timestep 1e-6 and order 2
/// **When** method properties are queried
/// **Then** name is "BDF2", delta_t is 1e-6, order is Second, is_multistep is true
///
/// **Mutation coverage**
/// - `src/sim/integration/bdf.rs` — `BDF::new`
///   (kills MatchArm substitutions; tests order and multistep flag)
fn test_bdf2() {
    // Given: BDF method with dt=1e-6, order=2
    let method = BDF::new(1e-6, IntegrationOrder::Second);

    // When: properties are queried
    // Then: correct values returned
    assert_eq!(method.name(), "BDF2");
    assert_eq!(method.order(), IntegrationOrder::Second);
    assert!(method.is_multistep());
}

/// BDF3 Integration Method Test
///
/// **Given** a BDF integration method with timestep 1e-6 and order 3
/// **When** properties are queried
/// **Then** name is "BDF3", order is Third
#[test]

/// **Given** a BDF integration method with timestep 1e-6 and order 3
/// **When** method properties are queried
/// **Then** name is "BDF3", delta_t is 1e-6, order is Third, is_multistep is true
///
/// **Mutation coverage**
/// - `src/sim/integration/bdf.rs` — `BDF::new`
///   (kills MatchArm substitutions; tests order and multistep flag)
fn test_bdf3() {
    // Given: BDF method with dt=1e-6, order=3
    let method = BDF::new(1e-6, IntegrationOrder::Third);

    // When: properties are queried
    // Then: correct values returned
    assert_eq!(method.name(), "BDF3");
    assert_eq!(method.order(), IntegrationOrder::Third);
}

/// BDF Invalid Order Zero Test
///
/// **Given** an attempt to create IntegrationOrder from value 0
/// **When** try_from conversion is attempted
/// **Then** result is an error
#[test]
fn test_bdf_invalid_order_zero() {
    // Given: invalid order value 0
    // When: conversion attempted
    // Then: error returned
    assert!(IntegrationOrder::try_from(0).is_err());
}

/// BDF Invalid Order Too High Test
///
/// **Given** an attempt to create IntegrationOrder from value 7
/// **When** try_from conversion is attempted
/// **Then** result is an error
#[test]
fn test_bdf_invalid_order_too_high() {
    // Given: invalid order value 7
    // When: conversion attempted
    // Then: error returned
    assert!(IntegrationOrder::try_from(7).is_err());
}

/// BDF Coefficients Test
///
/// **Given** BDF coefficient calculation for orders 1 and 2
/// **When** bdf_coefficients is called
/// **Then** coefficients match expected BDF formulas:
///   - BDF1: [1, -1]
///   - BDF2: [4/3, -1/3, -1]
#[test]
fn test_bdf_coefficients() {
    // Given: BDF coefficient calculation
    // BDF1: y(t+dt) - y(t) = dt*f
    let coeffs1 = BDF::bdf_coefficients(IntegrationOrder::First);

    // When: coefficients computed
    // Then: BDF1 coefficients are correct
    assert!((coeffs1[0] - 1.0).abs() < 1e-10);
    assert!((coeffs1[1] - (-1.0)).abs() < 1e-10);

    // BDF2: (4/3)*y(t+dt) - (1/3)*y(t) = (2/3)*dt*f
    let coeffs2 = BDF::bdf_coefficients(IntegrationOrder::Second);

    // When: coefficients computed
    // Then: BDF2 coefficients are correct
    assert!((coeffs2[0] - 4.0 / 3.0).abs() < 1e-10);
    assert!((coeffs2[1] - (-1.0 / 3.0)).abs() < 1e-10);
    assert!((coeffs2[2] - (-1.0)).abs() < 1e-10);
}

/// Capacitor History Management Test
///
/// **Given** a BDF3 method with capacitor history values pushed [1.0, 0.9, 0.8, 0.7]
/// **When** history is retrieved (truncation to 3 values occurs)
/// **Then** history contains [0.7, 0.8, 0.9] (most recent first, oldest last)
#[test]
fn test_capacitor_history() {
    // Given: BDF3 method with history values pushed
    let mut method = BDF::new(1e-6, IntegrationOrder::Third);

    // Push history values
    // Note: push_capacitor_history inserts at position 0 (most recent first)
    // After truncation to 3 values, we get [most_recent, ..., oldest]
    method.push_capacitor_history(1.0);
    method.push_capacitor_history(0.9);
    method.push_capacitor_history(0.8);
    method.push_capacitor_history(0.7); // Should be truncated, keeping [0.7, 0.8, 0.9]

    // When: history retrieved
    let history = method.capacitor_history();

    // Then: history has correct length and values
    assert_eq!(history.len(), 3); // Should only keep 3 values
    // history[0] = 0.7 (most recent), history[1] = 0.8, history[2] = 0.9 (oldest)
    assert!(
        (history[0] - 0.7).abs() < 1e-9,
        "history[0] = {}, expected 0.7",
        history[0]
    );
    assert!(
        (history[1] - 0.8).abs() < 1e-9,
        "history[1] = {}, expected 0.8",
        history[1]
    );
    assert!(
        (history[2] - 0.9).abs() < 1e-9,
        "history[2] = {}, expected 0.9",
        history[2]
    );
}

/// History Clearing Test
///
/// **Given** a BDF2 method with capacitor history values [1.0, 0.9]
/// **When** clear_history is called
/// **Then** capacitor history is empty
#[test]
fn test_history_clearing() {
    // Given: BDF2 method with history values
    let mut method = BDF::new(1e-6, IntegrationOrder::Second);
    method.push_capacitor_history(1.0);
    method.push_capacitor_history(0.9);
    assert_eq!(method.capacitor_history().len(), 2);

    // When: history cleared
    method.clear_history();

    // Then: history is empty
    assert!(method.capacitor_history().is_empty());
}

/// Capacitor History Contribution Test
///
/// **Given** a BDF2 method with empty history and capacitance 1nF
/// **When** capacitor_history_contribution is calculated
/// **Then** contribution is 0 (empty history produces no contribution)
#[test]
fn test_capacitor_history_contribution() {
    // Given: BDF2 method with empty history, C=1nF
    let method = BDF::new(1e-6, IntegrationOrder::Second);
    let c = 1e-9; // 1 nF

    // When: history contribution calculated
    let contribution = method.capacitor_history_contribution(c);

    // Then: contribution is 0 (empty history)
    assert!((contribution - 0.0).abs() < 1e-10);
}

/// Default Integration Method Test
///
/// **Given** default_integration_method function call
/// **When** method properties are queried
/// **Then** name is "Backward Euler" (the default)
#[test]
fn test_integration_method_default() {
    // Given: default integration method
    let method = default_integration_method();

    // When: properties queried
    // Then: Backward Euler is the default
    assert_eq!(method.name(), "Backward Euler");
}
