//! Tests for integration-method companion coefficients

use crate::sim::integration::CompanionCoeffs;
use crate::sim::options::IntegrationMethodEnum;
use crate::spot::DEFAULT_CONDUCTANCE;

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
    // The DC short does not scale with 1/L - huge stamps would cancel in the LU.
    assert_eq!(coeffs.inductor_conductance(4.0), DEFAULT_CONDUCTANCE);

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
