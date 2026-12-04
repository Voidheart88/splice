// Integration tests for different integration methods
use crate::sim::integration::{
    BDF, BackwardEuler, ForwardEuler, IntegrationMethod, IntegrationOrder, MultiStepMethod,
    Trapezoidal,
};

/// [Unit] Backward Euler name
///
/// **Given** a BackwardEuler integration method
/// **When** the name is queried
/// **Then** it should return "Backward Euler"
#[test]
fn test_backward_euler_name() {
    // Given: a BackwardEuler integration method
    let method = BackwardEuler::new(1e-6);
    // When: the name is queried
    // Then: it should return "Backward Euler"
    assert_eq!(method.name(), "Backward Euler");
}

/// [Unit] Backward Euler timestep
///
/// **Given** a BackwardEuler method with dt=1e-6
/// **When** delta_t() is called
/// **Then** it should return 1e-6
#[test]
fn test_backward_euler_delta_t() {
    // Given: a BackwardEuler method with dt=1e-6
    let method = BackwardEuler::new(1e-6);
    // When: delta_t() is called
    // Then: it should return 1e-6
    assert!((method.delta_t() - 1e-6).abs() < 1e-12);
}

/// [Unit] Backward Euler capacitor conductance
///
/// **Given** a BackwardEuler method with dt=1e-6 and C=1nF
/// **When** capacitor_equivalent_conductance is called
/// **Then** G_eq should be C/dt = 1e-3
#[test]
fn test_backward_euler_capacitor_conductance() {
    // Given: BackwardEuler with dt=1e-6 and C=1nF
    let method = BackwardEuler::new(1e-6);
    let c = 1e-9; // 1 nF
    // When: capacitor_equivalent_conductance is called
    let g = method.capacitor_equivalent_conductance(c);
    // Then: G_eq should be C/dt = 1e-3
    assert!((g - 1e-3).abs() < 1e-10);
}

/// [Unit] Backward Euler inductor conductance
///
/// **Given** a BackwardEuler method with dt=1e-6 and L=1uH
/// **When** inductor_equivalent_conductance is called
/// **Then** G_eq should be dt/L = 1
#[test]
fn test_backward_euler_inductor_conductance() {
    // Given: BackwardEuler with dt=1e-6 and L=1uH
    let method = BackwardEuler::new(1e-6);
    let l = 1e-6; // 1 uH
    // When: inductor_equivalent_conductance is called
    let g = method.inductor_equivalent_conductance(l);
    // Then: G_eq should be dt/L = 1
    assert!((g - 1.0).abs() < 1e-10);
}

/// [Unit] Backward Euler capacitor history current
///
/// **Given** a BackwardEuler method with dt=1e-6, C=1nF, V_prev=5V
/// **When** capacitor_history_current is called
/// **Then** I_hist should be (C/dt)*V_prev = 5e-3
#[test]
fn test_backward_euler_capacitor_history() {
    // Given: BackwardEuler with dt=1e-6, C=1nF, V_prev=5V
    let method = BackwardEuler::new(1e-6);
    let c = 1e-9; // 1 nF
    let v_prev = 5.0;
    // When: capacitor_history_current is called
    let i_hist = method.capacitor_history_current(c, v_prev);
    // Then: I_hist should be (C/dt)*V_prev = 5e-3
    assert!((i_hist - 5e-3).abs() < 1e-10);
}

/// [Unit] Backward Euler inductor history current
///
/// **Given** a BackwardEuler method with dt=1e-6, L=1uH, I_prev=2A
/// **When** inductor_history_current is called
/// **Then** I_hist should be (dt/L)*I_prev = 2
#[test]
fn test_backward_euler_inductor_history() {
    // Given: BackwardEuler with dt=1e-6, L=1uH, I_prev=2A
    let method = BackwardEuler::new(1e-6);
    let l = 1e-6; // 1 uH
    let i_prev = 2.0;
    // When: inductor_history_current is called
    let i_hist = method.inductor_history_current(l, i_prev);
    // Then: I_hist should be (dt/L)*I_prev = 2
    assert!((i_hist - 2.0).abs() < 1e-10);
}

/// [Unit] Backward Euler implicit method
///
/// **Given** a BackwardEuler integration method
/// **When** is_implicit() is called
/// **Then** it should return true
#[test]
fn test_backward_euler_implicit() {
    // Given: a BackwardEuler integration method
    let method = BackwardEuler::new(1e-6);
    // When: is_implicit() is called
    // Then: it should return true
    assert!(method.is_implicit());
}

/// [Unit] Backward Euler first-order accuracy
///
/// **Given** a BackwardEuler integration method
/// **When** order() is queried
/// **Then** it should return IntegrationOrder::First
#[test]
fn test_backward_euler_order() {
    // Given: a BackwardEuler integration method
    let method = BackwardEuler::new(1e-6);
    // When: order() is queried
    // Then: it should return IntegrationOrder::First
    assert_eq!(method.order(), IntegrationOrder::First);
}

/// [Unit] Backward Euler single-step method
///
/// **Given** a BackwardEuler integration method
/// **When** is_multistep() is called
/// **Then** it should return false
#[test]
fn test_backward_euler_multistep() {
    // Given: a BackwardEuler integration method
    let method = BackwardEuler::new(1e-6);
    // When: is_multistep() is called
    // Then: it should return false
    assert!(!method.is_multistep());
}

/// [Unit] Forward Euler properties
///
/// **Given** a ForwardEuler integration method
/// **When** properties are queried
/// **Then** it should be explicit, first-order, single-step
#[test]
fn test_forward_euler() {
    // Given: a ForwardEuler integration method
    let method = ForwardEuler::new(1e-6);
    // When: properties are queried
    // Then: it should be explicit, first-order, single-step
    assert_eq!(method.name(), "Forward Euler");
    assert!(!method.is_implicit());
    assert_eq!(method.order(), IntegrationOrder::First);
    assert!(!method.is_multistep());
}

/// [Unit] Trapezoidal integration properties
///
/// **Given** a Trapezoidal integration method with dt=1e-6
/// **When** properties and capacitor conductance are queried
/// **Then** it should be implicit, second-order, with G_eq=2C/dt
#[test]
fn test_trapezoidal() {
    // Given: Trapezoidal method with dt=1e-6
    let method = Trapezoidal::new(1e-6);
    // When: properties are queried
    assert_eq!(method.name(), "Trapezoidal");
    assert!(method.is_implicit());
    assert_eq!(method.order(), IntegrationOrder::Second);
    assert!(!method.is_multistep());
    // And: capacitor conductance is queried with C=1nF
    let c = 1e-9;
    let g = method.capacitor_equivalent_conductance(c);
    // Then: G_eq should be 2C/dt = 2e-3
    assert!((g - 2e-3).abs() < 1e-10);
}

/// [Unit] BDF1 properties
///
/// **Given** a BDF method with order=1
/// **When** properties are queried
/// **Then** it should be named "BDF1", implicit, multistep
#[test]
fn test_bdf1() {
    // Given: BDF method with order=1
    let method = BDF::new(1e-6, IntegrationOrder::First);
    // When: properties are queried
    // Then: it should be named "BDF1", implicit, multistep
    assert_eq!(method.name(), "BDF1");
    assert_eq!(method.order(), IntegrationOrder::First);
    assert!(method.is_implicit());
    assert!(method.is_multistep());
}

/// [Unit] BDF2 properties and conductance
///
/// **Given** a BDF method with order=2
/// **When** properties and capacitor conductance are queried
/// **Then** it should be "BDF2" with G_eq=(4/3)*C/dt
#[test]
fn test_bdf2() {
    // Given: BDF method with order=2
    let method = BDF::new(1e-6, IntegrationOrder::Second);
    // When: properties are queried
    assert_eq!(method.name(), "BDF2");
    assert_eq!(method.order(), IntegrationOrder::Second);
    assert!(method.is_implicit());
    assert!(method.is_multistep());
    // And: capacitor conductance is queried with C=1nF
    let c = 1e-9;
    let g = method.capacitor_equivalent_conductance(c);
    // Then: G_eq should be (4/3)*C/dt ≈ 1.333e-3
    let diff = (-4.0_f64 / 3.0).mul_add(1e-3, g);
    assert!(diff.abs() < 1e-10);
}

/// [Unit] BDF3 properties
///
/// **Given** a BDF method with order=3
/// **When** properties are queried
/// **Then** it should be named "BDF3", implicit, multistep
#[test]
fn test_bdf3() {
    // Given: BDF method with order=3
    let method = BDF::new(1e-6, IntegrationOrder::Third);
    // When: properties are queried
    // Then: it should be named "BDF3", implicit, multistep
    assert_eq!(method.name(), "BDF3");
    assert_eq!(method.order(), IntegrationOrder::Third);
    assert!(method.is_implicit());
    assert!(method.is_multistep());
}

/// [Unit] BDF history accumulation
///
/// **Given** a BDF method with order=3
/// **When** three history values are pushed
/// **Then** history should contain all three values in correct order
#[test]
fn test_bdf_history() {
    // Given: BDF method with order=3
    let mut method = BDF::new(1e-6, IntegrationOrder::Third);
    // When: three history values are pushed (1.0, 0.9, 0.8)
    method.push_capacitor_history(1.0);
    method.push_capacitor_history(0.9);
    method.push_capacitor_history(0.8);
    // Then: history should contain all three values
    let history = method.capacitor_history();
    assert_eq!(history.len(), 3);
    // And: in correct order (most recent first)
    assert!(
        (history[0] - 0.8).abs() < 1e-10,
        "history[0] = {}",
        history[0]
    );
    assert!(
        (history[1] - 0.9).abs() < 1e-10,
        "history[1] = {}",
        history[1]
    );
    assert!(
        (history[2] - 1.0).abs() < 1e-10,
        "history[2] = {}",
        history[2]
    );
}

/// [Unit] BDF history truncation
///
/// **Given** a BDF method with order=2
/// **When** four history values are pushed
/// **Then** only the two most recent should be kept
#[test]
fn test_bdf_truncation() {
    // Given: BDF method with order=2
    let mut method = BDF::new(1e-6, IntegrationOrder::Second);
    // When: four history values are pushed (exceeds order)
    method.push_capacitor_history(1.0);
    method.push_capacitor_history(0.9);
    method.push_capacitor_history(0.8);
    method.push_capacitor_history(0.7);
    // Then: only the two most recent should be kept
    let history = method.capacitor_history();
    assert_eq!(history.len(), 2);
    assert!(
        (history[0] - 0.7).abs() < 1e-10,
        "history[0] = {}",
        history[0]
    );
    assert!(
        (history[1] - 0.8).abs() < 1e-10,
        "history[1] = {}",
        history[1]
    );
}

/// [Unit] BDF history clearing
///
/// **Given** a BDF method with history values
/// **When** clear_history() is called
/// **Then** history should be empty
#[test]
fn test_bdf_clear_history() {
    // Given: BDF method with history values
    let mut method = BDF::new(1e-6, IntegrationOrder::Second);
    method.push_capacitor_history(1.0);
    method.push_capacitor_history(0.9);
    // When: clear_history() is called
    method.clear_history();
    // Then: history should be empty
    assert!(method.capacitor_history().is_empty());
}

/// [Unit] BDF coefficients
///
/// **Given** BDF methods with orders 1, 2, and 3
/// **When** bdf_coefficients() is called for each
/// **Then** each should return correct coefficient values
#[test]
fn test_bdf_coefficients() {
    // Given: BDF methods with orders 1, 2, and 3
    // When: bdf_coefficients() is called for BDF1
    let coeffs1 = BDF::bdf_coefficients(IntegrationOrder::First);
    // Then: BDF1 coefficients should be [1.0, -1.0]
    assert!((coeffs1[0] - 1.0).abs() < 1e-10);
    assert!((coeffs1[1] - (-1.0)).abs() < 1e-10);

    // When: bdf_coefficients() is called for BDF2
    let coeffs2 = BDF::bdf_coefficients(IntegrationOrder::Second);
    // Then: BDF2 coefficients should be [4/3, -1/3, -1.0]
    assert!((coeffs2[0] - 4.0 / 3.0).abs() < 1e-10);
    assert!((coeffs2[1] - (-1.0 / 3.0)).abs() < 1e-10);
    assert!((coeffs2[2] - (-1.0)).abs() < 1e-10);

    // When: bdf_coefficients() is called for BDF3
    let coeffs3 = BDF::bdf_coefficients(IntegrationOrder::Third);
    // Then: BDF3 coefficients should be [18/11, -9/11, 2/11, -1.0]
    assert!((coeffs3[0] - 18.0 / 11.0).abs() < 1e-10);
    assert!((coeffs3[1] - (-9.0 / 11.0)).abs() < 1e-10);
    assert!((coeffs3[2] - 2.0 / 11.0).abs() < 1e-10);
    assert!((coeffs3[3] - (-1.0)).abs() < 1e-10);
}

/// [Unit] Default integration method
///
/// **Given** the default integration method
/// **When** the name is queried
/// **Then** it should be "Backward Euler"
#[test]
fn test_integration_method_default() {
    // Given: the default integration method
    let method = crate::sim::integration::default_integration_method();
    // When: the name is queried
    // Then: it should be "Backward Euler"
    assert_eq!(method.name(), "Backward Euler");
}

/// [Unit] BDF history contribution with empty history
///
/// **Given** a BDF method with empty history
/// **When** capacitor_history_contribution is called
/// **Then** it should return 0
#[test]
fn test_bdf_history_contribution() {
    // Given: BDF method with empty history
    let method = BDF::new(1e-6, IntegrationOrder::Second);
    let c = 1e-9;
    // When: capacitor_history_contribution is called
    let contribution = method.capacitor_history_contribution(c);
    // Then: it should return 0
    assert!((contribution - 0.0).abs() < 1e-10);
}
