use std::{fs::File, io::Read};

use super::super::serde::*;
use crate::frontends::FrontendError;
use crate::sim::options::{IntegrationMethodEnum, SimulationOption};

/// Test parsing minimal YAML circuit file
///
/// **Given** a simple YAML circuit file (simple.yaml)
/// **When** the YAML file is read and deserialized with serde_yml
/// **Then** a SerdeCircuit structure is created successfully
///
/// **Characterization**
/// - Only proves the YAML file deserializes; the discard binding checks
///   no field values, so wrong parse results pass. Smoke-level oracle.
///
/// Tags: [contract,frontend,fragile]
#[test]
fn process_minimal() {
    // Given: simple YAML circuit file
    let mut input = File::open("src/frontends/tests/yaml_files/simple.yaml").expect("open file");
    let mut input_string = String::new();
    input.read_to_string(&mut input_string).expect("read file");
    // When: YAML is deserialized
    // Then: SerdeCircuit is created
    let _: SerdeCircuit = serde_yml::from_str(&input_string).expect("deserialization");
}

/// Test parsing full YAML circuit file
///
/// **Given** a complete YAML circuit file (full.yaml)
/// **When** the YAML file is read and deserialized with serde_yml
/// **Then** a SerdeCircuit structure is created successfully
///
/// **Characterization**
/// - Same smoke limit as process_minimal: deserialization success only,
///   no content assertions on the full fixture.
///
/// Tags: [contract,frontend,fragile]
#[test]
fn process_full() {
    // Given: full YAML circuit file
    let mut input = File::open("src/frontends/tests/yaml_files/full.yaml").expect("open file");
    let mut input_string = String::new();
    input.read_to_string(&mut input_string).expect("read file");
    // When: YAML is deserialized
    // Then: SerdeCircuit is created
    let _: SerdeCircuit = serde_yml::from_str(&input_string).expect("deserialization");
}

/// Autotune Option Conversion Test
///
/// **Given** a `SerdeOption` with `autotune: Some(true)`
/// **When** it is converted into a `SimulationOption`
/// **Then** the autotune option is produced
///
/// **Mutation coverage**
/// - `src/frontends/serde.rs` - `<SimulationOption as TryFrom<SerdeOption>>::try_from`
///   (kills mutants that drop the autotune field)
///
/// **Characterization**
/// - Catches a dropped autotune field; the oracle asserts the exact
///   produced variant.
///
/// Tags: [contract,serde,boundary]
#[test]
fn serde_option_autotune() {
    let option = SerdeOption {
        autotune: Some(true),
        ..Default::default()
    };
    assert_eq!(
        SimulationOption::try_from(option).expect("convert"),
        SimulationOption::AutoTune(true)
    );
}

/// Build a `SerdeOption` carrying only an integration method.
fn integration_option(method: &str) -> SerdeOption {
    SerdeOption {
        out: None,
        temp: None,
        autotune: None,
        integration: Some(method.to_string()),
        gmin: None,
        rshunt: None,
    }
}

/// Test that the removed Forward Euler method is rejected
///
/// **Given** a `SerdeOption` with `integration: "forward_euler"`
/// **When** it is converted into a `SimulationOption`
/// **Then** a `FrontendError::ParseError` naming the unknown method is returned
///
/// **Mutation coverage**
/// - `src/frontends/serde.rs` - `<SerdeOption as TryInto<SimulationOption>>::try_into`
///   (kills mutant: `replace _ => Err(...) with IntegrationMethodEnum::BackwardEuler`)
///
/// **Characterization**
/// - Catches the removed Forward Euler silently mapping to a default;
///   the oracle checks the error kind and that the method is named.
///
/// Tags: [regression,serde,boundary]
#[test]
fn forward_euler_integration_is_rejected() {
    // Given: an option using the removed Forward Euler method
    let option = integration_option("forward_euler");

    // When: the option is converted
    let result = SimulationOption::try_from(option);

    // Then: it is rejected with a parse error naming the method
    match result {
        Err(FrontendError::ParseError(msg)) => {
            assert!(msg.contains("forward_euler"), "unexpected message: {msg}");
        }
        other => panic!("expected ParseError, got: {other:?}"),
    }
}

/// Assert that an integration method alias maps to the expected variant.
fn assert_integration_alias(name: &str, expected: IntegrationMethodEnum) {
    let converted =
        SimulationOption::try_from(integration_option(name)).expect("integration_option");
    match converted {
        SimulationOption::IntegrationMethod(method) => {
            assert_eq!(method, expected, "wrong variant for '{name}'");
        }
        other => panic!("expected IntegrationMethod for '{name}', got: {other:?}"),
    }
}

/// Test that valid integration method names map to their variants
///
/// **Given** the supported integration method aliases
/// **When** each is converted into a `SimulationOption`
/// **Then** the expected `IntegrationMethodEnum` variant is produced
///
/// **Mutation coverage**
/// - `src/frontends/serde.rs` - `parse_integration_method`
///   (kills match-arm deletion/replacement mutants for each method name)
///
/// **Characterization**
/// - Catches a deleted or replaced alias arm; each documented alias is
///   asserted against its exact variant.
///
/// Tags: [contract,serde,boundary]
#[test]
fn integration_method_names_map_to_variants() {
    assert_integration_alias("be", IntegrationMethodEnum::BackwardEuler);
    assert_integration_alias("backward_euler", IntegrationMethodEnum::BackwardEuler);
    assert_integration_alias("trapezoidal", IntegrationMethodEnum::Trapezoidal);
    assert_integration_alias("traps", IntegrationMethodEnum::Trapezoidal);
    assert_integration_alias("gear", IntegrationMethodEnum::GearBdf { order: 2 });
    assert_integration_alias("bdf", IntegrationMethodEnum::GearBdf { order: 2 });
}
