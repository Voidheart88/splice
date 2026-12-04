use std::{fs::File, io::Read};

use super::super::serde::*;

/// Test parsing minimal YAML circuit file
///
/// **Given** a simple YAML circuit file (simple.yaml)
/// **When** the YAML file is read and deserialized with serde_yml
/// **Then** a SerdeCircuit structure is created successfully
#[test]
fn process_minimal() {
    // Given: simple YAML circuit file
    let mut input = File::open("src/frontends/tests/yaml_files/simple.yaml").unwrap();
    let mut input_string = String::new();
    input.read_to_string(&mut input_string).unwrap();
    // When: YAML is deserialized
    // Then: SerdeCircuit is created
    let _: SerdeCircuit = serde_yml::from_str(&input_string).unwrap();
}

/// Test parsing full YAML circuit file
///
/// **Given** a complete YAML circuit file (full.yaml)
/// **When** the YAML file is read and deserialized with serde_yml
/// **Then** a SerdeCircuit structure is created successfully
#[test]
fn process_full() {
    // Given: full YAML circuit file
    let mut input = File::open("src/frontends/tests/yaml_files/full.yaml").unwrap();
    let mut input_string = String::new();
    input.read_to_string(&mut input_string).unwrap();
    // When: YAML is deserialized
    // Then: SerdeCircuit is created
    let _: SerdeCircuit = serde_yml::from_str(&input_string).unwrap();
}
