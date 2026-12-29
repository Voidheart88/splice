// Tests for controlled sources

// CCCS tests
/// [CCCSBundle] Create a CCCS and verify its name
///
/// **Given** a CCCS with name "F1" and no connections
/// **When** the CCCS bundle is created
/// **Then** the name is correctly set
///
/// **Characterization**
/// - Constructor stores the name; nothing else is asserted.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_cccs_creation() {
    use crate::models::controlled_sources::CCCSBundle;

    // Given: a CCCS with name "F1" and no connections
    let cccs = CCCSBundle::new("F1".into(), None, None, None, None);

    // Then: the name is correctly set
    assert_eq!(cccs.name(), "F1".into());
}

// CCVS tests
/// [CCVSBundle] Create a CCVS and verify its name
///
/// **Given** a CCVS with name "H1" and branch variable
/// **When** the CCVS bundle is created
/// **Then** the name is correctly set
///
/// **Characterization**
/// - Constructor stores the name; nothing else is asserted.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_ccvs_creation() {
    use crate::models::controlled_sources::CCVSBundle;
    use crate::models::{Unit, Variable};

    // Given: a CCVS with name "H1" and branch variable
    let branch = Variable::new("H1#branch".into(), Unit::Ampere, 0);
    let ccvs = CCVSBundle::new("H1".into(), branch, None, None, None, None);

    // Then: the name is correctly set
    assert_eq!(ccvs.name(), "H1".into());
}

// VCCS tests
/// [VCCSBundle] Create a VCCS and verify its name
///
/// **Given** a VCCS with name "G1" and no connections
/// **When** the VCCS bundle is created
/// **Then** the name is correctly set
///
/// **Characterization**
/// - Constructor stores the name; options are private and unchecked.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_vccs_creation() {
    use crate::models::controlled_sources::VCCSBundle;

    // Given: a VCCS with name "G1" and no connections
    let vccs = VCCSBundle::new("G1".into(), None, None, None, None, None);

    // Then: the name is correctly set
    assert_eq!(vccs.name(), "G1".into());
    // options is private, so we just test the name
}

/// [VCCSBundle] Create a VCCS with custom options
///
/// **Given** a VCCS with name "G1" and transconductance options
/// **When** the VCCS bundle is created
/// **Then** the name is correctly set
///
/// **Characterization**
/// - Passes options but only asserts the name; the transconductance is never read.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_vccs_with_options() {
    use crate::models::controlled_sources::VCCSBundle;
    use crate::models::controlled_sources::vccs::VCCSOptions;

    // Given: a VCCS with name "G1" and transconductance options
    let options = VCCSOptions {
        transconductance: 0.1,
    };
    let vccs = VCCSBundle::new("G1".into(), None, None, None, None, Some(options));

    // Then: the name is correctly set
    assert_eq!(vccs.name(), "G1".into());
    // options is private, so we just test the name
}

// VCVS tests
/// [VCVSBundle] Create a VCVS and verify its name
///
/// **Given** a VCVS with name "E1" and branch variable
/// **When** the VCVS bundle is created
/// **Then** the name is correctly set
///
/// **Characterization**
/// - Constructor stores the name; nothing else is asserted.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_vcvs_creation() {
    use crate::models::controlled_sources::VCVSBundle;
    use crate::models::{Unit, Variable};

    // Given: a VCVS with name "E1" and branch variable
    let branch = Variable::new("E1#branch".into(), Unit::Ampere, 0);
    let vcvs = VCVSBundle::new("E1".into(), branch, None, None, None, None, None);

    // Then: the name is correctly set
    assert_eq!(vcvs.name(), "E1".into());
}

/// [VCVSBundle] Create a VCVS with custom gain options
///
/// **Given** a VCVS with name "E1" and gain 10.0
/// **When** the VCVS bundle is created
/// **Then** the name is correctly set
///
/// **Characterization**
/// - Passes gain options but only asserts the name; the gain is never read.
///
/// Tags: [contract,models,fragile]
#[test]
fn test_vcvs_with_options() {
    use crate::models::controlled_sources::VCVSBundle;
    use crate::models::controlled_sources::vcvrs::VCVSOptions;
    use crate::models::{Unit, Variable};

    // Given: a VCVS with name "E1" and gain 10.0
    let branch = Variable::new("E1#branch".into(), Unit::Ampere, 0);
    let options = VCVSOptions { gain: 10.0 };
    let vcvs = VCVSBundle::new("E1".into(), branch, None, None, None, None, Some(options));

    // Then: the name is correctly set
    assert_eq!(vcvs.name(), "E1".into());
}

/// [VCCSBundle] Node indices preserve terminal order
///
/// **Given** a VCCS with positive=3, negative=5, ctrl+=7, ctrl-=9
/// **When** `node_indices()` is called
/// **Then** it returns `(Some(3), Some(5), Some(7), Some(9))`
///
/// **Mutation coverage**
/// - `src/models/controlled_sources/vccs.rs` - `VCCSBundle::node_indices`
///   (kills all tuple-field substitutions, `FnValue`; exact 4-tuple assertion)
///
/// **Characterization**
/// - Exact 4-tuple order for all terminals plus the all-None case.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_vccs_node_indices_preserves_terminal_order() {
    use crate::models::Unit;
    use crate::models::Variable;
    use crate::models::controlled_sources::VCCSBundle;

    // Given: four distinct terminal indices
    let vccs = VCCSBundle::new(
        "G1".into(),
        Some(Variable::new("p".into(), Unit::Volt, 3)),
        Some(Variable::new("n".into(), Unit::Volt, 5)),
        Some(Variable::new("cp".into(), Unit::Volt, 7)),
        Some(Variable::new("cn".into(), Unit::Volt, 9)),
        None,
    );

    // When/Then: the tuple keeps terminal order
    assert_eq!(vccs.node_indices(), (Some(3), Some(5), Some(7), Some(9)));

    // And: missing terminals are None
    let empty = VCCSBundle::new("G2".into(), None, None, None, None, None);
    assert_eq!(empty.node_indices(), (None, None, None, None));
}

/// [VCVSBundle] Node indices preserve terminal order
///
/// **Given** a VCVS with positive=3, negative=5, ctrl+=7, ctrl-=9
/// **When** `node_indices()` is called
/// **Then** it returns `(Some(3), Some(5), Some(7), Some(9))`
///
/// **Mutation coverage**
/// - `src/models/controlled_sources/vcvrs.rs` - `VCVSBundle::node_indices`
///   (kills all tuple-field substitutions, `FnValue`; exact 4-tuple assertion)
///
/// **Characterization**
/// - Exact 4-tuple order for all terminals plus the all-None case.
///
/// Tags: [contract,models,boundary]
#[test]
fn test_vcvs_node_indices_preserves_terminal_order() {
    use crate::models::Unit;
    use crate::models::Variable;
    use crate::models::controlled_sources::VCVSBundle;

    // Given: four distinct terminal indices and a branch
    let branch = Variable::new("E1#branch".into(), Unit::Ampere, 11);
    let vcvs = VCVSBundle::new(
        "E1".into(),
        branch,
        Some(Variable::new("p".into(), Unit::Volt, 3)),
        Some(Variable::new("n".into(), Unit::Volt, 5)),
        Some(Variable::new("cp".into(), Unit::Volt, 7)),
        Some(Variable::new("cn".into(), Unit::Volt, 9)),
        None,
    );

    // When/Then: the tuple keeps terminal order
    assert_eq!(vcvs.node_indices(), (Some(3), Some(5), Some(7), Some(9)));

    // And: missing terminals are None
    let branch = Variable::new("E2#branch".into(), Unit::Ampere, 0);
    let empty = VCVSBundle::new("E2".into(), branch, None, None, None, None, None);
    assert_eq!(empty.node_indices(), (None, None, None, None));
}

/// [Serde controlled sources] every conversion creates its bundle
///
/// **Given** SerdeVCVS/VCCS/CCCS/CCVS descriptors
/// **When** each is processed into an element
/// **Then** the matching bundle variant is produced with the right name and
/// the expected number of variables
///
/// **Characterization**
/// - Coverage test for the four serde conversions (previously 0%); checks
///   the variant, the name and the created variable count.
#[test]
fn test_serde_controlled_sources_process() {
    use crate::frontends::serde::ProcessSerdeElement;
    use crate::models::Element;
    use crate::models::controlled_sources::serde::{SerdeCCCS, SerdeCCVS, SerdeVCCS, SerdeVCVS};
    use std::collections::HashMap;

    let mut variables = Vec::new();
    let mut var_map = HashMap::new();

    let vcvs = SerdeVCVS {
        name: "E1".to_string(),
        positive: "p".to_string(),
        negative: "n".to_string(),
        controlling_positive: "cp".to_string(),
        controlling_negative: "cn".to_string(),
        gain: 2.0,
    };
    match vcvs.process(&mut variables, &mut var_map) {
        Element::VCVS(bundle) => assert_eq!(&*bundle.name(), "E1"),
        other => panic!("expected vcvs, got {other:?}"),
    }
    assert_eq!(variables.len(), 5); // branch + 4 nodes

    let vccs = SerdeVCCS {
        name: "G1".to_string(),
        positive: "p2".to_string(),
        negative: "n2".to_string(),
        controlling_positive: "cp2".to_string(),
        controlling_negative: "cn2".to_string(),
        transconductance: 0.5,
    };
    match vccs.process(&mut variables, &mut var_map) {
        Element::VCCS(bundle) => assert_eq!(&*bundle.name(), "G1"),
        other => panic!("expected vccs, got {other:?}"),
    }
    assert_eq!(variables.len(), 9); // + 4 nodes

    let cccs = SerdeCCCS {
        name: "F1".to_string(),
        positive: "p3".to_string(),
        negative: "n3".to_string(),
        controlling_branch: "V1#branch".to_string(),
        gain: 3.0,
    };
    match cccs.process(&mut variables, &mut var_map) {
        Element::CCCS(bundle) => assert_eq!(&*bundle.name(), "F1"),
        other => panic!("expected cccs, got {other:?}"),
    }
    assert_eq!(variables.len(), 12); // + 3

    let ccvs = SerdeCCVS {
        name: "H1".to_string(),
        positive: "p4".to_string(),
        negative: "n4".to_string(),
        controlling_branch: "V1#branch".to_string(),
        gain: 4.0,
    };
    match ccvs.process(&mut variables, &mut var_map) {
        Element::CCVS(bundle) => assert_eq!(&*bundle.name(), "H1"),
        other => panic!("expected ccvs, got {other:?}"),
    }
    assert_eq!(variables.len(), 15); // branch + 2 nodes, controlling branch reused
}
