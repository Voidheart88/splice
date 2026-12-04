//! Tests for Newton-Armijo method

use crate::sim::newton_armijo::{ArmijoParameters, NewtonArmijo};

/// ArmijoParameters Default Values Test
///
/// **Given** default ArmijoParameters construction
/// **When** parameter values are queried
/// **Then** beta=0.2, rho=0.6, alpha_min=1e-8, max_backtrack=20
#[test]
fn test_armijo_parameters_default() {
    // Given: default ArmijoParameters
    let params = ArmijoParameters::default();

    // When: parameters queried
    // Then: default values are correct
    assert_eq!(params.beta, 0.2);
    assert_eq!(params.rho, 0.6);
    assert_eq!(params.alpha_min, 1e-8);
    assert_eq!(params.max_backtrack, 20);
}

/// ArmijoParameters Custom Values Test
///
/// **Given** ArmijoParameters with custom values (beta=0.3, rho=0.5, alpha_min=1e-10, max_backtrack=30)
/// **When** NewtonArmijo is created with these parameters
/// **Then** stored parameters match the custom values
#[test]
fn test_armijo_parameters_custom() {
    // Given: custom ArmijoParameters
    let params = ArmijoParameters {
        beta: 0.3,
        rho: 0.5,
        alpha_min: 1e-10,
        max_backtrack: 30,
    };

    // When: NewtonArmijo created with custom parameters
    let armijo = NewtonArmijo::with_parameters(params);

    // Then: parameters are stored correctly
    assert_eq!(armijo.parameters().beta, 0.3);
    assert_eq!(armijo.parameters().rho, 0.5);
}
