use crate::sim::{IntegrationMethodEnum, SimulationOption};
use std::sync::Arc;

/// SimulationOption::Out Serialization Test
///
/// **Given** a SimulationOption::Out with variables ["v1", "v2"]
/// **When** serialized to JSON
/// **Then** JSON equals {"type":"out","variables":["v1","v2"]}
#[test]
fn test_serialize_out() {
    // Given: SimulationOption::Out with variables
    let opt = SimulationOption::Out(vec![Arc::from("v1"), Arc::from("v2")]);

    // When: serialized to JSON
    let json = serde_json::to_string(&opt).unwrap();

    // Then: JSON matches expected format
    assert_eq!(json, r#"{"type":"out","variables":["v1","v2"]}"#);
}

/// SimulationOption::IntegrationMethod Serialization Test
///
/// **Given** SimulationOption::IntegrationMethod with BackwardEuler and GearBdf methods
/// **When** serialized to JSON
/// **Then** JSON matches expected format for each method
#[test]
fn test_serialize_integration_method() {
    // Given: BackwardEuler integration method option
    let opt = SimulationOption::IntegrationMethod(IntegrationMethodEnum::BackwardEuler);

    // When: serialized to JSON
    let json = serde_json::to_string(&opt).unwrap();

    // Then: JSON matches expected format
    assert_eq!(json, r#"{"type":"integration","method":"be"}"#);

    // Given: GearBDF order 2 integration method option
    let opt_gear = SimulationOption::IntegrationMethod(IntegrationMethodEnum::GearBdf { order: 2 });

    // When: serialized to JSON
    let json_gear = serde_json::to_string(&opt_gear).unwrap();

    // Then: JSON matches expected format with order
    assert_eq!(json_gear, r#"{"type":"integration","method":{"gear":{"order":2}}}"#);
}

/// BackwardEuler Integration Method Conversion Test
///
/// **Given** IntegrationMethodEnum::BackwardEuler
/// **When** converted to IntegrationMethod object with timestep 1e-6
/// **Then** method name is "Backward Euler" and is_multistep() returns false
#[test]
fn test_integration_method_to_object() {
    // Given: BackwardEuler enum variant
    let be = IntegrationMethodEnum::BackwardEuler;

    // When: converted to IntegrationMethod object
    let method = be.to_integration_method(1e-6);

    // Then: properties are correct
    assert_eq!(method.name(), "Backward Euler");
    assert!(!method.is_multistep());
}

/// BDF Integration Method Conversion Test
///
/// **Given** IntegrationMethodEnum::GearBdf with order 2
/// **When** converted to IntegrationMethod object with timestep 1e-6
/// **Then** method name is "BDF2" and is_multistep() returns true
#[test]
fn test_bdf_integration_method_to_object() {
    // Given: GearBDF order 2 enum variant
    let bdf = IntegrationMethodEnum::GearBdf { order: 2 };

    // When: converted to IntegrationMethod object
    let method = bdf.to_integration_method(1e-6);

    // Then: properties are correct
    assert_eq!(method.name(), "BDF2");
    assert!(method.is_multistep());
}
