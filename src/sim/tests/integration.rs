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
///
/// **Characterization**
/// - Catches wrong Backward-Euler conductance/history scaling; the oracle
///   is independent textbook formulas (C/dt, dt/L), but it relies on exact
///   `assert_eq!` floats with no tolerance note.
///
/// Tags: [contract,integration,numerical]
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
///
/// **Characterization**
/// - Catches wrong 2C/dt and dt/(2L) scaling and a dropped
///   previous-current/voltage term; independent formulas, exact equality.
///
/// Tags: [contract,integration,numerical]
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
///
/// **Characterization**
/// - Catches a wrong BDF2 leading coefficient or history weights; the
///   oracle recomputes the two-step formula independently.
///
/// Tags: [contract,integration,numerical]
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
///
/// **Characterization**
/// - Catches broken DC limits (capacitor open, inductor short); the
///   oracle is the physical limit, including the L-independent short
///   that guards the documented singular-matrix issue.
///
/// Tags: [invariant,integration,boundary]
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
///
/// **Characterization**
/// - Weak oracle: only asserts positivity for every method, which any
///   non-zero wrong scaling satisfies. It catches sign/zero regressions,
///   not wrong coefficients; coupled to `for_method`'s dispatch.
///
/// Tags: [invariant,integration,fragile]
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

/// Assert the BDF coefficients of `order` through the public scaling methods.
///
/// `dt = 1` and a unit history vector isolate each tail coefficient:
/// `bdf_history_current(e_i) = -a_i / a0`.
fn assert_bdf_coefficients(order: usize, a0: f64, tail: &[f64]) {
    let coeffs = CompanionCoeffs::for_method(&IntegrationMethodEnum::GearBdf { order }, 1.0);
    assert!(
        (coeffs.a0() - a0).abs() < 1e-12,
        "order {order}: a0 = {}, expected {a0}",
        coeffs.a0()
    );
    assert!(
        (coeffs.inductor_conductance(1.0) - 1.0 / a0).abs() < 1e-12,
        "order {order}: inductor conductance"
    );
    tail.iter().enumerate().for_each(|(i, coefficient)| {
        let mut history = vec![0.0; tail.len()];
        history[i] = 1.0;
        let got = coeffs.bdf_history_current(&history);
        let want = -coefficient / a0;
        assert!(
            (got - want).abs() < 1e-12,
            "order {order}, tail[{i}]: {got} vs {want}"
        );
    });
}

/// High-order BDF companion coefficients (3 to 6)
///
/// **Given** BDF orders 3, 4, 5 and 6 with dt=1
/// **When** the leading coefficient and every history weight are read back
/// **Then** they match the exact BDF coefficient tables
///
/// **Mutation coverage**
/// - `src/sim/integration/companion.rs` - `bdf_coefficients`
///   (kills the match-arm deletions 3-6 and the arithmetic mutations inside
///   the BDF3-BDF6 constant tables)
///
/// **Characterization**
/// - Catches wrong BDF3-BDF6 coefficient tables via the exact leading
///   coefficient and every history weight; oracle recomputes the tables
///   independently with a 1e-12 relative tolerance.
///
/// Tags: [contract,integration,numerical]
#[test]
fn test_companion_coeffs_bdf3_to_bdf6() {
    assert_bdf_coefficients(3, 11.0 / 6.0, &[-3.0, 1.5, -1.0 / 3.0]);
    assert_bdf_coefficients(4, 25.0 / 12.0, &[-4.0, 3.0, -4.0 / 3.0, 0.25]);
    assert_bdf_coefficients(5, 137.0 / 60.0, &[-5.0, 5.0, -10.0 / 3.0, 1.25, -0.2]);
    assert_bdf_coefficients(
        6,
        147.0 / 60.0,
        &[-6.0, 7.5, -20.0 / 3.0, 3.75, -1.2, 1.0 / 6.0],
    );
}
