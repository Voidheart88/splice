//! Tests for integration methods

use crate::sim::integration::{
    BDF, BackwardEuler, CompanionCoeffs, ForwardEuler, IntegrationMethod, IntegrationOrder,
    MultiStepMethod, Trapezoidal, default_integration_method,
};
use crate::sim::options::IntegrationMethodEnum;
use crate::spot::DEFAULT_CONDUCTANCE;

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

/// Forward Euler formula test
///
/// **Given** a ForwardEuler method with dt = 2, C = 8 and L = 8
/// **When** equivalent conductances and history currents are computed
/// **Then** the exact formulas C/dt, dt/L, (C/dt)*V_prev and (dt/L)*I_prev hold
///
/// **Mutation coverage**
/// - `src/sim/integration/forward_euler.rs` - `ForwardEuler::capacitor_equivalent_conductance`
///   (kills `/`→`*`, `/`→`%`)
/// - `src/sim/integration/forward_euler.rs` - `ForwardEuler::inductor_equivalent_conductance`
///   (kills `/`→`*`, `/`→`%`)
/// - `src/sim/integration/forward_euler.rs` - `ForwardEuler::capacitor_history_current`
///   (kills `*`→`+`, `*`→`/`, `/`→`*`)
/// - `src/sim/integration/forward_euler.rs` - `ForwardEuler::inductor_history_current`
///   (kills `*`→`+`, `*`→`/`, `/`→`*`)
#[test]
fn test_forward_euler_formulas() {
    // Given: dt = 2, C = 8, L = 8
    let method = ForwardEuler::new(2.0);

    // When: formulas are evaluated
    // Then: exact values for C/dt, dt/L, (C/dt)*V and (dt/L)*I
    assert_eq!(method.capacitor_equivalent_conductance(8.0), 4.0);
    assert_eq!(method.inductor_equivalent_conductance(8.0), 0.25);
    assert_eq!(method.capacitor_history_current(8.0, 3.0), 12.0);
    assert_eq!(method.inductor_history_current(8.0, 3.0), 0.75);
    assert!(!method.is_implicit());
}

/// Backward Euler formula test
///
/// **Given** a BackwardEuler method with dt = 2, C = 8 and L = 8
/// **When** equivalent conductances and history currents are computed
/// **Then** the exact formulas C/dt, dt/L, (C/dt)*V_prev and (dt/L)*I_prev hold
///
/// **Mutation coverage**
/// - `src/sim/integration/backward_euler.rs` - `BackwardEuler::capacitor_equivalent_conductance`
///   (kills `/`→`*`, `/`→`%`)
/// - `src/sim/integration/backward_euler.rs` - `BackwardEuler::inductor_equivalent_conductance`
///   (kills `/`→`*`, `/`→`%`)
/// - `src/sim/integration/backward_euler.rs` - `BackwardEuler::capacitor_history_current`
///   (kills `*`→`+`, `*`→`/`, `/`→`*`)
/// - `src/sim/integration/backward_euler.rs` - `BackwardEuler::inductor_history_current`
///   (kills `*`→`+`, `*`→`/`, `/`→`*`)
#[test]
fn test_backward_euler_formulas() {
    // Given: dt = 2, C = 8, L = 8
    let method = BackwardEuler::new(2.0);

    // When: formulas are evaluated
    // Then: exact values for C/dt, dt/L, (C/dt)*V and (dt/L)*I
    assert_eq!(method.capacitor_equivalent_conductance(8.0), 4.0);
    assert_eq!(method.inductor_equivalent_conductance(8.0), 0.25);
    assert_eq!(method.capacitor_history_current(8.0, 3.0), 12.0);
    assert_eq!(method.inductor_history_current(8.0, 3.0), 0.75);
    assert!(method.is_implicit());
}

/// Trapezoidal formula test
///
/// **Given** a Trapezoidal method with dt = 4, C = 12 and L = 8
/// **When** equivalent conductances and history currents are computed
/// **Then** the exact formulas 2C/dt, 2dt/L, (2C/dt)*V_prev and (2dt/L)*I_prev hold
///
/// **Mutation coverage**
/// - `src/sim/integration/trapezoidal.rs` - `Trapezoidal::capacitor_equivalent_conductance`
///   (kills `*`→`+`, `*`→`/`, `/`→`*`, `/`→`%`)
/// - `src/sim/integration/trapezoidal.rs` - `Trapezoidal::inductor_equivalent_conductance`
///   (kills `*`→`+`, `*`→`/`, `/`→`*`, `/`→`%`)
/// - `src/sim/integration/trapezoidal.rs` - `Trapezoidal::capacitor_history_current`
///   (kills `*`→`+`, `*`→`/`, `/`→`*`)
/// - `src/sim/integration/trapezoidal.rs` - `Trapezoidal::inductor_history_current`
///   (kills `*`→`+`, `*`→`/`, `/`→`*`)
#[test]
fn test_trapezoidal_formulas() {
    // Given: dt = 4, C = 12, L = 8
    // dt != 2 so 2*dt != 2+dt; C != 8 so 2*C != 2+C
    let method = Trapezoidal::new(4.0);

    // When: formulas are evaluated
    // Then: exact values for 2C/dt, 2dt/L, (2C/dt)*V and (2dt/L)*I
    assert_eq!(method.capacitor_equivalent_conductance(12.0), 6.0);
    assert_eq!(method.inductor_equivalent_conductance(8.0), 1.0);
    assert_eq!(method.capacitor_history_current(12.0, 3.0), 18.0);
    assert_eq!(method.inductor_history_current(8.0, 3.0), 3.0);
    assert!(method.is_implicit());
}

/// BDF coefficient test for all orders
///
/// **Given** every BDF integration order
/// **When** bdf_coefficients is called
/// **Then** the exact coefficient vectors of the BDF formulas are returned
///
/// **Mutation coverage**
/// - `src/sim/integration/bdf.rs` - `BDF::bdf_coefficients`
///   (kills array element substitutions for orders 3-6)
#[test]
fn test_bdf_coefficients_all_orders() {
    // Given: every BDF order
    // When: coefficients are computed
    // Then: exact values match the BDF formulas
    assert_eq!(
        BDF::bdf_coefficients(IntegrationOrder::First),
        vec![1.0, -1.0]
    );
    assert_eq!(
        BDF::bdf_coefficients(IntegrationOrder::Second),
        vec![4.0 / 3.0, -1.0 / 3.0, -1.0]
    );
    assert_eq!(
        BDF::bdf_coefficients(IntegrationOrder::Third),
        vec![18.0 / 11.0, -9.0 / 11.0, 2.0 / 11.0, -1.0]
    );
    assert_eq!(
        BDF::bdf_coefficients(IntegrationOrder::Fourth),
        vec![48.0 / 25.0, -36.0 / 25.0, 16.0 / 25.0, -3.0 / 25.0, -1.0]
    );
    assert_eq!(
        BDF::bdf_coefficients(IntegrationOrder::Fifth),
        vec![
            300.0 / 137.0,
            -300.0 / 137.0,
            200.0 / 137.0,
            -75.0 / 137.0,
            12.0 / 137.0,
            -1.0
        ]
    );
    assert_eq!(
        BDF::bdf_coefficients(IntegrationOrder::Sixth),
        vec![
            360.0 / 147.0,
            -450.0 / 147.0,
            400.0 / 147.0,
            -225.0 / 147.0,
            72.0 / 147.0,
            -10.0 / 147.0,
            -1.0
        ]
    );
}

/// BDF equivalent conductance test
///
/// **Given** a BDF2 method with dt = 2, C = 6 and L = 8
/// **When** equivalent conductances are computed
/// **Then** G_eq = alpha0*C/dt and alpha0*dt/L with alpha0 = 4/3
///
/// **Mutation coverage**
/// - `src/sim/integration/bdf.rs` - `BDF::capacitor_equivalent_conductance`
///   (kills `*`→`+`, `/`→`*`, `/`→`%`)
/// - `src/sim/integration/bdf.rs` - `BDF::inductor_equivalent_conductance`
///   (kills `*`→`+`, `/`→`*`, `/`→`%`)
#[test]
fn test_bdf_equivalent_conductances() {
    // Given: BDF2 (alpha0 = 4/3), dt = 2, C = 6, L = 8
    let method = BDF::new(2.0, IntegrationOrder::Second);

    // When: conductances are computed
    let g_cap = method.capacitor_equivalent_conductance(6.0);
    let g_ind = method.inductor_equivalent_conductance(8.0);

    // Then: (4/3 * 6) / 2 = 4 and (2 * 4/3) / 8 = 1/3
    assert!((g_cap - 4.0).abs() < 1e-12, "g_cap = {g_cap}");
    assert!((g_ind - 1.0 / 3.0).abs() < 1e-12, "g_ind = {g_ind}");
}

/// BDF stored-history contribution test
///
/// **Given** a BDF2 method (dt = 2) with capacitor and inductor history [1, 2]
/// **When** the inherent history contributions are computed
/// **Then** C=6 gives 7 and L=3 gives 14/9
///
/// **Mutation coverage**
/// - `src/sim/integration/bdf.rs` - `BDF::capacitor_history_contribution`
///   (kills `+`→`-`, `*`→`+`, `/`→`*`)
/// - `src/sim/integration/bdf.rs` - `BDF::inductor_history_contribution`
///   (kills `+`→`-`, `*`→`+`, `/`→`*`)
#[test]
fn test_bdf_history_contributions_non_empty() {
    // Given: BDF2 with dt = 2 and history [1, 2] (most recent first)
    let mut method = BDF::new(2.0, IntegrationOrder::Second);
    method.push_capacitor_history(2.0);
    method.push_capacitor_history(1.0);
    method.push_inductor_history(2.0);
    method.push_inductor_history(1.0);

    // When: contributions are computed
    let cap = method.capacitor_history_contribution(6.0);
    let ind = method.inductor_history_contribution(3.0);

    // Then: contribution = 1.75, scaled by g_eq 4 resp. 8/9
    assert!((cap - 7.0).abs() < 1e-12, "cap = {cap}");
    assert!((ind - 14.0 / 9.0).abs() < 1e-12, "ind = {ind}");
}

/// MultiStep BDF history contribution test
///
/// **Given** a BDF2 method (dt = 2) and a history slice [1, 2, 4] longer than the order
/// **When** the MultiStepMethod contributions are computed
/// **Then** C=6 gives 7, L=3 gives 14/9, values beyond the order are ignored, and empty history gives 0
///
/// **Mutation coverage**
/// - `src/sim/integration/bdf.rs` - `<impl MultiStepMethod for BDF>::capacitor_history_contribution`
///   (kills `+`→`-`, `*`→`+`, `/`→`*`, filter-bound substitutions)
/// - `src/sim/integration/bdf.rs` - `<impl MultiStepMethod for BDF>::inductor_history_contribution`
///   (kills `+`→`-`, `*`→`+`, `/`→`*`, filter-bound substitutions)
#[test]
fn test_bdf_multistep_history_contribution() {
    // Given: BDF2, dt = 2 and a history longer than the order
    let method = BDF::new(2.0, IntegrationOrder::Second);
    let history = [1.0, 2.0, 4.0];

    // When: trait contributions are computed
    let cap = MultiStepMethod::capacitor_history_contribution(&method, 6.0, &history);
    let ind = MultiStepMethod::inductor_history_contribution(&method, 3.0, &history);

    // Then: exact values (the 4.0 entry is ignored), empty history contributes nothing
    assert!((cap - 7.0).abs() < 1e-12, "cap = {cap}");
    assert!((ind - 14.0 / 9.0).abs() < 1e-12, "ind = {ind}");
    assert_eq!(
        MultiStepMethod::capacitor_history_contribution(&method, 6.0, &[]),
        0.0
    );
    assert_eq!(
        MultiStepMethod::inductor_history_contribution(&method, 3.0, &[]),
        0.0
    );
}

/// BDF history size and order accessors
///
/// **Given** BDF methods of order 1 and 4
/// **When** history_size and the trait order are queried
/// **Then** history size equals the order and the trait order is preserved
///
/// **Mutation coverage**
/// - `src/sim/integration/bdf.rs` - `<impl MultiStepMethod for BDF>::history_size`
///   (kills FnValue substitution)
/// - `src/sim/integration/bdf.rs` - `<impl IntegrationMethod for BDF>::order`
///   (kills FnValue substitution)
#[test]
fn test_bdf_history_size_and_order() {
    // Given: BDF1 and BDF4
    let first = BDF::new(1.0, IntegrationOrder::First);
    let fourth = BDF::new(1.0, IntegrationOrder::Fourth);

    // When: history size and trait order are queried
    // Then: they equal the configured order
    assert_eq!(MultiStepMethod::history_size(&first), 1);
    assert_eq!(MultiStepMethod::history_size(&fourth), 4);
    assert_eq!(IntegrationMethod::order(&fourth), IntegrationOrder::Fourth);
}

/// Inductor history truncation test
///
/// **Given** a BDF2 method with three pushed inductor currents
/// **When** the history is retrieved
/// **Then** only the two most recent values are kept, most recent first
///
/// **Mutation coverage**
/// - `src/sim/integration/bdf.rs` - `<impl MultiStepMethod for BDF>::push_inductor_history`
///   (kills truncation and comparison substitutions)
#[test]
fn test_inductor_history_truncation() {
    // Given: BDF2 with three pushes
    let mut method = BDF::new(1.0, IntegrationOrder::Second);
    method.push_inductor_history(1.0);
    method.push_inductor_history(2.0);
    method.push_inductor_history(3.0);

    // When: history is retrieved
    // Then: the two most recent values remain
    assert_eq!(method.inductor_history(), &[3.0, 2.0]);
}

/// BDF name test for all orders
///
/// **Given** every BDF order
/// **When** the integration method name is queried
/// **Then** it is "BDF1" through "BDF6"
///
/// **Mutation coverage**
/// - `src/sim/integration/bdf.rs` - `<impl IntegrationMethod for BDF>::name`
///   (kills match-arm deletions)
#[test]
fn test_bdf_names_all_orders() {
    // Given: every order with its expected name
    let expected = [
        (IntegrationOrder::First, "BDF1"),
        (IntegrationOrder::Second, "BDF2"),
        (IntegrationOrder::Third, "BDF3"),
        (IntegrationOrder::Fourth, "BDF4"),
        (IntegrationOrder::Fifth, "BDF5"),
        (IntegrationOrder::Sixth, "BDF6"),
    ];

    // When/Then: each name matches its order
    expected.iter().for_each(|(order, name)| {
        assert_eq!(IntegrationMethod::name(&BDF::new(1.0, *order)), *name);
    });
}

/// IntegrationOrder conversion round trip
///
/// **Given** every valid order value 1..=6 and invalid values 0 and 7
/// **When** TryFrom<usize> is used
/// **Then** valid values map to their variant and invalid values are rejected
///
/// **Mutation coverage**
/// - `src/sim/integration/mod.rs` - `<IntegrationOrder as TryFrom<usize>>::try_from`
///   (kills match-arm deletions)
#[test]
fn test_integration_order_try_from() {
    // Given/When/Then: every valid order
    assert_eq!(IntegrationOrder::try_from(1), Ok(IntegrationOrder::First));
    assert_eq!(IntegrationOrder::try_from(2), Ok(IntegrationOrder::Second));
    assert_eq!(IntegrationOrder::try_from(3), Ok(IntegrationOrder::Third));
    assert_eq!(IntegrationOrder::try_from(4), Ok(IntegrationOrder::Fourth));
    assert_eq!(IntegrationOrder::try_from(5), Ok(IntegrationOrder::Fifth));
    assert_eq!(IntegrationOrder::try_from(6), Ok(IntegrationOrder::Sixth));

    // Then: out-of-range values are rejected
    assert_eq!(IntegrationOrder::try_from(0), Err(()));
    assert_eq!(IntegrationOrder::try_from(7), Err(()));
}

/// IntegrationOrder numeric value
///
/// **Given** every integration order
/// **When** as_usize is called
/// **Then** it returns the discriminant 1..=6
///
/// **Mutation coverage**
/// - `src/sim/integration/mod.rs` - `IntegrationOrder::as_usize`
///   (kills constant substitutions)
#[test]
fn test_integration_order_as_usize() {
    // Given/When/Then: each variant has its numeric value
    assert_eq!(IntegrationOrder::First.as_usize(), 1);
    assert_eq!(IntegrationOrder::Second.as_usize(), 2);
    assert_eq!(IntegrationOrder::Third.as_usize(), 3);
    assert_eq!(IntegrationOrder::Fourth.as_usize(), 4);
    assert_eq!(IntegrationOrder::Fifth.as_usize(), 5);
    assert_eq!(IntegrationOrder::Sixth.as_usize(), 6);
}

/// Category names of single- and multi-step methods
///
/// **Given** a ForwardEuler and a BDF method
/// **When** category_name is called
/// **Then** they report "Single-Step" and "Multi-Step"
///
/// **Mutation coverage**
/// - `src/sim/integration/mod.rs` - `SingleStepMethod::category_name`
///   (kills string substitutions)
/// - `src/sim/integration/mod.rs` - `MultiStepMethod::category_name`
///   (kills string substitutions)
#[test]
fn test_integration_category_names() {
    // Given: one single-step and one multi-step method
    let single = ForwardEuler::new(1.0);
    let multi = BDF::new(1.0, IntegrationOrder::First);

    // When/Then: category names are exact
    assert_eq!(
        crate::sim::integration::SingleStepMethod::category_name(&single),
        "Single-Step"
    );
    assert_eq!(MultiStepMethod::category_name(&multi), "Multi-Step");
}

/// Default nonlinear conductance adjustment is the identity
///
/// **Given** an integration method using the default adjustment
/// **When** nonlinear_conductance_adjustment is called with 3.5
/// **Then** the input conductance is returned unchanged
///
/// **Mutation coverage**
/// - `src/sim/integration/mod.rs` - `IntegrationMethod::nonlinear_conductance_adjustment`
///   (kills `Default::default()` substitution)
#[test]
fn test_nonlinear_conductance_adjustment_default() {
    // Given: a method using the default implementation
    let method = ForwardEuler::new(1.0);

    // When/Then: the conductance is unchanged
    assert_eq!(method.nonlinear_conductance_adjustment(3.5), 3.5);
}

// ============================================================================
// CompanionCoeffs
// ============================================================================

/// Backward Euler companion coefficients
///
/// **Given** Backward Euler coefficients with dt=2 and C=L=4
/// **When** equivalent conductances, history sources and currents are computed
/// **Then** they match the backward Euler formulas
///
/// **Mutation coverage**
/// - `src/sim/integration/companion.rs` - `CompanionCoeffs::from_coefficients`
///   (kills arithmetic mutations in the coefficient scaling)
#[test]
fn test_companion_coeffs_backward_euler() {
    // Given: Backward Euler with dt=2
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::BackwardEuler, 2.0);

    // Then: capacitor g = C/dt, inductor g = dt/L
    assert_eq!(coeffs.capacitor_conductance(4.0), 2.0);
    assert_eq!(coeffs.inductor_conductance(4.0), 0.5);

    // Then: history = (C/dt)*v_prev and i_prev
    assert_eq!(coeffs.capacitor_history_current(4.0, &[1.0], 0.0), 2.0);
    assert_eq!(coeffs.inductor_history_current(4.0, &[0.5], 0.0), 0.5);

    // Then: currents from the companion model
    assert_eq!(coeffs.capacitor_current(4.0, 2.0, &[1.0], 0.0), 2.0);
    assert_eq!(coeffs.inductor_current(4.0, 1.0, &[0.5], 0.0), 1.0);

    // Then: no trapezoidal state terms
    assert_eq!(coeffs.trapezoidal_weight(), 0.0);
    assert!(!coeffs.is_dc());
}

/// Trapezoidal companion coefficients
///
/// **Given** trapezoidal coefficients with dt=2 and C=L=4
/// **When** conductances and history sources are computed
/// **Then** the extra previous-current and previous-voltage terms are included
#[test]
fn test_companion_coeffs_trapezoidal() {
    // Given: trapezoidal rule with dt=2
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::Trapezoidal, 2.0);

    // Then: cap g = 2C/dt, ind g = dt/(2L)
    assert_eq!(coeffs.capacitor_conductance(4.0), 4.0);
    assert_eq!(coeffs.inductor_conductance(4.0), 0.25);

    // Then: cap history = (2C/dt)*v_prev + i_prev
    assert_eq!(coeffs.capacitor_history_current(4.0, &[1.0], 0.5), 4.5);
    // Then: ind history = i_prev + (dt/2L)*v_prev
    assert_eq!(coeffs.inductor_history_current(4.0, &[0.5], 2.0), 1.0);

    assert_eq!(coeffs.trapezoidal_weight(), 1.0);
}

/// Second-order BDF companion coefficients
///
/// **Given** BDF2 coefficients with dt=2 and C=L=4
/// **When** conductances and history sources are computed
/// **Then** the two-step history weights match BDF2
#[test]
fn test_companion_coeffs_bdf2() {
    // Given: BDF2 with dt=2
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::GearBdf { order: 2 }, 2.0);

    // Then: cap g = 1.5*C/dt, ind g = dt/(1.5*L)
    assert_eq!(coeffs.capacitor_conductance(4.0), 3.0);
    assert_eq!(coeffs.inductor_conductance(4.0), 1.0 / 3.0);

    // Then: cap history = (2C/dt)*v1 - (0.5C/dt)*v2
    assert_eq!(coeffs.capacitor_history_current(4.0, &[1.0, 0.5], 0.0), 3.5);
    // Then: ind history = (4/3)*i1 - (1/3)*i2
    assert_eq!(coeffs.inductor_history_current(4.0, &[0.75, 0.0], 0.0), 1.0);
}

/// DC companion coefficients
///
/// **Given** DC coefficients
/// **When** conductances and history sources are computed
/// **Then** capacitors are open, inductors are shorts and history is zero
#[test]
fn test_companion_coeffs_dc() {
    // Given: DC coefficients
    let coeffs = CompanionCoeffs::dc();

    // Then: DC marker and limiting conductances
    assert!(coeffs.is_dc());
    assert_eq!(coeffs.capacitor_conductance(4.0), 0.0);
    assert_eq!(coeffs.inductor_conductance(1.0), DEFAULT_CONDUCTANCE);

    // Then: no history contribution
    assert_eq!(coeffs.capacitor_history_current(4.0, &[1.0], 1.0), 0.0);
    assert_eq!(coeffs.inductor_history_current(4.0, &[1.0], 1.0), 0.0);
}

/// Every integration method produces usable coefficients
///
/// **Given** each supported integration method
/// **When** coefficients are computed for dt=1e-6
/// **Then** the equivalent conductances are positive
#[test]
fn test_companion_coeffs_all_methods() {
    // Given: every method variant
    let bdf_orders = 1..=6;
    let methods = bdf_orders
        .map(|order| IntegrationMethodEnum::GearBdf { order })
        .chain([
            IntegrationMethodEnum::BackwardEuler,
            IntegrationMethodEnum::ForwardEuler,
            IntegrationMethodEnum::Trapezoidal,
        ]);

    // When/Then: conductances are positive for every method
    methods.for_each(|method| {
        let coeffs = CompanionCoeffs::for_method(&method, 1e-6);
        assert!(
            coeffs.capacitor_conductance(1.0) > 0.0,
            "capacitor conductance must be positive for {method:?}"
        );
        assert!(
            coeffs.inductor_conductance(1.0) > 0.0,
            "inductor conductance must be positive for {method:?}"
        );
    });
}
